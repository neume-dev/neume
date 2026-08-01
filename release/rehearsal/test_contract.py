"""Repository contracts for the installed release rehearsal."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


def load_script(name: str, path: Path):
    specification = importlib.util.spec_from_file_location(name, path)
    assert specification is not None and specification.loader is not None
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module


class ReleaseRehearsalContract(unittest.TestCase):
    def test_packaged_assets_have_exact_provenance(self) -> None:
        package = load_script(
            "package_release_rehearsal", ROOT / "scripts/package-release-rehearsal.py"
        )
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "rehearsal"
            package.package(output)
            provenance = json.loads((output / "provenance.json").read_text())
            self.assertEqual(provenance["schema_version"], 1)
            self.assertEqual(len(provenance["assets"]), len(package.ASSETS))
            installed = [record["installed_path"] for record in provenance["assets"]]
            self.assertEqual(len(installed), len(set(installed)))
            for record in provenance["assets"]:
                path = output / record["installed_path"]
                self.assertEqual(record["license"], "MIT")
                self.assertEqual(record["sha256"], package.sha256(path))

    def test_ableton_acceptance_remains_blocked_without_signoff(self) -> None:
        acceptance = json.loads(
            (ROOT / "release/rehearsal/acceptance.json").read_text(encoding="utf-8")
        )
        self.assertIs(acceptance["release_signoff"], False)
        self.assertEqual(
            acceptance["blocked"],
            [
                {
                    "surface": "ableton_extension",
                    "status": "blocked",
                    "blocked_by": "ABL-003",
                    "reason": "No distributable Ableton Extension or licensed SDK acceptance artifact exists yet.",
                }
            ],
        )

    def test_checksum_manifest_excludes_itself(self) -> None:
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        command = next(
            line.strip()
            for line in workflow.splitlines()
            if "-printf '%f\\0'" in line
        )
        self.assertIn("! -name SHA256SUMS", command)
        self.assertIn("sort -z", command)
        self.assertIn("xargs -0 sha256sum", command)

    def test_clean_host_job_has_no_checkout_or_workspace_execution(self) -> None:
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        clean_host = workflow.split("  clean-host-rehearsal:\n", 1)[1].split(
            "\n  publish-release:", 1
        )[0]
        self.assertNotIn("actions/checkout", clean_host)
        self.assertNotIn("cargo run", clean_host)
        self.assertIn("share/neume/rehearsal/rehearse-release.py", clean_host)

    def test_every_publication_path_waits_for_the_clean_host_matrix(self) -> None:
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        publishers = (
            "publish-release",
            "publish-python",
            "publish-rust",
            "publish-extension",
            "publish-pages",
        )
        for index, publisher in enumerate(publishers):
            start = workflow.index(f"  {publisher}:\n")
            boundaries = [
                workflow.find(f"  {following}:\n", start + 1)
                for following in publishers[index + 1 :]
            ]
            boundaries = [boundary for boundary in boundaries if boundary != -1]
            end = min(boundaries, default=len(workflow))
            self.assertIn("clean-host-rehearsal", workflow[start:end], publisher)


if __name__ == "__main__":
    unittest.main()
