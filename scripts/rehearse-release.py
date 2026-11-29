#!/usr/bin/env python3
"""Exercise downloaded Neume release artifacts through installed paths only."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import venv
import wave
import zipfile


PUBLIC_CRATES = ("neume-core", "neume-cat", "neume-hierarchy", "neume-bus", "neume-package")


def digest(path: Path) -> str:
    result = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def run(command: list[str], *, cwd: Path | None = None) -> str:
    completed = subprocess.run(
        command,
        cwd=cwd,
        check=False,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    if completed.returncode != 0:
        rendered = " ".join(command)
        raise RuntimeError(f"command failed ({completed.returncode}): {rendered}\n{completed.stdout}")
    return completed.stdout


def one(directory: Path, pattern: str) -> Path:
    matches = sorted(directory.glob(pattern))
    if len(matches) != 1:
        raise RuntimeError(f"expected one {pattern!r} in {directory}, found {len(matches)}")
    return matches[0]


def verify_checksums(assets: Path, required: list[Path]) -> list[dict[str, str]]:
    manifest = assets / "SHA256SUMS"
    entries: dict[str, str] = {}
    for line in manifest.read_text(encoding="utf-8").splitlines():
        expected, filename = line.split(maxsplit=1)
        entries[filename.removeprefix("*")] = expected.lower()
    records = []
    for path in required:
        expected = entries.get(path.name)
        if expected is None:
            raise RuntimeError(f"SHA256SUMS has no entry for {path.name}")
        actual = digest(path)
        if actual != expected:
            raise RuntimeError(f"checksum mismatch for {path.name}: {actual} != {expected}")
        records.append({"name": path.name, "sha256": actual})
    return records


def verify_provenance(rehearsal: Path) -> None:
    document = json.loads((rehearsal / "provenance.json").read_text(encoding="utf-8"))
    if document.get("schema_version") != 1 or not document.get("assets"):
        raise RuntimeError("invalid installed rehearsal provenance")
    for record in document["assets"]:
        path = rehearsal / record["installed_path"]
        if record.get("license") != "MIT" or digest(path) != record.get("sha256"):
            raise RuntimeError(f"invalid provenance record for {path}")


def verify_native(
    installation: Path, rehearsal: Path, version: str, results: Path
) -> tuple[Path, Path]:
    suffix = ".exe" if os.name == "nt" else ""
    cli = installation / "bin" / f"neume{suffix}"
    tui = installation / "bin" / f"neume-tui{suffix}"
    expected_cli = f"neume {version}"
    expected_tui = f"neume-tui {version}"
    if run([str(cli), "--version"]).strip() != expected_cli:
        raise RuntimeError("installed CLI version does not match the release")
    if run([str(tui), "--version"]).strip() != expected_tui:
        raise RuntimeError("installed TUI version does not match the release")
    source = rehearsal / "first-sound.neu"
    run([str(cli), "parse", str(source)])
    rendered = results / "first-sound.wav"
    run(
        [
            str(cli),
            "--quiet",
            "play",
            str(source),
            "--output",
            str(rendered),
            "--seconds",
            "1",
        ]
    )
    verify_wav(rendered, channels=2, sample_rate=48_000)
    lock = results / "rehearsal.neume-lock.json"
    specification = rehearsal / "project.neume-spec.toml"
    run([str(cli), "project", "lock", str(specification), "--output", str(lock)])
    profile = json.loads(
        run([str(cli), "project", "audio-profile", str(specification), "--lock", str(lock)])
    )
    if profile.get("profile_id") != "studio" or profile.get("schema_version") != 3:
        raise RuntimeError("installed audio profile did not retain its owner identity")
    extensions = json.loads(
        run([str(cli), "project", "extensions", str(specification), "--lock", str(lock)])
    )
    components = extensions.get("components", [])
    if len(components) != 1 or components[0].get("identity") != "rehearsal-generator":
        raise RuntimeError("installed Wasm component did not activate")
    if components[0].get("trust") != "sandboxed_portable":
        raise RuntimeError("installed Wasm component lost its trust classification")
    return cli, tui


def verify_wav(
    path: Path, *, channels: int | None = None, sample_rate: int | None = None
) -> None:
    with wave.open(str(path), "rb") as source:
        if channels is not None and source.getnchannels() != channels:
            raise RuntimeError(f"unexpected rendered WAV channel count: {path}")
        if sample_rate is not None and source.getframerate() != sample_rate:
            raise RuntimeError(f"unexpected rendered WAV format: {path}")
        payload = source.readframes(source.getnframes())
    if not payload or not any(payload):
        raise RuntimeError(f"rendered WAV is empty or silent: {path}")


def verify_wheel(
    wheel: Path, source: Path, version: str, results: Path, license_text: bytes
) -> None:
    with zipfile.ZipFile(wheel) as archive:
        packaged_license = f"neume-{version}.dist-info/licenses/LICENSE"
        if archive.read(packaged_license) != license_text:
            raise RuntimeError("packaged wheel license mismatch")
    environment = results / "python-environment"
    venv.EnvBuilder(with_pip=True, system_site_packages=True).create(environment)
    python = environment / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    run([str(python), "-m", "pip", "install", "--no-index", "--no-deps", str(wheel)])
    program = (
        "import importlib.metadata,json,neume,pathlib;"
        f"s=neume.schedule(neume.parse(pathlib.Path({str(source)!r}).read_text()));"
        "print(json.dumps({'version':importlib.metadata.version('neume'),'voices':sorted(s.voices)}))"
    )
    evidence = json.loads(run([str(python), "-c", program]))
    if evidence != {"version": version, "voices": ["lead"]}:
        raise RuntimeError(f"installed wheel smoke mismatch: {evidence}")


def verify_vsix(vsix: Path, version: str, results: Path, license_text: bytes) -> None:
    destination = results / "vsix"
    with zipfile.ZipFile(vsix) as archive:
        archive.extractall(destination)
    extension = destination / "extension"
    if (extension / "LICENSE.txt").read_bytes() != license_text:
        raise RuntimeError("packaged VSIX license mismatch")
    manifest = json.loads((extension / "package.json").read_text(encoding="utf-8"))
    if manifest.get("version") != version or manifest.get("main") != "./dist/extension.js":
        raise RuntimeError("packaged VSIX manifest mismatch")
    suffix = ".exe" if os.name == "nt" else ""
    server = extension / "server" / f"neume-lsp{suffix}"
    if os.name != "nt":
        server.chmod(server.stat().st_mode | 0o111)
    if run([str(server), "--version"]).strip() != f"neume-lsp {version}":
        raise RuntimeError("packaged VSIX language server mismatch")


def verify_documentation(archive: Path, results: Path, license_text: bytes) -> None:
    destination = results / "documentation"
    with tarfile.open(archive, "r:gz") as package:
        package.extractall(destination, filter="data")
    book = destination / "book"
    if not (book / "index.html").is_file():
        raise RuntimeError("documentation archive has no book entry point")
    if (book / "LICENSE").read_bytes() != license_text:
        raise RuntimeError("documentation archive license mismatch")
    python_docs = book / "python-api"
    if not (python_docs / "index.html").is_file() or not (python_docs / "neume.html").is_file():
        raise RuntimeError("documentation archive has no installed Python API")


def verify_crates(assets: Path, version: str, results: Path) -> None:
    root = results / "rust-packages"
    root.mkdir(parents=True, exist_ok=True)
    unpacked: dict[str, Path] = {}
    for name in PUBLIC_CRATES:
        archive = one(assets, f"{name}-{version}.crate")
        with tarfile.open(archive, "r:gz") as package:
            package.extractall(root, filter="data")
        unpacked[name] = root / f"{name}-{version}"
    consumer = results / "crate-consumer"
    (consumer / "src").mkdir(parents=True)
    dependencies = "\n".join(
        f'{name} = {{ path = {json.dumps(path.as_posix())} }}'
        for name, path in unpacked.items()
    )
    patches = "\n".join(
        f'{name} = {{ path = {json.dumps(path.as_posix())} }}'
        for name, path in unpacked.items()
    )
    (consumer / "Cargo.toml").write_text(
        "[package]\nname = \"neume-release-consumer\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"
        f"\n[dependencies]\n{dependencies}\n\n[patch.crates-io]\n{patches}\n",
        encoding="utf-8",
    )
    (consumer / "src/lib.rs").write_text(
        "use neume_bus as _;\nuse neume_cat as _;\nuse neume_core as _;\n"
        "use neume_hierarchy as _;\nuse neume_package as _;\n",
        encoding="utf-8",
    )
    run(["cargo", "check", "--manifest-path", str(consumer / "Cargo.toml")])


def verify_csound(cli: Path, rehearsal: Path, results: Path, executable: str) -> None:
    target = results / "open-engine.csd"
    run(
        [
            str(cli),
            "convert",
            "--from",
            "neume",
            "--to",
            "csound",
            "--capability",
            "score",
            str(rehearsal / "open-engine.neu"),
            "--output",
            str(target),
        ]
    )
    version = run([executable, "--version"])
    if "Csound version 6.18" not in version:
        raise RuntimeError(f"unexpected Csound version: {version}")
    run([executable, "--syntax-check-only", str(target)])
    rendered = results / "open-engine.wav"
    run([executable, "-d", "-m0", "-W", "-o", str(rendered), str(target)])
    verify_wav(rendered)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--installation-root", type=Path, required=True)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--results", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--vsix-target", required=True)
    parser.add_argument("--extended", action="store_true")
    parser.add_argument("--csound")
    arguments = parser.parse_args()

    installation = arguments.installation_root.resolve()
    assets = arguments.assets.resolve()
    results = arguments.results.resolve()
    results.mkdir(parents=True, exist_ok=True)
    rehearsal = installation / "share/neume/rehearsal"
    verify_provenance(rehearsal)
    acceptance = json.loads((rehearsal / "acceptance.json").read_text(encoding="utf-8"))
    if (
        acceptance != {"schema_version": 1, "release_signoff": False, "blocked": []}
        or acceptance["release_signoff"] is not False
    ):
        raise RuntimeError("native rehearsal fixture must be unsigned and free of blockers")

    archive_suffix = "zip" if os.name == "nt" else "tar.gz"
    native = one(assets, f"neume-{arguments.version}-{arguments.target}.{archive_suffix}")
    wheel_file = one(assets, "*.whl")
    vsix = one(assets, f"neume-{arguments.version}-{arguments.vsix_target}.vsix")
    required = [native, wheel_file, vsix]
    documentation = None
    if arguments.extended:
        documentation = one(assets, f"neume-{arguments.version}-documentation.tar.gz")
        required.append(documentation)
        required.extend(one(assets, f"{name}-{arguments.version}.crate") for name in PUBLIC_CRATES)
    artifacts = verify_checksums(assets, required)
    license_text = (installation / "LICENSE").read_bytes()
    cli, _ = verify_native(installation, rehearsal, arguments.version, results)
    verify_wheel(wheel_file, rehearsal / "first-sound.neu", arguments.version, results, license_text)
    verify_vsix(vsix, arguments.version, results, license_text)
    if arguments.extended:
        assert documentation is not None
        verify_documentation(documentation, results, license_text)
        verify_crates(assets, arguments.version, results)
        if not arguments.csound:
            raise RuntimeError("extended rehearsal requires --csound")
        verify_csound(cli, rehearsal, results, arguments.csound)

    report = {
        "schema_version": 1,
        "version": arguments.version,
        "target": arguments.target,
        "status": "repository_ready_checks_passed",
        "release_signoff": False,
        "artifacts": artifacts,
        "checks": [
            "native_archive",
            "wheel",
            "vsix",
            "first_sound",
            "tui",
            "offline_render",
            "wasm_extension_activation",
            "audio_profile",
        ]
        + (["rust_crates", "documentation", "checksums", "csound_open_engine"] if arguments.extended else []),
        "blocked": [],
    }
    (results / "rehearsal-report.json").write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"release rehearsal failed: {error}", file=sys.stderr)
        raise
