#!/usr/bin/env python3
"""Collect, verify, assess, and redact Neume stage soak evidence.

This module deliberately does not instrument Neume. It packages the evidence
written by the runtime and its existing adapters into a bounded, verifiable
envelope.
"""

from __future__ import annotations

import argparse
import copy
import datetime as dt
import hashlib
import json
import re
import shutil
import sys
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any, Iterable


SCHEMA_VERSION = 1
MATRIX_VERSION = 1
EIGHT_HOURS_SECONDS = 8 * 60 * 60
MAX_ARTIFACT_COUNT = 256
MAX_ARTIFACT_BYTES = 16 * 1024 * 1024
MAX_BUNDLE_BYTES = 256 * 1024 * 1024
MAX_MANIFEST_BYTES = 4 * 1024 * 1024

REQUIRED_ARTIFACT_KINDS = frozenset(
    {
        "performance_log",
        "replay_report",
        "runtime_telemetry",
        "audio_profile",
        "audio_device_catalog",
        "plugin_discovery",
        "midi_clock_status",
        "osc_status",
        "link_audio_status",
        "open_engine_evidence",
        "edit_evidence",
        "reconnect_evidence",
        "save_reload_evidence",
    }
)

REQUIRED_VERSION_KEYS = frozenset(
    {
        "neume_revision",
        "operating_system",
        "audio_driver",
        "audio_interface_firmware",
        "midi_controller_firmware",
        "midi_clock_firmware",
        "clap_plugin",
        "vst3_plugin",
        "osc_peer",
        "link_audio_peer",
        "open_engine",
    }
)
MAX_VERSION_ENTRIES = 64
MAX_VERSION_KEY_LENGTH = 64
MAX_VERSION_VALUE_LENGTH = 256

MATRIX_PHASES = (
    ("establish_topology", 900),
    ("baseline_performance", 3_600),
    ("live_edits", 5_400),
    ("midi_controller_and_clock", 3_600),
    ("osc_and_link_audio", 3_600),
    ("audio_reconnect", 3_600),
    ("plugins_and_open_engine", 3_600),
    ("project_save_reload", 1_800),
    ("sustained_close", 2_700),
)

ANOMALY_CATEGORIES = frozenset(
    {
        "transport_stop",
        "silence",
        "fallback",
        "dropped_update",
        "memory",
        "queue",
        "other",
    }
)
TERMINAL_STATES = frozenset({"not_run", "completed", "failed"})

FORBIDDEN_AUDIO_SUFFIXES = frozenset(
    {".wav", ".wave", ".aif", ".aiff", ".flac", ".mp3", ".ogg", ".m4a", ".aac"}
)
FORBIDDEN_SOURCE_SUFFIXES = frozenset(
    {
        ".c",
        ".cc",
        ".cpp",
        ".csd",
        ".go",
        ".h",
        ".hpp",
        ".java",
        ".js",
        ".kt",
        ".neu",
        ".neume",
        ".orc",
        ".pd",
        ".py",
        ".rb",
        ".rs",
        ".scd",
        ".sco",
        ".sh",
        ".tidal",
        ".ts",
    }
)
FORBIDDEN_STRUCTURED_KEYS = frozenset(
    {
        "api_key",
        "access_token",
        "auth_token",
        "authorization",
        "bearer_token",
        "client_secret",
        "code",
        "credential",
        "credentials",
        "password",
        "private_key",
        "program_source",
        "raw_audio",
        "secret",
        "source_code",
        "script_source",
        "source_text",
        "token",
    }
)
USER_PATH_PATTERN = re.compile(
    rb"(?:/Users/[^\s\x00]+|/home/[^\s\x00]+|[A-Za-z]:\\Users\\[^\s\x00]+)"
)
CREDENTIAL_PATTERN = re.compile(
    rb"(?i)(?:api[_-]?key|access[_-]?token|auth[_-]?token|password|authorization|bearer|client[_-]?secret|private[_-]?key)\s*[:=]\s*[^\s,;}]+"
)
SOURCE_PATTERN = re.compile(
    rb"(?im)^\s*(?:tempo\s*=|voice\s+[A-Za-z_]|track\s+[A-Za-z_].*\{|pattern\s+[A-Za-z_].*\{)"
)
AUDIO_SIGNATURES = (
    (0, b"fLaC"),
    (0, b"ID3"),
    (0, b"OggS"),
    (0, b"RIFF"),
    (0, b"FORM"),
    (4, b"ftyp"),
)


class SoakError(RuntimeError):
    """One or more stage soak invariants were violated."""


@dataclass(frozen=True)
class Assessment:
    """Structured result returned by manifest assessment."""

    valid: bool
    acceptance_status: str
    findings: tuple[str, ...]

    def as_dict(self) -> dict[str, Any]:
        return {
            "schema_version": SCHEMA_VERSION,
            "valid": self.valid,
            "acceptance_status": self.acceptance_status,
            "findings": list(self.findings),
        }


def read_json(path: Path) -> dict[str, Any]:
    try:
        if path.stat().st_size > MAX_MANIFEST_BYTES:
            raise SoakError(f"JSON exceeds the {MAX_MANIFEST_BYTES} byte limit: {path}")
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise SoakError(f"cannot read JSON {path}: {error}") from error
    if not isinstance(value, dict):
        raise SoakError(f"JSON root must be an object: {path}")
    return value


def write_json(path: Path, value: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def parse_time(value: Any, field: str, findings: list[str]) -> dt.datetime | None:
    if not isinstance(value, str):
        findings.append(f"{field} must be an RFC 3339 timestamp")
        return None
    try:
        parsed = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        findings.append(f"{field} must be an RFC 3339 timestamp")
        return None
    if parsed.tzinfo is None:
        findings.append(f"{field} must include a UTC offset")
        return None
    return parsed


def require_keys(
    value: Any,
    required: set[str],
    allowed: set[str],
    field: str,
    findings: list[str],
) -> dict[str, Any] | None:
    if not isinstance(value, dict):
        findings.append(f"{field} must be an object")
        return None
    missing = sorted(required - value.keys())
    extra = sorted(value.keys() - allowed)
    if missing:
        findings.append(f"{field} is missing keys: {', '.join(missing)}")
    if extra:
        findings.append(f"{field} has unknown keys: {', '.join(extra)}")
    return value


def safe_relative_path(value: Any, field: str, findings: list[str]) -> PurePosixPath | None:
    if not isinstance(value, str) or not value:
        findings.append(f"{field} must be a nonempty relative POSIX path")
        return None
    if "\\" in value:
        findings.append(f"{field} must use POSIX separators")
        return None
    path = PurePosixPath(value)
    if path.is_absolute() or ".." in path.parts or "." in path.parts:
        findings.append(f"{field} must remain within the evidence root")
        return None
    return path


def _validate_topology(value: Any, findings: list[str]) -> None:
    topology = require_keys(
        value,
        {"audio", "midi", "plugins", "osc", "link_audio", "open_engine"},
        {"audio", "midi", "plugins", "osc", "link_audio", "open_engine"},
        "topology",
        findings,
    )
    if topology is None:
        return

    audio = require_keys(
        topology.get("audio"),
        {"profile_id", "interface", "input_channels", "output_channels"},
        {"profile_id", "interface", "input_channels", "output_channels"},
        "topology.audio",
        findings,
    )
    if audio is not None:
        for key in ("profile_id", "interface"):
            if not isinstance(audio.get(key), str) or not audio[key].strip():
                findings.append(f"topology.audio.{key} must be nonempty")
        for key in ("input_channels", "output_channels"):
            if not isinstance(audio.get(key), int) or audio[key] < 2:
                findings.append(f"topology.audio.{key} must be at least 2")

    midi = require_keys(
        topology.get("midi"),
        {"controller", "clock_source"},
        {"controller", "clock_source"},
        "topology.midi",
        findings,
    )
    if midi is not None:
        for key in ("controller", "clock_source"):
            if not isinstance(midi.get(key), str) or not midi[key].strip():
                findings.append(f"topology.midi.{key} must be nonempty")

    plugins = topology.get("plugins")
    if not isinstance(plugins, list):
        findings.append("topology.plugins must be an array")
    else:
        formats = set()
        for index, plugin in enumerate(plugins):
            checked = require_keys(
                plugin,
                {"format", "name", "version"},
                {"format", "name", "version"},
                f"topology.plugins[{index}]",
                findings,
            )
            if checked is None:
                continue
            if checked.get("format") not in {"clap", "vst3"}:
                findings.append(f"topology.plugins[{index}].format must be clap or vst3")
            else:
                formats.add(checked["format"])
            for key in ("name", "version"):
                if not isinstance(checked.get(key), str) or not checked[key].strip():
                    findings.append(f"topology.plugins[{index}].{key} must be nonempty")
        if formats != {"clap", "vst3"}:
            findings.append("topology.plugins must identify at least one CLAP and one VST3 plugin")

    for key in ("osc", "link_audio", "open_engine"):
        checked = require_keys(
            topology.get(key),
            {"adapter", "version"},
            {"adapter", "version"},
            f"topology.{key}",
            findings,
        )
        if checked is not None:
            for child in ("adapter", "version"):
                if not isinstance(checked.get(child), str) or not checked[child].strip():
                    findings.append(f"topology.{key}.{child} must be nonempty")


def _validate_phases(
    value: Any,
    manifest_started: dt.datetime | None,
    manifest_ended: dt.datetime | None,
    findings: list[str],
) -> None:
    if not isinstance(value, list):
        findings.append("phases must be an array")
        return
    if len(value) != len(MATRIX_PHASES):
        findings.append(f"phases must contain exactly {len(MATRIX_PHASES)} matrix entries")
    parsed_intervals: list[tuple[str, dt.datetime | None, dt.datetime | None]] = []
    for index, phase in enumerate(value):
        checked = require_keys(
            phase,
            {"id", "planned_seconds", "status", "started_at", "ended_at"},
            {"id", "planned_seconds", "status", "started_at", "ended_at"},
            f"phases[{index}]",
            findings,
        )
        if checked is None:
            continue
        phase_id = checked.get("id")
        if index >= len(MATRIX_PHASES):
            findings.append(f"phases[{index}].id is not in matrix version {MATRIX_VERSION}")
            continue
        expected_id, expected_seconds = MATRIX_PHASES[index]
        if phase_id != expected_id:
            findings.append(
                f"phases[{index}] must be {expected_id} to preserve matrix order"
            )
        if checked.get("planned_seconds") != expected_seconds:
            findings.append(f"phase {phase_id or index} has the wrong planned duration")
        if checked.get("status") != "completed":
            findings.append(f"phase {phase_id or index} is not completed")
        started = parse_time(
            checked.get("started_at"), f"phase {phase_id or index}.started_at", findings
        )
        ended = parse_time(
            checked.get("ended_at"), f"phase {phase_id or index}.ended_at", findings
        )
        parsed_intervals.append((str(phase_id), started, ended))
        if started is not None and ended is not None:
            if ended < started:
                findings.append(f"phase {phase_id or index} ends before it starts")
            elif (ended - started).total_seconds() < expected_seconds:
                findings.append(f"phase {phase_id or index} is shorter than planned")

    if parsed_intervals:
        first_started = parsed_intervals[0][1]
        if first_started is not None and manifest_started is not None and first_started != manifest_started:
            findings.append("first phase must start at manifest started_at")
        for index in range(1, len(parsed_intervals)):
            previous_end = parsed_intervals[index - 1][2]
            current_start = parsed_intervals[index][1]
            if previous_end is not None and current_start is not None and current_start != previous_end:
                relation = "overlaps" if current_start < previous_end else "has a gap after"
                findings.append(
                    f"phase {parsed_intervals[index][0]} {relation} the prior phase"
                )
        last_ended = parsed_intervals[-1][2]
        if last_ended is not None and manifest_ended is not None and last_ended != manifest_ended:
            findings.append("final phase must end at manifest ended_at")


def _validate_versions(value: Any, state: Any, findings: list[str]) -> None:
    if not isinstance(value, dict) or not value:
        findings.append("versions must identify at least one component")
        return
    if len(value) > MAX_VERSION_ENTRIES:
        findings.append(f"versions must contain at most {MAX_VERSION_ENTRIES} entries")
    for key, version in value.items():
        if not isinstance(key, str) or not key or len(key) > MAX_VERSION_KEY_LENGTH:
            findings.append(
                f"versions keys must contain 1 to {MAX_VERSION_KEY_LENGTH} characters"
            )
        if (
            not isinstance(version, str)
            or not version
            or len(version) > MAX_VERSION_VALUE_LENGTH
        ):
            findings.append(
                f"versions.{key} must contain 1 to {MAX_VERSION_VALUE_LENGTH} characters"
            )
    if state != "not_run":
        missing = sorted(REQUIRED_VERSION_KEYS - value.keys())
        if missing:
            findings.append(f"versions are missing stage categories: {', '.join(missing)}")


def _validate_artifacts(
    value: Any,
    evidence_root: Path | None,
    verify_integrity: bool,
    findings: list[str],
) -> None:
    if not isinstance(value, list):
        findings.append("artifacts must be an array")
        return
    if len(value) > MAX_ARTIFACT_COUNT:
        findings.append(f"artifact count exceeds {MAX_ARTIFACT_COUNT}")
    kinds: set[str] = set()
    total = 0
    paths: set[str] = set()
    for index, artifact in enumerate(value):
        checked = require_keys(
            artifact,
            {"kind", "path", "size_bytes", "sha256"},
            {"kind", "path", "size_bytes", "sha256"},
            f"artifacts[{index}]",
            findings,
        )
        if checked is None:
            continue
        kind = checked.get("kind")
        if kind not in REQUIRED_ARTIFACT_KINDS:
            findings.append(f"artifacts[{index}].kind is not an existing evidence owner")
        else:
            kinds.add(kind)
        relative = safe_relative_path(checked.get("path"), f"artifacts[{index}].path", findings)
        if relative is not None:
            rendered = relative.as_posix()
            if rendered in paths:
                findings.append(f"artifact path is repeated: {rendered}")
            paths.add(rendered)
        size = checked.get("size_bytes")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            findings.append(f"artifacts[{index}].size_bytes must be a nonnegative integer")
        else:
            total += size
            if size > MAX_ARTIFACT_BYTES:
                findings.append(f"artifacts[{index}] exceeds the per-file byte limit")
        digest = checked.get("sha256")
        if not isinstance(digest, str) or re.fullmatch(r"[0-9a-f]{64}", digest) is None:
            findings.append(f"artifacts[{index}].sha256 must be lowercase SHA-256")

        if verify_integrity and evidence_root is not None and relative is not None:
            candidate = evidence_root.joinpath(*relative.parts)
            try:
                resolved_root = evidence_root.resolve(strict=True)
                resolved = candidate.resolve(strict=True)
                resolved.relative_to(resolved_root)
            except (OSError, ValueError):
                findings.append(f"artifact is missing or escapes the evidence root: {relative}")
                continue
            if candidate.is_symlink() or not resolved.is_file():
                findings.append(f"artifact must be a regular, non-symlink file: {relative}")
                continue
            actual_size = resolved.stat().st_size
            if isinstance(size, int) and actual_size != size:
                findings.append(f"artifact size mismatch: {relative}")
            if isinstance(digest, str) and sha256(resolved) != digest:
                findings.append(f"artifact hash mismatch: {relative}")
    if total > MAX_BUNDLE_BYTES:
        findings.append(f"artifact bytes exceed the {MAX_BUNDLE_BYTES} byte bundle limit")
    missing = sorted(REQUIRED_ARTIFACT_KINDS - kinds)
    if missing:
        findings.append(f"artifacts are missing evidence owners: {', '.join(missing)}")


def _validate_anomalies(value: Any, findings: list[str]) -> None:
    if not isinstance(value, list):
        findings.append("anomalies must be an array")
        return
    identifiers: set[str] = set()
    for index, anomaly in enumerate(value):
        checked = require_keys(
            anomaly,
            {"id", "category", "observed_at", "disposition", "explanation", "owner"},
            {"id", "category", "observed_at", "disposition", "explanation", "owner"},
            f"anomalies[{index}]",
            findings,
        )
        if checked is None:
            continue
        identifier = checked.get("id")
        if not isinstance(identifier, str) or not identifier:
            findings.append(f"anomalies[{index}].id must be nonempty")
        elif identifier in identifiers:
            findings.append(f"anomaly id is repeated: {identifier}")
        else:
            identifiers.add(identifier)
        if checked.get("category") not in ANOMALY_CATEGORIES:
            findings.append(f"anomalies[{index}].category is unknown")
        parse_time(checked.get("observed_at"), f"anomalies[{index}].observed_at", findings)
        disposition = checked.get("disposition")
        if disposition not in {"explained", "unexplained"}:
            findings.append(f"anomalies[{index}].disposition must be explained or unexplained")
        if disposition == "unexplained":
            findings.append(f"anomaly {identifier or index} remains unexplained")
        for key in ("explanation", "owner"):
            if not isinstance(checked.get(key), str) or not checked[key].strip():
                findings.append(f"anomalies[{index}].{key} must be nonempty")


def _validate_resources(limits_value: Any, measurements_value: Any, findings: list[str]) -> None:
    initial_finding_count = len(findings)
    fields = {"max_rss_growth_bytes", "max_queue_depth", "max_audio_dropouts"}
    limits = require_keys(limits_value, fields, fields, "limits", findings)
    measurement_fields = {
        "baseline_rss_bytes",
        "peak_rss_bytes",
        "peak_queue_depth",
        "audio_dropouts",
    }
    measurements = require_keys(
        measurements_value,
        measurement_fields,
        measurement_fields,
        "measurements",
        findings,
    )
    if limits is None or measurements is None:
        return
    for key in fields:
        if not isinstance(limits.get(key), int) or isinstance(limits.get(key), bool) or limits[key] < 0:
            findings.append(f"limits.{key} must be a nonnegative integer")
    for key in measurement_fields:
        if (
            not isinstance(measurements.get(key), int)
            or isinstance(measurements.get(key), bool)
            or measurements[key] < 0
        ):
            findings.append(f"measurements.{key} must be a nonnegative integer")
    if len(findings) != initial_finding_count:
        return
    growth = measurements["peak_rss_bytes"] - measurements["baseline_rss_bytes"]
    if growth > limits["max_rss_growth_bytes"]:
        findings.append("memory growth exceeds the declared bound")
    if measurements["peak_queue_depth"] > limits["max_queue_depth"]:
        findings.append("queue depth exceeds the declared bound")
    if measurements["audio_dropouts"] > limits["max_audio_dropouts"]:
        findings.append("audio dropouts exceed the declared bound")
    if measurements["peak_rss_bytes"] < measurements["baseline_rss_bytes"]:
        findings.append("peak resident memory cannot be below the baseline")


def assess_manifest(
    manifest: dict[str, Any],
    *,
    evidence_root: Path | None = None,
    verify_integrity: bool = True,
) -> Assessment:
    """Validate exact schema and acceptance invariants for one manifest."""
    findings: list[str] = []
    allowed = {
        "schema_version",
        "matrix_version",
        "run_id",
        "state",
        "planned_duration_seconds",
        "started_at",
        "ended_at",
        "physical_execution",
        "hosted_ci",
        "versions",
        "topology",
        "phases",
        "artifacts",
        "limits",
        "measurements",
        "anomalies",
    }
    required = set(allowed)
    require_keys(manifest, required, allowed, "manifest", findings)
    if manifest.get("schema_version") != SCHEMA_VERSION:
        findings.append(f"schema_version must be {SCHEMA_VERSION}")
    if manifest.get("matrix_version") != MATRIX_VERSION:
        findings.append(f"matrix_version must be {MATRIX_VERSION}")
    if not isinstance(manifest.get("run_id"), str) or not manifest.get("run_id", "").strip():
        findings.append("run_id must be nonempty")
    state = manifest.get("state")
    if state not in TERMINAL_STATES:
        findings.append("state must be not_run, completed, or failed")
    if manifest.get("planned_duration_seconds") != EIGHT_HOURS_SECONDS:
        findings.append(f"planned_duration_seconds must be {EIGHT_HOURS_SECONDS}")
    if not isinstance(manifest.get("physical_execution"), bool):
        findings.append("physical_execution must be boolean")
    if manifest.get("hosted_ci") is not False:
        findings.append("hosted_ci must be false")
    _validate_versions(manifest.get("versions"), state, findings)

    if state == "not_run":
        if manifest.get("physical_execution") is not False:
            findings.append("not_run must set physical_execution to false")
        if manifest.get("started_at") is not None or manifest.get("ended_at") is not None:
            findings.append("not_run must not claim run timestamps")
        if manifest.get("topology") not in (None, {}):
            findings.append("not_run must not claim physical topology")
        if manifest.get("phases") != [] or manifest.get("artifacts") != []:
            findings.append("not_run must not claim phases or artifacts")
        if manifest.get("limits") is not None:
            findings.append("not_run must not claim resource limits")
        if manifest.get("measurements") not in (None, {}):
            findings.append("not_run must not claim measurements")
        if manifest.get("anomalies") != []:
            findings.append("not_run must not claim anomalies")
        return Assessment(not findings, "not_run" if not findings else "invalid", tuple(findings))

    started = parse_time(manifest.get("started_at"), "started_at", findings)
    ended = parse_time(manifest.get("ended_at"), "ended_at", findings)
    if started is not None and ended is not None:
        if ended < started:
            findings.append("ended_at precedes started_at")
        elif (ended - started).total_seconds() < EIGHT_HOURS_SECONDS:
            findings.append("physical run is shorter than eight hours")
    if manifest.get("physical_execution") is not True:
        findings.append("a terminal physical run must set physical_execution to true")

    _validate_topology(manifest.get("topology"), findings)
    _validate_phases(manifest.get("phases"), started, ended, findings)
    _validate_artifacts(manifest.get("artifacts"), evidence_root, verify_integrity, findings)
    _validate_anomalies(manifest.get("anomalies"), findings)
    _validate_resources(manifest.get("limits"), manifest.get("measurements"), findings)

    if state == "failed":
        return Assessment(not findings, "failed" if not findings else "invalid", tuple(findings))
    return Assessment(not findings, "accepted" if not findings else "rejected", tuple(findings))


def _source_candidate(input_root: Path, value: Any) -> Path:
    findings: list[str] = []
    relative = safe_relative_path(value, "artifact.path", findings)
    if relative is None:
        raise SoakError("; ".join(findings))
    try:
        root = input_root.resolve(strict=True)
        candidate = input_root.joinpath(*relative.parts)
        resolved = candidate.resolve(strict=True)
        resolved.relative_to(root)
    except (OSError, ValueError) as error:
        raise SoakError(f"artifact is missing or escapes input root: {relative}") from error
    if candidate.is_symlink() or not resolved.is_file():
        raise SoakError(f"artifact must be a regular, non-symlink file: {relative}")
    return resolved


def collect(draft: dict[str, Any], input_root: Path, output_root: Path) -> dict[str, Any]:
    """Copy only explicitly listed evidence into a bounded bundle."""
    if output_root.exists():
        if not output_root.is_dir() or any(output_root.iterdir()):
            raise SoakError(f"output directory must be absent or empty: {output_root}")
    artifacts = draft.get("artifacts")
    if not isinstance(artifacts, list) or not artifacts:
        raise SoakError("draft artifacts must be a nonempty array")
    if len(artifacts) > MAX_ARTIFACT_COUNT:
        raise SoakError(f"artifact count exceeds {MAX_ARTIFACT_COUNT}")
    output = copy.deepcopy(draft)
    output["artifacts"] = []
    total = 0
    seen: set[str] = set()
    for index, artifact in enumerate(artifacts):
        if not isinstance(artifact, dict) or set(artifact) != {"kind", "path"}:
            raise SoakError(f"draft artifact {index} must contain only kind and path")
        kind = artifact.get("kind")
        if kind not in REQUIRED_ARTIFACT_KINDS:
            raise SoakError(f"draft artifact {index} has unknown kind")
        if kind in seen:
            raise SoakError(f"draft repeats evidence owner: {kind}")
        seen.add(kind)
        source = _source_candidate(input_root, artifact.get("path"))
        size = source.stat().st_size
        if size > MAX_ARTIFACT_BYTES:
            raise SoakError(f"artifact exceeds per-file byte limit: {artifact['path']}")
        total += size
        if total > MAX_BUNDLE_BYTES:
            raise SoakError("artifact bytes exceed bundle limit")
        suffix = source.suffix.lower() or ".dat"
        destination_relative = PurePosixPath("artifacts") / f"{index:03d}-{kind}{suffix}"
        destination = output_root.joinpath(*destination_relative.parts)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, destination)
        output["artifacts"].append(
            {
                "kind": kind,
                "path": destination_relative.as_posix(),
                "size_bytes": size,
                "sha256": sha256(destination),
            }
        )
    missing = REQUIRED_ARTIFACT_KINDS - seen
    if missing:
        raise SoakError(f"draft is missing evidence owners: {', '.join(sorted(missing))}")
    assessment = assess_manifest(output, evidence_root=output_root)
    if not assessment.valid:
        raise SoakError("collected manifest is invalid: " + "; ".join(assessment.findings))
    write_json(output_root / "manifest.json", output)
    return output


def _walk_structured(value: Any, location: str = "root") -> Iterable[str]:
    if isinstance(value, dict):
        for key, child in value.items():
            normalized = key.lower()
            if normalized in FORBIDDEN_STRUCTURED_KEYS:
                if normalized in {
                    "code",
                    "source_code",
                    "source_text",
                    "program_source",
                    "script_source",
                }:
                    category = "source"
                elif normalized == "raw_audio":
                    category = "audio"
                else:
                    category = "credential or token"
                yield f"forbidden {category} key {key!r} at {location}"
            yield from _walk_structured(child, f"{location}.{key}")
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from _walk_structured(child, f"{location}[{index}]")
    elif isinstance(value, str):
        encoded = value.encode("utf-8", errors="ignore")
        if USER_PATH_PATTERN.search(encoded):
            yield f"absolute user path at {location}"


def inspect_for_publication(path: Path) -> tuple[str, ...]:
    """Return fail-closed leakage findings for one bounded file."""
    findings: list[str] = []
    suffix = path.suffix.lower()
    if suffix in FORBIDDEN_AUDIO_SUFFIXES:
        findings.append(f"audio artifact is forbidden: {path.name}")
    if suffix in FORBIDDEN_SOURCE_SUFFIXES:
        findings.append(f"source artifact is forbidden: {path.name}")
    if path.stat().st_size > MAX_ARTIFACT_BYTES:
        findings.append(f"file exceeds inspection limit: {path.name}")
        return tuple(findings)
    payload = path.read_bytes()
    for offset, signature in AUDIO_SIGNATURES:
        if payload[offset : offset + len(signature)] == signature:
            findings.append(f"audio signature is forbidden: {path.name}")
            break
    if USER_PATH_PATTERN.search(payload):
        findings.append(f"absolute user path is forbidden: {path.name}")
    if CREDENTIAL_PATTERN.search(payload):
        findings.append(f"credential or token is forbidden: {path.name}")
    if SOURCE_PATTERN.search(payload):
        findings.append(f"Neume source is forbidden: {path.name}")
    if suffix == ".json":
        try:
            structured = json.loads(payload)
        except (UnicodeError, json.JSONDecodeError):
            findings.append(f"JSON artifact cannot be inspected: {path.name}")
        else:
            findings.extend(_walk_structured(structured, path.name))
    return tuple(findings)


def redact_for_publication(bundle_root: Path, output: Path) -> dict[str, Any]:
    """Emit a whitelisted local summary after inspecting every input byte."""
    manifest_path = bundle_root / "manifest.json"
    if manifest_path.is_symlink():
        raise SoakError("bundle manifest must not be a symlink")
    if output.exists():
        raise SoakError(f"publication output already exists: {output}")
    manifest = read_json(manifest_path)
    assessment = assess_manifest(manifest, evidence_root=bundle_root)
    if not assessment.valid or assessment.acceptance_status != "accepted":
        raise SoakError(
            "only accepted physical evidence can be published: " + "; ".join(assessment.findings)
        )
    findings = list(inspect_for_publication(manifest_path))
    for artifact in manifest["artifacts"]:
        relative = PurePosixPath(artifact["path"])
        findings.extend(inspect_for_publication(bundle_root.joinpath(*relative.parts)))
    if findings:
        raise SoakError("publication redaction rejected evidence: " + "; ".join(findings))

    topology = manifest["topology"]
    result = {
        "schema_version": SCHEMA_VERSION,
        "publication_kind": "neume_stage_soak_summary",
        "run_id": manifest["run_id"],
        "acceptance_status": "accepted",
        "planned_duration_seconds": manifest["planned_duration_seconds"],
        "started_at": manifest["started_at"],
        "ended_at": manifest["ended_at"],
        "versions": manifest["versions"],
        "capabilities": {
            "audio_input_channels": topology["audio"]["input_channels"],
            "audio_output_channels": topology["audio"]["output_channels"],
            "midi_controller": True,
            "midi_clock": True,
            "plugin_formats": sorted({item["format"] for item in topology["plugins"]}),
            "osc": True,
            "link_audio": True,
            "open_engine": True,
        },
        "phases": [
            {"id": phase["id"], "planned_seconds": phase["planned_seconds"], "status": "completed"}
            for phase in manifest["phases"]
        ],
        "measurements": manifest["measurements"],
        "limits": manifest["limits"],
        "anomalies": [
            {
                "id": anomaly["id"],
                "category": anomaly["category"],
                "disposition": anomaly["disposition"],
            }
            for anomaly in manifest["anomalies"]
        ],
        "evidence": [
            {
                "kind": artifact["kind"],
                "size_bytes": artifact["size_bytes"],
                "sha256": artifact["sha256"],
            }
            for artifact in manifest["artifacts"]
        ],
        "privacy": {
            "raw_source_included": False,
            "raw_audio_included": False,
            "credentials_included": False,
            "absolute_user_paths_included": False,
            "telemetry_sent": False,
        },
    }
    write_json(output, result)
    return result


def _print_assessment(assessment: Assessment) -> None:
    print(json.dumps(assessment.as_dict(), indent=2, sort_keys=True))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    validate = commands.add_parser("validate", help="validate a manifest or collected evidence bundle")
    validate.add_argument("target", type=Path)
    collect_parser = commands.add_parser("collect", help="collect explicitly listed local evidence")
    collect_parser.add_argument("draft", type=Path)
    collect_parser.add_argument("input_root", type=Path)
    collect_parser.add_argument("output_root", type=Path)
    redact = commands.add_parser("redact", help="write a safe publication summary")
    redact.add_argument("bundle", type=Path)
    redact.add_argument("output", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.command == "validate":
            manifest_path = args.target / "manifest.json" if args.target.is_dir() else args.target
            manifest = read_json(manifest_path)
            assessment = assess_manifest(manifest, evidence_root=manifest_path.parent)
            _print_assessment(assessment)
            return 0 if assessment.valid else 1
        if args.command == "collect":
            collect(read_json(args.draft), args.input_root, args.output_root)
            print(args.output_root / "manifest.json")
            return 0
        if args.command == "redact":
            redact_for_publication(args.bundle, args.output)
            print(args.output)
            return 0
    except SoakError as error:
        print(f"stage soak error: {error}", file=sys.stderr)
        return 2
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
