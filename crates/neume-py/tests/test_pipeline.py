import json
import os
from pathlib import Path
import shutil
import subprocess

import pytest

import neume


HERE = Path(__file__).parent
SOURCE = HERE / "fixtures" / "simple.neu"
GOLDEN = HERE / "golden" / "simple.events.json"


def scheduled():
    return neume.schedule(neume.parse(SOURCE.read_text()))


def test_parse_schedule_and_checked_in_rust_golden():
    result = scheduled()
    assert result.bpm == 120.0
    assert result.ppq == 480
    assert set(result.voices) == {"lead"}
    actual = [list(event) for event in result.voices["lead"]]
    assert actual == json.loads(GOLDEN.read_text())


def test_transform_dispatch_uses_default_registry():
    lead = scheduled().voices["lead"]
    raised = neume.apply_transform(lead, "transpose", [12])
    assert [event.pitch for event in raised] == [72, 74]


def test_export_and_render_write_real_files(tmp_path):
    result = scheduled()
    lead = result.voices["lead"]
    direct = tmp_path / "direct.mid"
    rendered = tmp_path / "rendered.musicxml"

    neume.export(lead, direct, "midi", bpm=result.bpm, ppq=result.ppq)
    neume.render(result, rendered)

    assert direct.read_bytes().startswith(b"MThd")
    assert "<score-partwise" in rendered.read_text()


def test_render_matches_cli_midi_bytes(tmp_path):
    executable = os.environ.get("NEUME_CLI") or shutil.which("neume")
    if not executable:
        pytest.skip("set NEUME_CLI to enable the Rust CLI golden cross-check")

    python_output = tmp_path / "python.mid"
    cli_output = tmp_path / "cli.mid"
    neume.render(scheduled(), python_output)
    subprocess.run(
        [
            executable,
            "export",
            "--input",
            str(SOURCE),
            "--output",
            str(cli_output),
            "--format",
            "midi",
        ],
        check=True,
    )
    assert python_output.read_bytes() == cli_output.read_bytes()
