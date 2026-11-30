from __future__ import annotations

import datetime as dt
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest


MODULE_PATH = Path(__file__).parents[1] / "stage_soak.py"
SPEC = importlib.util.spec_from_file_location("neume_stage_soak", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
stage_soak = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = stage_soak
SPEC.loader.exec_module(stage_soak)


def timestamp(value: dt.datetime) -> str:
    return value.isoformat().replace("+00:00", "Z")


def completed_manifest() -> dict:
    start = dt.datetime(2026, 7, 1, tzinfo=dt.timezone.utc)
    cursor = start
    phases = []
    for identifier, seconds in stage_soak.MATRIX_PHASES:
        end = cursor + dt.timedelta(seconds=seconds)
        phases.append(
            {
                "id": identifier,
                "planned_seconds": seconds,
                "status": "completed",
                "started_at": timestamp(cursor),
                "ended_at": timestamp(end),
            }
        )
        cursor = end
    return {
        "schema_version": 1,
        "matrix_version": 1,
        "run_id": "physical-stage-2026-07-01",
        "state": "completed",
        "planned_duration_seconds": 28_800,
        "started_at": timestamp(start),
        "ended_at": timestamp(cursor),
        "physical_execution": True,
        "hosted_ci": False,
        "versions": {
            "neume_revision": "0123456789abcdef",
            "operating_system": "fixture-os-1",
            "audio_driver": "fixture-driver-2",
            "audio_interface_firmware": "fixture-interface-3",
            "midi_controller_firmware": "fixture-controller-4",
            "midi_clock_firmware": "fixture-clock-5",
            "clap_plugin": "1.0",
            "vst3_plugin": "2.0",
            "osc_peer": "fixture-osc-6",
            "link_audio_peer": "fixture-link-7",
            "open_engine": "csound-7",
        },
        "topology": {
            "audio": {
                "profile_id": "stage",
                "interface": "Fixture 8x8",
                "input_channels": 8,
                "output_channels": 8,
            },
            "midi": {"controller": "Fixture Keys", "clock_source": "Fixture Clock"},
            "plugins": [
                {"format": "clap", "name": "Fixture CLAP", "version": "1.0"},
                {"format": "vst3", "name": "Fixture VST3", "version": "2.0"},
            ],
            "osc": {"adapter": "neume-osc", "version": "1"},
            "link_audio": {"adapter": "ableton-link-provider", "version": "1"},
            "open_engine": {"adapter": "csound", "version": "7"},
        },
        "phases": phases,
        "artifacts": [],
        "limits": {
            "max_rss_growth_bytes": 64 * 1024 * 1024,
            "max_queue_depth": 256,
            "max_audio_dropouts": 0,
        },
        "measurements": {
            "baseline_rss_bytes": 100 * 1024 * 1024,
            "peak_rss_bytes": 120 * 1024 * 1024,
            "peak_queue_depth": 12,
            "audio_dropouts": 0,
        },
        "anomalies": [
            {
                "id": "reconnect-1",
                "category": "transport_stop",
                "observed_at": "2026-07-01T05:50:00Z",
                "disposition": "explained",
                "explanation": "Operator requested stop during the reconnect matrix phase.",
                "owner": "stage operator",
            }
        ],
    }


class BundleFixture:
    def __init__(self, root: Path):
        self.root = root
        self.inputs = root / "inputs"
        self.bundle = root / "bundle"
        self.inputs.mkdir()
        self.manifest = completed_manifest()
        draft_artifacts = []
        for kind in sorted(stage_soak.REQUIRED_ARTIFACT_KINDS):
            relative = Path(f"{kind}.json")
            payload = {"evidence_owner": kind, "status": "healthy", "record_count": 1}
            if kind == "performance_log":
                payload = {
                    "header": {"source_hash": "a" * 64, "created_ns": 1},
                    "entries": [],
                    "evidence": [],
                }
            (self.inputs / relative).write_text(json.dumps(payload) + "\n", encoding="utf-8")
            draft_artifacts.append({"kind": kind, "path": relative.as_posix()})
        self.manifest["artifacts"] = draft_artifacts
        stage_soak.collect(self.manifest, self.inputs, self.bundle)
        self.manifest = stage_soak.read_json(self.bundle / "manifest.json")

    def replace_artifact(self, kind: str, payload: bytes, suffix: str = ".json") -> None:
        artifact = next(item for item in self.manifest["artifacts"] if item["kind"] == kind)
        old = self.bundle / artifact["path"]
        replacement = old.with_suffix(suffix)
        if replacement != old:
            old.rename(replacement)
            artifact["path"] = replacement.relative_to(self.bundle).as_posix()
        replacement.write_bytes(payload)
        artifact["size_bytes"] = len(payload)
        artifact["sha256"] = stage_soak.sha256(replacement)
        stage_soak.write_json(self.bundle / "manifest.json", self.manifest)


class StageSoakTests(unittest.TestCase):
    def test_valid_eight_hour_run_collects_and_redacts(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = BundleFixture(Path(temporary))
            assessment = stage_soak.assess_manifest(fixture.manifest, evidence_root=fixture.bundle)
            self.assertTrue(assessment.valid, assessment.findings)
            self.assertEqual(assessment.acceptance_status, "accepted")

            publication = Path(temporary) / "publication.json"
            summary = stage_soak.redact_for_publication(fixture.bundle, publication)
            self.assertEqual(summary["acceptance_status"], "accepted")
            self.assertEqual(summary["capabilities"]["plugin_formats"], ["clap", "vst3"])
            self.assertFalse(summary["privacy"]["telemetry_sent"])
            encoded = publication.read_text(encoding="utf-8")
            self.assertNotIn("Fixture 8x8", encoded)
            self.assertNotIn("Fixture Keys", encoded)

    def test_missing_topology_is_rejected(self) -> None:
        manifest = completed_manifest()
        manifest["topology"] = None
        assessment = stage_soak.assess_manifest(manifest, verify_integrity=False)
        self.assertFalse(assessment.valid)
        self.assertTrue(any("topology" in finding for finding in assessment.findings))

    def test_unexplained_stop_silence_fallback_and_drop_are_rejected(self) -> None:
        for category in ("transport_stop", "silence", "fallback", "dropped_update"):
            with self.subTest(category=category):
                with tempfile.TemporaryDirectory() as temporary:
                    fixture = BundleFixture(Path(temporary))
                    fixture.manifest["anomalies"] = [
                        {
                            "id": category,
                            "category": category,
                            "observed_at": "2026-07-01T04:00:00Z",
                            "disposition": "unexplained",
                            "explanation": "No cause established.",
                            "owner": "stage operator",
                        }
                    ]
                    assessment = stage_soak.assess_manifest(
                        fixture.manifest, evidence_root=fixture.bundle
                    )
                    self.assertFalse(assessment.valid)
                    self.assertTrue(any("unexplained" in finding for finding in assessment.findings))

    def test_memory_and_queue_regressions_are_rejected(self) -> None:
        for field, value, expected in (
            ("peak_rss_bytes", 300 * 1024 * 1024, "memory growth"),
            ("peak_queue_depth", 257, "queue depth"),
        ):
            with self.subTest(field=field):
                with tempfile.TemporaryDirectory() as temporary:
                    fixture = BundleFixture(Path(temporary))
                    fixture.manifest["measurements"][field] = value
                    assessment = stage_soak.assess_manifest(
                        fixture.manifest, evidence_root=fixture.bundle
                    )
                    self.assertFalse(assessment.valid)
                    self.assertTrue(any(expected in finding for finding in assessment.findings))

    def test_publication_rejects_secret_path_audio_and_source_leakage(self) -> None:
        cases = (
            (b'{"api_key":"abc123"}\n', ".json", "credential"),
            (b'{"access_token":"token-value"}\n', ".json", "token"),
            (b'{"client_secret":"secret-value"}\n', ".json", "credential"),
            (b'{"working_directory":"/Users/stage/private/project"}\n', ".json", "path"),
            (b"RIFF\x00\x00\x00\x00WAVEraw", ".bin", "audio"),
            (b"tempo = 120\nvoice lead { C4 q }\n", ".txt", "source"),
        )
        for payload, suffix, expected in cases:
            with self.subTest(expected=expected):
                with tempfile.TemporaryDirectory() as temporary:
                    fixture = BundleFixture(Path(temporary))
                    fixture.replace_artifact("runtime_telemetry", payload, suffix)
                    with self.assertRaisesRegex(stage_soak.SoakError, expected):
                        stage_soak.redact_for_publication(
                            fixture.bundle, Path(temporary) / "publication.json"
                        )

    def test_matrix_is_exactly_eight_hours(self) -> None:
        matrix = stage_soak.read_json(Path(__file__).parents[1] / "run-matrix.v1.json")
        self.assertEqual(matrix["matrix_version"], stage_soak.MATRIX_VERSION)
        self.assertEqual(
            sum(phase["planned_seconds"] for phase in matrix["phases"]),
            stage_soak.EIGHT_HOURS_SECONDS,
        )
        self.assertEqual(
            [(phase["id"], phase["planned_seconds"]) for phase in matrix["phases"]],
            list(stage_soak.MATRIX_PHASES),
        )

    def test_reordered_overlapping_and_gapped_phases_are_rejected(self) -> None:
        reordered = completed_manifest()
        reordered["phases"][0], reordered["phases"][1] = (
            reordered["phases"][1],
            reordered["phases"][0],
        )
        assessment = stage_soak.assess_manifest(reordered, verify_integrity=False)
        self.assertFalse(assessment.valid)
        self.assertTrue(any("matrix order" in finding for finding in assessment.findings))

        for offset_seconds, expected in ((-1, "overlaps"), (1, "gap")):
            with self.subTest(expected=expected):
                manifest = completed_manifest()
                original = dt.datetime.fromisoformat(
                    manifest["phases"][1]["started_at"].replace("Z", "+00:00")
                )
                manifest["phases"][1]["started_at"] = timestamp(
                    original + dt.timedelta(seconds=offset_seconds)
                )
                assessment = stage_soak.assess_manifest(manifest, verify_integrity=False)
                self.assertFalse(assessment.valid)
                self.assertTrue(any(expected in finding for finding in assessment.findings))

    def test_completed_run_requires_every_version_category(self) -> None:
        for key in sorted(stage_soak.REQUIRED_VERSION_KEYS):
            with self.subTest(key=key):
                manifest = completed_manifest()
                del manifest["versions"][key]
                assessment = stage_soak.assess_manifest(manifest, verify_integrity=False)
                self.assertFalse(assessment.valid)
                self.assertTrue(
                    any(
                        "missing stage categories" in finding and key in finding
                        for finding in assessment.findings
                    )
                )

    def test_integrity_tampering_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = BundleFixture(Path(temporary))
            artifact = fixture.bundle / fixture.manifest["artifacts"][0]["path"]
            artifact.write_text('{"status":"tampered"}\n', encoding="utf-8")
            assessment = stage_soak.assess_manifest(fixture.manifest, evidence_root=fixture.bundle)
            self.assertFalse(assessment.valid)
            self.assertTrue(any("mismatch" in finding for finding in assessment.findings))
            with self.assertRaises(stage_soak.SoakError):
                stage_soak.redact_for_publication(
                    fixture.bundle, Path(temporary) / "publication.json"
                )

    def test_honest_not_run_state_is_valid_but_not_publishable(self) -> None:
        manifest = stage_soak.read_json(Path(__file__).parents[1] / "not-run.v1.json")
        assessment = stage_soak.assess_manifest(manifest, verify_integrity=False)
        self.assertTrue(assessment.valid, assessment.findings)
        self.assertEqual(assessment.acceptance_status, "not_run")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            stage_soak.write_json(root / "manifest.json", manifest)
            with self.assertRaisesRegex(stage_soak.SoakError, "only accepted physical evidence"):
                stage_soak.redact_for_publication(root, root / "publication.json")

    def test_not_run_cannot_claim_physical_execution(self) -> None:
        manifest = stage_soak.read_json(Path(__file__).parents[1] / "not-run.v1.json")
        manifest["physical_execution"] = True
        assessment = stage_soak.assess_manifest(manifest, verify_integrity=False)
        self.assertFalse(assessment.valid)

    def test_collection_rejects_path_escape(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inputs = root / "inputs"
            inputs.mkdir()
            manifest = completed_manifest()
            manifest["artifacts"] = [
                {"kind": kind, "path": "../outside.json"}
                for kind in sorted(stage_soak.REQUIRED_ARTIFACT_KINDS)
            ]
            with self.assertRaises(stage_soak.SoakError):
                stage_soak.collect(manifest, inputs, root / "bundle")


if __name__ == "__main__":
    unittest.main()
