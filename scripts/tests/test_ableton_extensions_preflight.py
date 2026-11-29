"""Contract tests for the SDK-content-blind Ableton Extensions preflight."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import unittest


REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPOSITORY_ROOT / "scripts" / "ableton-extensions-preflight.py"
SPEC = importlib.util.spec_from_file_location("ableton_extensions_preflight", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
PREFLIGHT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PREFLIGHT)
SCHEMA = json.loads(
    (
        REPOSITORY_ROOT
        / "integrations"
        / "ableton-extensions"
        / "preflight.schema.json"
    ).read_text(encoding="utf-8")
)


def assert_schema_shape(test: unittest.TestCase, schema: dict, value: object) -> None:
    """Check exact object shape and constants without a third-party validator."""
    expected_type = schema.get("type")
    allowed_types = expected_type if isinstance(expected_type, list) else [expected_type]
    if value is None and "null" in allowed_types:
        return
    if "object" in allowed_types:
        test.assertIsInstance(value, dict)
        assert isinstance(value, dict)
        properties = schema.get("properties", {})
        test.assertEqual(set(value), set(schema.get("required", [])))
        if schema.get("additionalProperties") is False:
            test.assertLessEqual(set(value), set(properties))
        for key, child in value.items():
            assert_schema_shape(test, properties[key], child)
    elif "array" in allowed_types:
        test.assertIsInstance(value, list)
        assert isinstance(value, list)
        for child in value:
            assert_schema_shape(test, schema["items"], child)
    elif "string" in allowed_types:
        test.assertIsInstance(value, str)
    elif "boolean" in allowed_types:
        test.assertIsInstance(value, bool)
    if "const" in schema:
        test.assertEqual(value, schema["const"])
    if "enum" in schema:
        test.assertIn(value, schema["enum"])


class AbletonExtensionsPreflightTests(unittest.TestCase):
    def run_preflight(self, *arguments: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(SCRIPT), *arguments],
            check=False,
            capture_output=True,
            text=True,
        )

    def make_live_app(
        self,
        root: Path,
        version: str,
        *,
        name: str = "Ableton Live 12 Suite Beta.app",
        build: str | None = None,
    ) -> Path:
        app = root / name
        contents = app / "Contents"
        contents.mkdir(parents=True)
        with (contents / "Info.plist").open("wb") as destination:
            plistlib.dump(
                {
                    "CFBundleShortVersionString": version,
                    "CFBundleVersion": version if build is None else build,
                },
                destination,
            )
        return app

    def test_versions_are_normalized_and_compared_numerically(self) -> None:
        self.assertEqual(PREFLIGHT.parse_version("v24.16.0"), (24, 16, 0))
        self.assertEqual(PREFLIGHT.parse_version("12.4 (build)"), (12, 4, 0))
        self.assertEqual(PREFLIGHT.parse_version("13.0b28 (test-build)"), (13, 0, 0))
        self.assertGreater((24, 16, 0), (24, 10, 0))
        self.assertIsNone(PREFLIGHT.parse_version("unknown"))

    def test_missing_environment_is_reported_without_claiming_completion(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            result = self.run_preflight(
                "--live-app",
                str(Path(temporary) / "missing.app"),
                "--node-command",
                "definitely-missing-neume-node",
                "--checked-at",
                "2026-08-22T12:00:00Z",
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["status"], "blocked")
        self.assertFalse(report["abl_001_complete"])
        self.assertFalse(report["environment"]["sdk"]["contents_inspected"])
        codes = {blocker["code"] for blocker in report["blockers"]}
        self.assertIn("live_missing", codes)
        self.assertIn("node_missing", codes)
        self.assertIn("sdk_path_missing", codes)
        assert_schema_shape(self, SCHEMA, report)

    def test_ready_means_ready_for_audit_not_accepted(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            app = self.make_live_app(root, "12.4.5b9 (test-build)")
            sdk = root / "restricted-sdk"
            sdk.mkdir()
            (sdk / "must-not-be-read.txt").write_text("restricted", encoding="utf-8")
            result = self.run_preflight(
                "--live-app",
                str(app),
                "--node-version",
                "v24.16.0",
                "--sdk-path",
                str(sdk),
                "--checked-at",
                "2026-08-22T12:00:00Z",
                "--require-ready",
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["status"], "ready_for_restricted_audit")
        self.assertFalse(report["abl_001_complete"])
        self.assertEqual(report["blockers"], [])
        self.assertFalse(report["environment"]["sdk"]["contents_inspected"])
        self.assertEqual(
            report["completion_gates"]["call_level_capability_matrix"],
            "not_reviewed",
        )

    def test_live_13_beta_build_is_recognized_without_a_beta_directory_name(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            app = self.make_live_app(
                root, "13.0", name="Ableton Live 13 Suite.app", build="13.0b28 (test-build)"
            )
            sdk = root / "sdk"
            sdk.mkdir()
            result = self.run_preflight(
                "--live-app",
                str(app),
                "--node-version",
                "24.16.0",
                "--sdk-path",
                str(sdk),
                "--require-ready",
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        assert_schema_shape(self, SCHEMA, report)
        self.assertEqual(report["status"], "ready_for_restricted_audit")
        self.assertEqual(report["environment"]["live"]["version"], "13.0.0")
        self.assertEqual(report["environment"]["live"]["build"], "test-build")
        self.assertFalse(report["abl_001_complete"])

    def test_stable_live_is_rejected_even_when_the_version_is_new_enough(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            app = self.make_live_app(
                root, "13.0", name="Ableton Live 13 Suite.app", build="13.0 (35b12)"
            )
            sdk = root / "sdk"
            sdk.mkdir()
            result = self.run_preflight(
                "--live-app",
                str(app),
                "--node-version",
                "24.20.0",
                "--sdk-path",
                str(sdk),
                "--require-ready",
            )
        self.assertEqual(result.returncode, 1)
        report = json.loads(result.stdout)
        codes = {blocker["code"] for blocker in report["blockers"]}
        self.assertEqual(codes, {"live_public_beta_required"})

    def test_sdk_symlink_is_rejected_without_following_it(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            target = root / "restricted"
            target.mkdir()
            link = root / "sdk-link"
            link.symlink_to(target, target_is_directory=True)
            report = PREFLIGHT.inspect_sdk(link)
        self.assertTrue(report["symlink"])
        self.assertFalse(report["present"])
        self.assertFalse(report["contents_inspected"])

    def test_output_is_created_once_and_never_overwritten(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "evidence.json"
            first = self.run_preflight(
                "--live-app",
                str(Path(temporary) / "missing.app"),
                "--node-command",
                "missing-node",
                "--output",
                str(output),
            )
            original = output.read_bytes()
            second = self.run_preflight(
                "--live-app",
                str(Path(temporary) / "missing.app"),
                "--node-command",
                "missing-node",
                "--output",
                str(output),
            )
            self.assertEqual(output.read_bytes(), original)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 2)
        self.assertIn("refusing to overwrite", second.stderr)

    def test_timestamp_requires_an_offset(self) -> None:
        result = self.run_preflight(
            "--live-app",
            "/missing.app",
            "--node-command",
            "missing-node",
            "--checked-at",
            "2026-08-22T12:00:00",
        )
        self.assertEqual(result.returncode, 2)
        self.assertIn("must include a UTC offset", result.stderr)


if __name__ == "__main__":
    unittest.main()
