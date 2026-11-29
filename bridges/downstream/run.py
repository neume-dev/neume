#!/usr/bin/env python3
"""Validate and run Neume's optional downstream bridge profiles."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import math
import os
import pathlib
import re
import shutil
import shlex
import struct
import subprocess
import sys
import tempfile
import wave
from typing import Any


ROOT = pathlib.Path(__file__).resolve().parents[2]
BRIDGE_ROOT = ROOT / "bridges" / "downstream"
PROFILES_PATH = BRIDGE_ROOT / "profiles.json"
LOCAL_NOT_RUN_PATH = BRIDGE_ROOT / "evidence" / "local-not-run.json"
EXPECTED_LANGUAGES = {"tidal", "super_collider", "csound", "lilypond"}
EXPECTED_ROUTE_CAPABILITIES = {
    "score",
    "pattern",
    "transform",
    "tuning",
    "harmony",
    "routing",
    "automation",
}
EVIDENCE_REVISION = 8


class ContractError(RuntimeError):
    """A profile, fixture, runner, or result violated the checked contract."""


def load_json(path: pathlib.Path) -> dict[str, Any]:
    with path.open(encoding="utf-8") as handle:
        value = json.load(handle)
    if not isinstance(value, dict):
        raise ContractError(f"{path} must contain a JSON object")
    return value


def write_json(path: pathlib.Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as handle:
        json.dump(value, handle, indent=2, sort_keys=True)
        handle.write("\n")


def sha256(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def repository_path(value: str) -> pathlib.Path:
    path = (ROOT / value).resolve()
    if ROOT not in path.parents:
        raise ContractError(f"path escapes repository: {value}")
    return path


def profiles_document() -> dict[str, Any]:
    return load_json(PROFILES_PATH)


def profile_by_id(identifier: str) -> dict[str, Any]:
    for profile in profiles_document()["profiles"]:
        if profile["id"] == identifier:
            return profile
    raise ContractError(f"unknown downstream profile: {identifier}")


def validate_static() -> None:
    document = profiles_document()
    if document.get("evidence_revision") != EVIDENCE_REVISION:
        raise ContractError(
            f"profiles must use EvidenceManifest revision {EVIDENCE_REVISION}"
        )
    manifest_path = repository_path(document["canonical_manifest_fixture"])
    manifest = load_json(manifest_path)
    if manifest.get("revision") != EVIDENCE_REVISION:
        raise ContractError(
            f"canonical schema fixture is not revision {EVIDENCE_REVISION}"
        )

    profiles = document.get("profiles")
    if not isinstance(profiles, list) or len(profiles) != 4:
        raise ContractError("exactly four downstream profiles are required")
    identifiers = [profile.get("id") for profile in profiles]
    if len(set(identifiers)) != len(identifiers):
        raise ContractError("downstream profile identifiers must be unique")
    languages = {profile.get("language") for profile in profiles}
    if languages != EXPECTED_LANGUAGES:
        raise ContractError(f"unexpected downstream language set: {languages}")

    manifest_records = {
        bridge.get("language"): bridge for bridge in manifest.get("bridges", [])
    }
    for language, record in manifest_records.items():
        routes = record.get("capabilities", {}).get("semantic_routes")
        if not isinstance(routes, list):
            raise ContractError(f"revision {EVIDENCE_REVISION} fixture lacks routes for {language}")
        capabilities = [route.get("capability") for route in routes]
        if len(capabilities) != len(set(capabilities)):
            raise ContractError(f"duplicate route capability for {language}")
        if set(capabilities) != EXPECTED_ROUTE_CAPABILITIES:
            raise ContractError(
                f"unexpected route capability set for {language}: {set(capabilities)}"
            )
    for language in EXPECTED_LANGUAGES:
        record = manifest_records.get(language)
        if record is None:
            raise ContractError(
                f"revision {EVIDENCE_REVISION} fixture lacks {language}"
            )
        for field in ("downstream_parse", "downstream_execute"):
            if record.get(field, {}).get("status") != "not_run":
                raise ContractError(
                    f"canonical fixture must not infer {field} support for {language}"
                )

    for profile in profiles:
        validate_profile(profile)

    validate_csound_golden(profile_by_id("csound-6.18.1-render-v1"))
    validate_local_not_run()


def validate_profile(profile: dict[str, Any]) -> None:
    required_strings = (
        "id",
        "language",
        "target",
        "invocation_profile",
        "generator_profile",
        "representative",
        "representative_sha256",
        "known_invalid",
        "known_invalid_sha256",
    )
    for field in required_strings:
        value = profile.get(field)
        if not isinstance(value, str) or not value.strip():
            raise ContractError(f"{profile.get('id', '<unknown>')}: {field} is empty")
    runner = profile.get("runner", {})
    for field in ("identity", "version"):
        if not isinstance(runner.get(field), str) or not runner[field].strip():
            raise ContractError(f"{profile['id']}: runner {field} is empty")
    probes = profile.get("version_probes")
    if not isinstance(probes, list) or not probes:
        raise ContractError(f"{profile['id']}: at least one version probe is required")
    for probe in probes:
        command = probe.get("command")
        if not isinstance(command, list) or not command or not all(
            isinstance(item, str) and item for item in command
        ):
            raise ContractError(f"{profile['id']}: invalid version probe command")
        if not isinstance(probe.get("expected"), str) or not probe["expected"]:
            raise ContractError(f"{profile['id']}: version probe expectation is empty")
        if not isinstance(probe.get("exact_stdout", False), bool):
            raise ContractError(f"{profile['id']}: exact_stdout must be a boolean")

    for path_field, digest_field in (
        ("representative", "representative_sha256"),
        ("known_invalid", "known_invalid_sha256"),
    ):
        path = repository_path(profile[path_field])
        if not path.is_file():
            raise ContractError(f"{profile['id']}: missing fixture {path}")
        expected = profile[digest_field]
        if not re.fullmatch(r"[0-9a-f]{64}", expected):
            raise ContractError(f"{profile['id']}: invalid SHA-256 in {digest_field}")
        actual = sha256(path)
        if actual != expected:
            raise ContractError(
                f"{profile['id']}: {path_field} digest is {actual}, expected {expected}"
            )


def validate_local_not_run() -> None:
    evidence = load_json(LOCAL_NOT_RUN_PATH)
    if evidence.get("evidence_revision") != EVIDENCE_REVISION:
        raise ContractError(
            f"local not-run evidence must use revision {EVIDENCE_REVISION}"
        )
    if evidence.get("canonical_manifest_updated") is not False:
        raise ContractError("local not-run evidence must not update the canonical manifest")
    records = evidence.get("profiles")
    if not isinstance(records, list) or len(records) != 4:
        raise ContractError("local not-run evidence must cover all four profiles")
    if {record.get("language") for record in records} != EXPECTED_LANGUAGES:
        raise ContractError("local not-run evidence language coverage is incomplete")
    for record in records:
        for field in ("downstream_parse", "downstream_execute"):
            claim = record.get(field, {})
            if claim.get("status") != "not_run" or not claim.get("reason", "").strip():
                raise ContractError(f"local {field} claim is not an honest not-run result")


def validate_csound_golden(profile: dict[str, Any]) -> None:
    golden = load_json(repository_path(profile["golden"]))
    source = repository_path(profile["representative"]).read_text(encoding="utf-8")
    tempo = float(golden["tempo_bpm"])
    extent = float(golden["extent_beats"])
    duration = float(golden["duration_seconds"])
    if not math.isclose(duration, extent * 60.0 / tempo, abs_tol=1e-12):
        raise ContractError("Csound golden duration disagrees with tempo and extent")
    notes = golden.get("notes")
    if not isinstance(notes, list) or len(notes) != 3:
        raise ContractError("Csound golden must declare three notes")
    for note in notes:
        midi = int(note["midi_pitch"])
        frequency = float(note["frequency_hz"])
        expected_frequency = 440.0 * (2.0 ** ((midi - 69) / 12.0))
        if not math.isclose(frequency, expected_frequency, abs_tol=1e-9):
            raise ContractError(f"Csound tuning mismatch for MIDI pitch {midi}")
        expected_amplitude = int(note["velocity"]) / 635.0
        if not math.isclose(
            float(note["amplitude_p5"]), expected_amplitude, abs_tol=1e-15
        ):
            raise ContractError(f"Csound amplitude mismatch for MIDI pitch {midi}")
    controls = golden.get("controls", {})
    if controls.get("p4") != "midi_pitch_through_cpsmidinn":
        raise ContractError("Csound p4 tuning control is not explicit")
    if controls.get("p5") != "linear_amplitude_from_velocity_divided_by_635":
        raise ContractError("Csound p5 amplitude control is not explicit")
    if controls.get("orchestra_full_scale") != "0dbfs=1" or "0dbfs=1" not in source.splitlines():
        raise ContractError("Csound score must interpret p5 relative to full scale")
    score_profile = golden.get("score_profile", {})
    for field in ("native", "normalized", "retained", "rejected"):
        if not isinstance(score_profile.get(field), list) or not score_profile[field]:
            raise ContractError(f"Csound golden lacks {field} loss accounting")
    if not golden.get("known_failure", "").strip():
        raise ContractError("Csound golden lacks a known failure contract")
    if "out oscili(p5,cpsmidinn(p4))" not in source:
        raise ContractError("Csound source does not wire p4 tuning and p5 amplitude")
    if controls["tempo_statement"] not in source:
        raise ContractError("Csound source does not carry the golden tempo control")
    if controls["extent_statement"] not in source:
        raise ContractError("Csound source does not carry the golden duration extent")
    score_events = [
        shlex.split(line)
        for line in source.splitlines()
        if line.startswith('i "lead"')
    ]
    if len(score_events) != len(notes):
        raise ContractError("Csound source event count differs from the golden contract")
    for fields, note in zip(score_events, notes):
        if len(fields) != 6:
            raise ContractError("Csound source event has an unexpected p-field count")
        _, instrument, start, note_duration, pitch, amplitude = fields
        if instrument != "lead":
            raise ContractError("Csound source changed the golden instrument identity")
        expected = (
            float(note["start_beats"]),
            float(note["duration_beats"]),
            int(note["midi_pitch"]),
            float(note["amplitude_p5"]),
        )
        actual = (float(start), float(note_duration), int(pitch), float(amplitude))
        if any(
            not math.isclose(left, right, abs_tol=1e-15)
            for left, right in zip(actual, expected)
        ):
            raise ContractError(f"Csound source event {actual} differs from {expected}")


def run_command(
    command: list[str],
    *,
    output_dir: pathlib.Path,
    log_name: str,
    input_text: str | None = None,
    environment: dict[str, str] | None = None,
    timeout: int = 120,
) -> subprocess.CompletedProcess[str]:
    try:
        result = subprocess.run(
            command,
            cwd=ROOT,
            input=input_text,
            text=True,
            capture_output=True,
            env=environment,
            timeout=timeout,
            check=False,
        )
    except FileNotFoundError as error:
        raise ContractError(f"required executable is absent: {command[0]}") from error
    except subprocess.TimeoutExpired as error:
        raise ContractError(f"command timed out after {timeout}s: {command}") from error
    log = {
        "command": command,
        "returncode": result.returncode,
        "stdout": result.stdout,
        "stderr": result.stderr,
    }
    write_json(output_dir / f"{log_name}.json", log)
    return result


def command_output(result: subprocess.CompletedProcess[str]) -> str:
    return f"{result.stdout}\n{result.stderr}".strip()


def require_success(result: subprocess.CompletedProcess[str], context: str) -> None:
    if result.returncode != 0:
        raise ContractError(f"{context} failed with exit code {result.returncode}")


def run_version_probes(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> list[dict[str, Any]]:
    reports = []
    for index, probe in enumerate(profile["version_probes"]):
        result = run_command(
            probe["command"],
            output_dir=output_dir,
            log_name=f"version-{index}",
            timeout=60,
        )
        require_success(result, f"{profile['id']} version probe {index}")
        output = command_output(result)
        expected = probe["expected"]
        matches = (
            result.stdout.strip() == expected
            if probe.get("exact_stdout", False)
            else expected in output
        )
        if not matches:
            raise ContractError(
                f"{profile['id']} version probe did not report {probe['expected']!r}"
            )
        reports.append({"command": probe["command"], "reported": output})
    return reports


def current_manifest_and_source(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> tuple[dict[str, Any], bytes]:
    manifest_result = run_command(
        [
            "cargo",
            "run",
            "-q",
            "-p",
            "neume-foreign",
            "--example",
            "downstream_bridge",
            "--",
            "manifest",
        ],
        output_dir=output_dir,
        log_name="manifest-generator",
        timeout=300,
    )
    require_success(manifest_result, "current EvidenceManifest generation")
    try:
        manifest = json.loads(manifest_result.stdout)
    except json.JSONDecodeError as error:
        raise ContractError("current EvidenceManifest generator returned invalid JSON") from error
    if manifest.get("revision") != EVIDENCE_REVISION:
        raise ContractError(
            f"current registry no longer uses EvidenceManifest revision {EVIDENCE_REVISION}"
        )
    record = next(
        (
            bridge
            for bridge in manifest.get("bridges", [])
            if bridge.get("language") == profile["language"]
        ),
        None,
    )
    if record is None:
        raise ContractError(f"current manifest lacks {profile['language']}")
    for field in ("downstream_parse", "downstream_execute"):
        if record.get(field, {}).get("status") != "not_run":
            raise ContractError(
                f"runner refuses to upgrade current {profile['language']} {field} claim"
            )
    write_json(output_dir / "current-evidence-manifest.json", manifest)

    source_result = run_command(
        [
            "cargo",
            "run",
            "-q",
            "-p",
            "neume-foreign",
            "--example",
            "downstream_bridge",
            "--",
            "emit",
            profile["generator_profile"],
        ],
        output_dir=output_dir,
        log_name="source-generator",
        timeout=300,
    )
    require_success(source_result, "representative source generation")
    generated = source_result.stdout.encode()
    fixture_path = repository_path(profile["representative"])
    fixture = fixture_path.read_bytes()
    if generated != fixture:
        raise ContractError(
            f"{profile['id']} representative fixture drifted from the Rust corpus helper"
        )
    return manifest, generated


def diagnostic_text(result: subprocess.CompletedProcess[str]) -> str:
    return command_output(result).lower()


def require_rejected(
    result: subprocess.CompletedProcess[str], context: str, markers: tuple[str, ...]
) -> None:
    text = diagnostic_text(result)
    if result.returncode == 0 and not any(marker in text for marker in markers):
        raise ContractError(f"{context} unexpectedly accepted known-invalid source")


def run_tidal(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> tuple[dict[str, Any], list[pathlib.Path]]:
    fixture = repository_path(profile["representative"])
    invalid = repository_path(profile["known_invalid"])
    valid_script = tidal_session(fixture.read_text(encoding="utf-8"), "NEUME_TIDAL_OK")
    invalid_script = tidal_session(invalid.read_text(encoding="utf-8"), "NEUME_TIDAL_BAD")
    command = [
        "ghci",
        "-ignore-dot-ghci",
        "-v0",
        "-package-env",
        "downstream-bridges",
    ]
    valid = run_command(
        command,
        output_dir=output_dir,
        log_name="representative",
        input_text=valid_script,
        timeout=120,
    )
    require_success(valid, "Tidal representative evaluation")
    text = command_output(valid)
    if "NEUME_TIDAL_OK" not in text or "error:" in text.lower():
        raise ContractError("Tidal representative did not reach the acceptance sentinel")
    rejected = run_command(
        command,
        output_dir=output_dir,
        log_name="known-invalid",
        input_text=invalid_script,
        timeout=120,
    )
    require_rejected(rejected, "Tidal", ("error:", "parse error"))
    return {
        "representative_evaluated": True,
        "known_invalid_rejected": True,
        "audio_rendered": False,
    }, []


def tidal_session(source: str, sentinel: str) -> str:
    return "\n".join(
        [
            ':set prompt ""',
            ':set prompt-cont ""',
            ":set -XOverloadedStrings",
            "import Sound.Tidal.Context",
            "let p _ value = value",
            "let setcps = id",
            source.rstrip(),
            f'putStrLn "{sentinel}"',
            ":quit",
            "",
        ]
    )


def run_supercollider(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> tuple[dict[str, Any], list[pathlib.Path]]:
    with tempfile.TemporaryDirectory(prefix="neume-sc-") as temp_name:
        temp = pathlib.Path(temp_name)
        data_home = temp / ".local" / "share" / "SuperCollider"
        data_home.mkdir(parents=True)
        config_home = temp / ".config" / "SuperCollider"
        config_home.mkdir(parents=True)
        valid_script = temp / "representative.scd"
        invalid_script = temp / "known-invalid.scd"
        valid_script.write_text(
            repository_path(profile["representative"]).read_text(encoding="utf-8")
            + '\n"NEUME_SC_OK".postln;\n0.exit;\n',
            encoding="utf-8",
        )
        invalid_script.write_text(
            repository_path(profile["known_invalid"]).read_text(encoding="utf-8")
            + '\n"NEUME_SC_BAD".postln;\n0.exit;\n',
            encoding="utf-8",
        )
        # An error in the daemon's entry file leaves sclang waiting.
        # Catch and report the error in a valid wrapper so the process exits.
        invalid_wrapper = temp / "probe-invalid.scd"
        invalid_wrapper.write_text(
            f"try {{ thisProcess.interpreter.executeFile({json.dumps(str(invalid_script))}); }}"
            " { |error| error.reportError; };\n1.exit;\n",
            encoding="utf-8",
        )
        environment = dict(os.environ)
        environment["HOME"] = str(temp)
        if sys.platform != "darwin":
            environment["QT_QPA_PLATFORM"] = "offscreen"
        base = ["sclang", "-D"]
        config = os.environ.get("NEUME_SCLANG_CONFIG")
        if config:
            base.extend(["-l", config])
        valid = run_command(
            [*base, str(valid_script)],
            output_dir=output_dir,
            log_name="representative",
            environment=environment,
            timeout=180,
        )
        require_success(valid, "SuperCollider representative evaluation")
        valid_text = command_output(valid)
        if "NEUME_SC_OK" not in valid_text or "error:" in valid_text.lower():
            raise ContractError(
                "SuperCollider representative did not reach the acceptance sentinel"
            )
        rejected = run_command(
            [*base, str(invalid_wrapper)],
            output_dir=output_dir,
            log_name="known-invalid",
            environment=environment,
            timeout=180,
        )
        require_rejected(rejected, "SuperCollider", ("error:", "syntax error"))
    return {
        "representative_evaluated": True,
        "known_invalid_rejected": True,
        "audio_server_started": False,
    }, []


def run_lilypond(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> tuple[dict[str, Any], list[pathlib.Path]]:
    output_base = output_dir / "representative"
    valid = run_command(
        [
            "lilypond",
            "-dno-point-and-click",
            "-o",
            str(output_base),
            str(repository_path(profile["representative"])),
        ],
        output_dir=output_dir,
        log_name="representative",
        timeout=180,
    )
    require_success(valid, "LilyPond representative engraving")
    pdf = output_dir / "representative.pdf"
    if not pdf.is_file() or pdf.stat().st_size == 0:
        raise ContractError("LilyPond did not produce a nonempty PDF")
    rejected = run_command(
        [
            "lilypond",
            "-dno-point-and-click",
            "-o",
            str(output_dir / "known-invalid"),
            str(repository_path(profile["known_invalid"])),
        ],
        output_dir=output_dir,
        log_name="known-invalid",
        timeout=180,
    )
    require_rejected(rejected, "LilyPond", ("error:", "fatal error"))
    return {
        "representative_parsed": True,
        "pdf_engraved": True,
        "known_invalid_rejected": True,
    }, [pdf]


def run_csound(
    profile: dict[str, Any], output_dir: pathlib.Path
) -> tuple[dict[str, Any], list[pathlib.Path]]:
    source = repository_path(profile["representative"])
    syntax = run_command(
        ["csound", "--syntax-check-only", str(source)],
        output_dir=output_dir,
        log_name="representative-parse",
        timeout=120,
    )
    require_success(syntax, "Csound representative syntax check")
    wav = output_dir / "representative.wav"
    rendered = run_command(
        ["csound", "-d", "-m0", "-W", "-o", str(wav), str(source)],
        output_dir=output_dir,
        log_name="representative-render",
        timeout=180,
    )
    require_success(rendered, "Csound representative render")
    if not wav.is_file() or wav.stat().st_size == 0:
        raise ContractError("Csound did not produce a nonempty WAV")
    rejected = run_command(
        ["csound", "--syntax-check-only", str(repository_path(profile["known_invalid"]))],
        output_dir=output_dir,
        log_name="known-invalid",
        timeout=120,
    )
    require_rejected(rejected, "Csound", ("error", "unknown", "cannot compile"))
    golden = load_json(repository_path(profile["golden"]))
    analysis = analyze_csound_wav(wav, golden)
    write_json(output_dir / "golden-analysis.json", analysis)
    return {
        "representative_parsed": True,
        "wav_rendered": True,
        "known_invalid_rejected": True,
        "golden": analysis,
        "losses": golden["score_profile"],
        "controls": golden["controls"],
        "failure_contract": golden["known_failure"],
    }, [wav, output_dir / "golden-analysis.json"]


def analyze_csound_wav(path: pathlib.Path, golden: dict[str, Any]) -> dict[str, Any]:
    with wave.open(str(path), "rb") as sound:
        channels = sound.getnchannels()
        sample_width = sound.getsampwidth()
        sample_rate = sound.getframerate()
        frame_count = sound.getnframes()
        frames = sound.readframes(frame_count)
    if channels != 1:
        raise ContractError(f"Csound golden must be mono, got {channels} channels")
    expected_rate = int(golden["sample_rate_hz"])
    rate_tolerance = int(golden["sample_rate_tolerance_hz"])
    if abs(sample_rate - expected_rate) > rate_tolerance:
        raise ContractError(
            f"Csound sample rate is {sample_rate}, expected {expected_rate}"
        )
    samples = decode_pcm(frames, sample_width)
    duration = frame_count / sample_rate
    expected_duration = float(golden["duration_seconds"])
    duration_tolerance = float(golden["duration_tolerance_seconds"])
    if abs(duration - expected_duration) > duration_tolerance:
        raise ContractError(
            f"Csound duration is {duration:.6f}s, expected {expected_duration:.6f}s"
        )

    tempo = float(golden["tempo_bpm"])
    seconds_per_beat = 60.0 / tempo
    measured_notes = []
    for note in golden["notes"]:
        start = float(note["start_beats"]) * seconds_per_beat
        note_duration = float(note["duration_beats"]) * seconds_per_beat
        window_start = int((start + min(0.08, note_duration * 0.2)) * sample_rate)
        window_end = int((start + note_duration - min(0.08, note_duration * 0.2)) * sample_rate)
        window = samples[window_start:window_end]
        frequency, rms = estimate_frequency(window, sample_rate)
        expected_frequency = float(note["frequency_hz"])
        if abs(frequency - expected_frequency) > float(golden["frequency_tolerance_hz"]):
            raise ContractError(
                f"Csound pitch {note['midi_pitch']} measured {frequency:.3f} Hz, "
                f"expected {expected_frequency:.3f} Hz"
            )
        expected_rms = float(note["amplitude_p5"]) / math.sqrt(2)
        if not math.isclose(rms, expected_rms, rel_tol=float(golden["rms_relative_tolerance"])):
            raise ContractError(
                f"Csound pitch {note['midi_pitch']} measured RMS {rms:.6f}, "
                f"expected {expected_rms:.6f}"
            )
        measured_notes.append(
            {
                "midi_pitch": note["midi_pitch"],
                "expected_frequency_hz": expected_frequency,
                "measured_frequency_hz": frequency,
                "rms": rms,
                "expected_rms": expected_rms,
                "velocity": note["velocity"],
                "amplitude_p5": note["amplitude_p5"],
            }
        )
    return {
        "duration_seconds": duration,
        "expected_duration_seconds": expected_duration,
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_width_bytes": sample_width,
        "notes": measured_notes,
    }


def decode_pcm(frames: bytes, width: int) -> list[float]:
    if width == 1:
        return [(value - 128) / 128.0 for value in frames]
    if width == 2:
        values = struct.unpack(f"<{len(frames) // 2}h", frames)
        return [value / 32768.0 for value in values]
    if width == 3:
        output = []
        for index in range(0, len(frames), 3):
            raw = int.from_bytes(frames[index : index + 3], "little", signed=False)
            if raw & 0x800000:
                raw -= 1 << 24
            output.append(raw / 8388608.0)
        return output
    if width == 4:
        values = struct.unpack(f"<{len(frames) // 4}i", frames)
        return [value / 2147483648.0 for value in values]
    raise ContractError(f"unsupported Csound WAV sample width: {width}")


def estimate_frequency(samples: list[float], sample_rate: int) -> tuple[float, float]:
    if len(samples) < 2:
        raise ContractError("Csound analysis window is empty")
    mean = sum(samples) / len(samples)
    centered = [sample - mean for sample in samples]
    rms = math.sqrt(sum(sample * sample for sample in centered) / len(centered))
    positive_crossings = [
        index
        for index, (left, right) in enumerate(zip(centered, centered[1:]))
        if left <= 0.0 < right
    ]
    if len(positive_crossings) < 2:
        raise ContractError("Csound analysis could not find a stable oscillator period")
    periods = len(positive_crossings) - 1
    sample_span = positive_crossings[-1] - positive_crossings[0]
    return periods * sample_rate / sample_span, rms


def invocation(profile: dict[str, Any], path: pathlib.Path) -> dict[str, Any]:
    return {
        "target": profile["target"],
        "runner": profile["runner"],
        "invocation_profile": profile["invocation_profile"],
        "provenance": {
            "corpus": "neume-downstream-representative-v1",
            "artifact": str(path.relative_to(ROOT)),
            "artifact_sha256": sha256(path),
        },
    }


def artifact_records(paths: list[pathlib.Path]) -> list[dict[str, Any]]:
    return [
        {
            "path": str(path.name),
            "sha256": sha256(path),
            "bytes": path.stat().st_size,
        }
        for path in paths
    ]


def run_profile(identifier: str, output_dir: pathlib.Path) -> None:
    validate_static()
    profile = profile_by_id(identifier)
    output_dir.mkdir(parents=True, exist_ok=True)
    version_reports = run_version_probes(profile, output_dir)
    manifest, generated = current_manifest_and_source(profile, output_dir)
    bridge_record = next(
        bridge
        for bridge in manifest["bridges"]
        if bridge["language"] == profile["language"]
    )

    handlers = {
        "tidal": run_tidal,
        "super_collider": run_supercollider,
        "csound": run_csound,
        "lilypond": run_lilypond,
    }
    checks, output_artifacts = handlers[profile["language"]](profile, output_dir)
    representative = repository_path(profile["representative"])
    invalid = repository_path(profile["known_invalid"])
    positive_invocation = invocation(profile, representative)
    invalid_invocation = invocation(profile, invalid)
    evidence = {
        "evidence_revision": EVIDENCE_REVISION,
        "generated_at_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "profile": profile["id"],
        "language": profile["language"],
        "canonical_manifest_updated": False,
        "canonical_manifest_sha256": sha256_bytes(
            json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode()
        ),
        "canonical_bridge_record": bridge_record,
        "runner_version_probes": version_reports,
        "representative": {
            "downstream_parse": {
                "status": "verified",
                "invocation": positive_invocation,
                "cases": 1,
            },
            "downstream_execute": {
                "status": "verified",
                "invocation": positive_invocation,
                "cases": 1,
            },
        },
        "known_invalid": {
            "downstream_parse": {
                "status": "rejected",
                "invocation": invalid_invocation,
                "detail": "pinned runner rejected the known-invalid fixture",
            }
        },
        "checks": checks,
        "artifacts": artifact_records(output_artifacts),
        "generated_source_sha256": sha256_bytes(generated),
    }
    write_json(output_dir / "evidence.json", evidence)


def record_not_run(output: pathlib.Path) -> None:
    validate_static()
    document = profiles_document()
    records = []
    for profile in document["profiles"]:
        executable = profile["version_probes"][0]["command"][0]
        availability = "present but deliberately not invoked" if shutil.which(executable) else "absent"
        reason = (
            f"{executable} was {availability}; record-not-run never executes downstream tools"
        )
        records.append(
            {
                "language": profile["language"],
                "invocation_profile": profile["invocation_profile"],
                "downstream_parse": {"status": "not_run", "reason": reason},
                "downstream_execute": {"status": "not_run", "reason": reason},
            }
        )
    write_json(
        output,
        {
            "evidence_revision": EVIDENCE_REVISION,
            "canonical_manifest_updated": False,
            "profiles": records,
        },
    )


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("validate")
    run = commands.add_parser("run")
    run.add_argument("--profile", required=True)
    run.add_argument("--output-dir", type=pathlib.Path, required=True)
    not_run = commands.add_parser("record-not-run")
    not_run.add_argument("--output", type=pathlib.Path, required=True)
    return parser.parse_args()


def main() -> int:
    arguments = parse_arguments()
    try:
        if arguments.command == "validate":
            validate_static()
            print("PASS: downstream bridge repository contract")
        elif arguments.command == "run":
            run_profile(arguments.profile, arguments.output_dir.resolve())
            print(f"PASS: {arguments.profile}")
        else:
            record_not_run(arguments.output.resolve())
            print(f"PASS: wrote honest not-run evidence to {arguments.output}")
    except ContractError as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
