"""Tool-free checks for the downstream bridge runner."""

from __future__ import annotations

import importlib.util
import math
import pathlib
import subprocess
import tempfile
import unittest
from unittest.mock import patch


ROOT = pathlib.Path(__file__).resolve().parents[3]
RUNNER_PATH = ROOT / "bridges" / "downstream" / "run.py"
SPEC = importlib.util.spec_from_file_location("neume_downstream_runner", RUNNER_PATH)
assert SPEC is not None and SPEC.loader is not None
RUNNER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(RUNNER)


class DownstreamRunnerTests(unittest.TestCase):
    def test_static_contract(self) -> None:
        RUNNER.validate_static()

    def test_frequency_estimator_recovers_a440(self) -> None:
        sample_rate = 44100
        samples = [
            0.2 * math.sin(2.0 * math.pi * 440.0 * index / sample_rate)
            for index in range(sample_rate // 4)
        ]
        frequency, rms = RUNNER.estimate_frequency(samples, sample_rate)
        self.assertAlmostEqual(frequency, 440.0, delta=1.0)
        self.assertGreater(rms, 0.1)

    def test_workflow_is_optional(self) -> None:
        workflow = (ROOT / ".github" / "workflows" / "downstream-bridges.yml").read_text()
        self.assertIn("schedule:", workflow)
        self.assertIn("workflow_dispatch:", workflow)
        self.assertNotIn("pull_request:", workflow)
        self.assertNotIn("push:", workflow)

    def test_installers_pin_every_independent_runner(self) -> None:
        install = ROOT / "bridges" / "downstream" / "install"
        self.assertIn("1:6.18.1+dfsg-1ubuntu4", (install / "csound.sh").read_text())
        self.assertIn("53bc1df875ee56", (install / "lilypond.sh").read_text())
        self.assertIn("ee640c68777ae6", (install / "supercollider.sh").read_text())
        tidal = (install / "tidal.sh").read_text()
        self.assertIn("1.10.1", tidal)
        self.assertIn("2025-07-12T00:00:00Z", tidal)

    def test_tidal_version_probe_checks_exact_stdout(self) -> None:
        profile = RUNNER.profile_by_id("tidal-1.10.1-ghci-v1")
        compiler = subprocess.CompletedProcess(["ghc"], 0, "9.8.2\n", "")
        for stdout, stderr in [("1.10.10\n", ""), ("", "1.10.1\n")]:
            tidal = subprocess.CompletedProcess(["ghc"], 0, stdout, stderr)
            with self.subTest(stdout=stdout, stderr=stderr), tempfile.TemporaryDirectory() as output:
                with patch.object(RUNNER, "run_command", side_effect=[compiler, tidal]):
                    with self.assertRaisesRegex(RUNNER.ContractError, "1.10.1"):
                        RUNNER.run_version_probes(profile, pathlib.Path(output))


if __name__ == "__main__":
    unittest.main()
