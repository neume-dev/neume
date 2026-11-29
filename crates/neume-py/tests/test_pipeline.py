import json
import os
from pathlib import Path
import shutil
import subprocess

import pytest

import neume


HERE = Path(__file__).parent
SOURCE = HERE / "fixtures" / "simple.neu"
SERIAL_SOURCE = HERE / "fixtures" / "serial.neu"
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


def test_standard_non_tonal_package_retains_event_and_provenance_identity():
    result = neume.schedule(neume.parse(SERIAL_SOURCE.read_text()))

    assert result.package_registry_id == "org.neume.application.standard"
    assert result.package_registry_revision == 6
    assert "org.neume.theory.pitch_class_set_serial" in result.package_ids
    assert [event.pitch % 12 for event in result.voices["line"]] == [2, 4, 1, 0]

    events = result.event_identities
    provenance = result.provenance_identities
    assert len(events) == 4
    assert len(provenance) == 4
    assert len({event["concrete_entity_id"] for event in events}) == 4
    assert all(
        origin["package_id"] == "org.neume.theory.pitch_class_set_serial"
        for origin in provenance
    )
    assert all(
        origin["result_id"] == origin["realization_result_id"]
        for origin in provenance
    )
    for event, origin in zip(events, provenance, strict=True):
        assert origin["output_kind"] == "event"
        assert event["binding"] == origin["binding"]
        assert event["segment_index"] == origin["segment_index"]
        assert event["event_index"] == origin["output_index"]
        assert event["plan_id"] == origin["plan_id"]
        assert event["concrete_entity_id"] == origin["concrete_entity_id"]

    assert set(result.trace) == {"transform_applications", "schema_colimits"}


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


def test_render_runs_source_hooks_for_program_and_derived_schedule(tmp_path, capfd):
    source = """\
@on_compile
    let notice = perform report('compiled')

@on_export
    let notice = perform report('exported')

voice lead on synth = "60 62"
"""
    program = neume.parse(source)
    schedule = neume.schedule(program)
    assert capfd.readouterr().err == ""

    earlier = tmp_path / "program.mid"
    later = tmp_path / "schedule.mid"
    for composition, destination in [(program, earlier), (schedule, later)]:
        neume.render(composition, destination)
        assert capfd.readouterr().err.splitlines() == [
            "@on_compile: compiled",
            "@on_export: exported",
        ]
    assert earlier.read_bytes() == later.read_bytes()

    blocked = neume.parse(source.replace("report('exported')", "require(false, 'blocked')"))
    before = earlier.read_bytes()
    with pytest.raises(ValueError, match="blocked"):
        neume.render(neume.schedule(blocked), earlier)
    assert earlier.read_bytes() == before
    assert capfd.readouterr().err == ""
