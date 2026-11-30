#!/usr/bin/env python3
"""Probe public Ableton Extensions prerequisites without reading SDK contents."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
from pathlib import Path
import plistlib
import re
import stat
import subprocess
import sys
from typing import Any


SCHEMA_VERSION = 1
MINIMUM_LIVE_VERSION = (12, 4, 5)
MINIMUM_NODE_VERSION = (24, 16, 0)
OFFICIAL_REQUIREMENTS_URL = "https://ableton.github.io/extensions-sdk/"
MAX_PLIST_BYTES = 1024 * 1024
MAX_PATH_BYTES = 4096
MAX_METADATA_BYTES = 512
VERSION_PATTERN = re.compile(r"(?<!\d)(\d+)\.(\d+)(?:\.(\d+))?")
BUILD_PATTERN = re.compile(r"\(([^()]+)\)")
BETA_PATTERN = re.compile(r"\bbeta\b|(?<!\d)\d+\.\d+(?:\.\d+)?b\d+\b", re.IGNORECASE)


class PreflightError(RuntimeError):
    """The preflight itself could not produce trustworthy evidence."""


def bounded_text(value: str | None, field: str, maximum: int) -> str | None:
    if value is None:
        return None
    if not value or len(value.encode("utf-8")) > maximum:
        raise PreflightError(f"{field} must contain 1 to {maximum} UTF-8 bytes")
    return value


def bounded_path(path: Path, field: str) -> Path:
    bounded_text(str(path), field, MAX_PATH_BYTES)
    return path


def parse_version(value: str | None) -> tuple[int, int, int] | None:
    """Extract the first two-part or three-part numeric version."""
    if value is None:
        return None
    match = VERSION_PATTERN.search(value)
    if match is None:
        return None
    major, minor, patch = match.groups()
    return int(major), int(minor), int(patch or 0)


def format_version(value: tuple[int, int, int] | None) -> str | None:
    """Normalize a parsed version for machine comparison."""
    if value is None:
        return None
    return ".".join(str(part) for part in value)


def regular_directory(path: Path) -> tuple[bool, bool, str | None]:
    """Inspect only the path entry, never its directory contents."""
    try:
        metadata = path.lstat()
    except FileNotFoundError:
        return False, False, None
    except OSError as error:
        return False, False, str(error)
    is_symlink = stat.S_ISLNK(metadata.st_mode)
    return stat.S_ISDIR(metadata.st_mode), is_symlink, None


def read_live_plist(app: Path) -> dict[str, Any]:
    """Read public application bundle metadata with a fixed input limit."""
    path = app / "Contents" / "Info.plist"
    try:
        metadata = path.lstat()
        if stat.S_ISLNK(metadata.st_mode) or not stat.S_ISREG(metadata.st_mode):
            raise PreflightError(f"Live Info.plist is not a regular file: {path}")
        if metadata.st_size > MAX_PLIST_BYTES:
            raise PreflightError(f"Live Info.plist exceeds {MAX_PLIST_BYTES} bytes")
        with path.open("rb") as source:
            payload = source.read(MAX_PLIST_BYTES + 1)
        if len(payload) > MAX_PLIST_BYTES:
            raise PreflightError(f"Live Info.plist exceeds {MAX_PLIST_BYTES} bytes")
        value = plistlib.loads(payload)
    except PreflightError:
        raise
    except (OSError, plistlib.InvalidFileException) as error:
        raise PreflightError(f"cannot read Live bundle metadata: {error}") from error
    if not isinstance(value, dict):
        raise PreflightError("Live Info.plist root is not a dictionary")
    return value


def infer_live_edition(app: Path, override: str | None) -> str | None:
    if override:
        return override
    lowered = app.name.lower()
    for edition in ("suite", "standard", "intro", "lite"):
        if edition in lowered:
            return edition.title()
    return None


def infer_live_channel(
    app: Path, raw_version: str | None, raw_build: str | None, override: str | None
) -> str:
    if override:
        return override
    if BETA_PATTERN.search(f"{app.name} {raw_version or ''} {raw_build or ''}"):
        return "public_beta"
    return "stable_or_unknown"


def inspect_live(
    app: Path,
    *,
    version_override: str | None,
    build_override: str | None,
    edition_override: str | None,
    channel_override: str | None,
) -> dict[str, Any]:
    bounded_path(app, "Live application path")
    version_override = bounded_text(
        version_override, "Live version override", MAX_METADATA_BYTES
    )
    build_override = bounded_text(build_override, "Live build override", MAX_METADATA_BYTES)
    edition_override = bounded_text(
        edition_override, "Live edition override", MAX_METADATA_BYTES
    )
    is_directory, is_symlink, path_error = regular_directory(app)
    present = is_directory and not is_symlink
    raw_version = version_override
    raw_build = build_override
    build = build_override
    metadata_error = path_error
    metadata_source = "override" if version_override else None

    if present and raw_version is None:
        try:
            plist = read_live_plist(app)
            raw_value = plist.get("CFBundleShortVersionString")
            if isinstance(raw_value, str):
                raw_version = bounded_text(raw_value, "Live version metadata", MAX_METADATA_BYTES)
            if build is None:
                build_value = plist.get("CFBundleVersion")
                if isinstance(build_value, str):
                    raw_build = bounded_text(build_value, "Live build metadata", MAX_METADATA_BYTES)
                    assert raw_build is not None
                    match = BUILD_PATTERN.search(raw_build)
                    build = match.group(1) if match else raw_build
            metadata_source = "macos_info_plist"
        except PreflightError as error:
            metadata_error = str(error)

    parsed_version = parse_version(raw_version)
    edition = infer_live_edition(app, edition_override)
    channel = infer_live_channel(app, raw_version, raw_build, channel_override)
    return {
        "path": str(app),
        "present": present,
        "directory": is_directory,
        "symlink": is_symlink,
        "metadata_source": metadata_source,
        "raw_version": raw_version,
        "version": format_version(parsed_version),
        "build": build,
        "edition": edition,
        "channel": channel,
        "version_compatible": bool(
            parsed_version is not None and parsed_version >= MINIMUM_LIVE_VERSION
        ),
        "edition_compatible": edition == "Suite",
        "channel_compatible": channel == "public_beta",
        "error": metadata_error,
    }


def inspect_node(command: str, version_override: str | None) -> dict[str, Any]:
    command = bounded_text(command, "Node command", MAX_PATH_BYTES)
    assert command is not None
    raw_version = bounded_text(version_override, "Node version override", MAX_METADATA_BYTES)
    error = None
    source = "override" if version_override else "command"
    if raw_version is None:
        try:
            completed = subprocess.run(
                [command, "--version"],
                check=False,
                capture_output=True,
                text=True,
                timeout=5,
            )
            if completed.returncode == 0:
                raw_version = bounded_text(
                    completed.stdout.strip(), "Node version output", MAX_METADATA_BYTES
                )
            else:
                error = completed.stderr.strip() or f"exit status {completed.returncode}"
        except (OSError, subprocess.TimeoutExpired) as failure:
            error = str(failure)
    if error:
        error = error[:MAX_METADATA_BYTES]
    parsed_version = parse_version(raw_version)
    return {
        "command": command,
        "source": source,
        "present": raw_version is not None,
        "raw_version": raw_version,
        "version": format_version(parsed_version),
        "compatible": bool(
            parsed_version is not None and parsed_version >= MINIMUM_NODE_VERSION
        ),
        "error": error,
    }


def inspect_sdk(path: Path | None) -> dict[str, Any]:
    if path is None:
        return {
            "path": None,
            "supplied": False,
            "present": False,
            "directory": False,
            "symlink": False,
            "contents_inspected": False,
            "error": None,
        }
    bounded_path(path, "Extensions SDK path")
    is_directory, is_symlink, path_error = regular_directory(path)
    return {
        "path": str(path),
        "supplied": True,
        "present": is_directory and not is_symlink,
        "directory": is_directory,
        "symlink": is_symlink,
        "contents_inspected": False,
        "error": path_error,
    }


def blockers(live: dict[str, Any], node: dict[str, Any], sdk: dict[str, Any]) -> list[dict[str, str]]:
    result = []

    def add(code: str, detail: str) -> None:
        result.append({"code": code, "detail": detail})

    if not live["present"]:
        add("live_missing", "a regular non-symlink Live application was not found")
    else:
        if live["version"] is None:
            add("live_version_unknown", "Live version metadata could not be established")
        elif not live["version_compatible"]:
            add("live_version_too_old", "Live 12.4.5 or later is required")
        if not live["edition_compatible"]:
            add("live_suite_required", "the Extensions beta requires the Suite edition")
        if not live["channel_compatible"]:
            add(
                "live_public_beta_required",
                "the Extensions SDK requires the Live 12.4.5 public beta or a later beta",
            )
    if not node["present"]:
        add("node_missing", "Node could not be executed")
    elif node["version"] is None:
        add("node_version_unknown", "Node returned an unrecognized version")
    elif not node["compatible"]:
        add("node_version_too_old", "Node 24.16.0 or later is required")
    if not sdk["supplied"]:
        add("sdk_path_missing", "set --sdk-path or ABLETON_EXTENSIONS_SDK")
    elif sdk["symlink"]:
        add("sdk_symlink_rejected", "the restricted SDK path must be a direct directory")
    elif not sdk["present"]:
        add("sdk_missing", "the supplied restricted SDK path is not a directory")
    return result


def build_report(arguments: argparse.Namespace) -> dict[str, Any]:
    try:
        checked_at = dt.datetime.fromisoformat(arguments.checked_at.replace("Z", "+00:00"))
    except ValueError as error:
        raise PreflightError("--checked-at must be an RFC 3339 timestamp") from error
    if checked_at.tzinfo is None:
        raise PreflightError("--checked-at must include a UTC offset")
    bounded_text(arguments.checked_at, "checked timestamp", 64)
    live = inspect_live(
        arguments.live_app,
        version_override=arguments.live_version,
        build_override=arguments.live_build,
        edition_override=arguments.live_edition,
        channel_override=arguments.live_channel,
    )
    node = inspect_node(arguments.node_command, arguments.node_version)
    sdk = inspect_sdk(arguments.sdk_path)
    missing = blockers(live, node, sdk)
    status_value = "blocked" if missing else "ready_for_restricted_audit"
    return {
        "schema_version": SCHEMA_VERSION,
        "checked_at": arguments.checked_at,
        "status": status_value,
        "scope": "prerequisite_preflight_only",
        "abl_001_complete": False,
        "requirements": {
            "official_public_url": OFFICIAL_REQUIREMENTS_URL,
            "live_edition": "Suite",
            "live_minimum_version": format_version(MINIMUM_LIVE_VERSION),
            "live_channel": "public_beta",
            "node_minimum_version": format_version(MINIMUM_NODE_VERSION),
        },
        "environment": {
            "platform": sys.platform,
            "live": live,
            "node": node,
            "sdk": sdk,
        },
        "completion_gates": {
            "call_level_capability_matrix": "not_reviewed",
            "licensing_and_redistribution_review": "not_reviewed",
            "actual_live_round_trip_evidence": "not_run",
        },
        "blockers": missing,
    }


def utc_now() -> str:
    return dt.datetime.now(dt.UTC).isoformat(timespec="seconds").replace("+00:00", "Z")


def parse_arguments(argv: list[str] | None = None) -> argparse.Namespace:
    default_live = os.environ.get(
        "ABLETON_LIVE_APP", "/Applications/Ableton Live 12 Suite.app"
    )
    default_sdk = os.environ.get("ABLETON_EXTENSIONS_SDK")
    parser = argparse.ArgumentParser(
        description="Record Ableton Extensions prerequisites without inspecting SDK contents"
    )
    parser.add_argument("--live-app", type=Path, default=Path(default_live))
    parser.add_argument("--live-version")
    parser.add_argument("--live-build")
    parser.add_argument("--live-edition")
    parser.add_argument("--live-channel", choices=("public_beta", "stable_or_unknown"))
    parser.add_argument("--node-command", default=os.environ.get("NODE", "node"))
    parser.add_argument("--node-version")
    parser.add_argument("--sdk-path", type=Path, default=Path(default_sdk) if default_sdk else None)
    parser.add_argument("--checked-at", default=utc_now())
    parser.add_argument("--output", type=Path)
    parser.add_argument(
        "--require-ready",
        action="store_true",
        help="exit nonzero unless the restricted audit prerequisites are ready",
    )
    return parser.parse_args(argv)


def write_report(path: Path, payload: str) -> None:
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("x", encoding="utf-8") as destination:
            destination.write(payload)
    except FileExistsError as error:
        raise PreflightError(f"refusing to overwrite preflight evidence: {path}") from error
    except OSError as error:
        raise PreflightError(f"cannot write preflight evidence: {error}") from error


def main(argv: list[str] | None = None) -> int:
    try:
        arguments = parse_arguments(argv)
        report = build_report(arguments)
        payload = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if arguments.output is not None:
            write_report(arguments.output, payload)
        sys.stdout.write(payload)
        if arguments.require_ready and report["status"] != "ready_for_restricted_audit":
            return 1
        return 0
    except PreflightError as error:
        print(f"preflight error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
