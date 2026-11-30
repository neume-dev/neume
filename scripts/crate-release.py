#!/usr/bin/env python3
"""Verify public crate archives and publish the exact rehearsed bytes."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from graphlib import CycleError, TopologicalSorter
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import runpy
import struct
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import time
import tomllib
from urllib.error import HTTPError, URLError
from urllib.request import HTTPRedirectHandler, Request, build_opener


ROOT = Path(__file__).resolve().parent.parent
PUBLIC_CRATES = (
    "neume-bus",
    "neume-cat",
    "neume-core",
    "neume-hierarchy",
    "neume-package",
)
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?")
CHECKSUM = re.compile(r"([0-9a-f]{64}) [ *]([^/\\\x00]+)")
MAX_CRATE_BYTES = 10 * 1024**2
MAX_METADATA_BYTES = 512 * 1024
INDEX_URL = "https://index.crates.io"
PUBLISH_URL = "https://crates.io/api/v1/crates/new"
CRATES_IO_SOURCE = "registry+https://github.com/rust-lang/crates.io-index"
TOKEN_ENV = "CARGO_REGISTRY_TOKEN"


class ReleaseError(Exception):
    """A release contract failed."""


@dataclass(frozen=True)
class Crate:
    name: str
    version: str
    data: bytes
    checksum: str
    metadata: dict


def regular_bytes(path: Path, limit: int) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise ReleaseError(f"expected a regular file at {path}")
    with path.open("rb") as source:
        content = source.read(limit + 1)
    if len(content) > limit:
        raise ReleaseError(f"{path.name} exceeds its size limit")
    return content


def archive_bytes(archive: tarfile.TarFile, path: str) -> bytes:
    matches = [member for member in archive.getmembers() if member.name == path]
    if len(matches) != 1:
        raise ReleaseError(f"expected one {path} in archive")
    member = matches[0]
    if not member.isfile() or member.size > MAX_METADATA_BYTES:
        raise ReleaseError(f"{path} must be a bounded regular file")
    with archive.extractfile(member) as source:
        return source.read()


def cargo_metadata(manifest: Path) -> dict:
    # Cargo interprets dependency requirements, aliases, and implicit features.
    # Metadata-only resolution neither loads dependencies nor runs build scripts.
    env = os.environ.copy()
    env.pop(TOKEN_ENV, None)
    env["CARGO_NET_OFFLINE"] = "true"
    command = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    data = subprocess.check_output(
        [*command, "--manifest-path", str(manifest)], cwd=manifest.parent, env=env
    )
    return json.loads(data)


def upload_metadata(manifest: bytes, readme: str, readme_path: str) -> dict:
    with TemporaryDirectory(prefix="neume-crate-manifest-") as temporary:
        path = Path(temporary) / "Cargo.toml"
        path.write_bytes(manifest)
        (package,) = cargo_metadata(path)["packages"]

    deps = []
    for dependency in package["dependencies"]:
        if dependency["source"] != CRATES_IO_SOURCE or dependency["registry"] is not None:
            raise ReleaseError(f"{package['name']} depends on a source outside crates.io")
        name = dependency["name"]
        if name.startswith("neume-") and name not in PUBLIC_CRATES:
            raise ReleaseError(f"{package['name']} depends on unpublished workspace crate {name}")
        deps.append({
            "name": name,
            "version_req": dependency["req"],
            "features": dependency["features"],
            "optional": dependency["optional"],
            "default_features": dependency["uses_default_features"],
            "target": dependency["target"],
            "kind": dependency["kind"] or "normal",
            "registry": None,
            "explicit_name_in_toml": dependency["rename"],
        })
    fields = (
        "name", "features", "authors", "description", "documentation", "homepage",
        "keywords", "categories", "license", "license_file", "repository", "links",
        "rust_version",
    )
    return {
        **{key: package[key] for key in fields},
        "vers": package["version"],
        "deps": deps,
        "readme": readme,
        "readme_file": readme_path,
        "badges": {},
    }


def checked_crate(path: Path, name: str, version: str, commit: str | None,
                  expected_digest: str | None) -> Crate:
    data = regular_bytes(path, MAX_CRATE_BYTES)
    digest = hashlib.sha256(data).hexdigest()
    if expected_digest is not None and digest != expected_digest:
        raise ReleaseError(f"SHA256SUMS disagrees with {path.name}")
    prefix = f"{name}-{version}/"
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        manifest = archive_bytes(archive, prefix + "Cargo.toml")
        package = tomllib.loads(manifest.decode())["package"]
        if (package["name"], package["version"]) != (name, version):
            raise ReleaseError(f"{path.name} and its manifest disagree on package identity")
        if package.get("license") != "MIT":
            raise ReleaseError(f"{path.name} must declare the MIT license")
        if archive_bytes(archive, prefix + "LICENSE") != (ROOT / "LICENSE").read_bytes():
            raise ReleaseError(f"{path.name} must carry the repository's MIT notice")

        readme = package.get("readme")
        if not isinstance(readme, str) or not readme:
            raise ReleaseError(f"{path.name} must name its packaged README")
        readme_path = PurePosixPath(readme)
        if readme_path.is_absolute() or ".." in readme_path.parts or "\\" in readme:
            raise ReleaseError(f"{path.name} has an invalid README path")
        readme_text = archive_bytes(archive, prefix + readme_path.as_posix()).decode()
        if commit is not None:
            vcs = json.loads(archive_bytes(archive, prefix + ".cargo_vcs_info.json"))
            if (vcs["git"]["sha1"] != commit or vcs["git"].get("dirty", False) is not False
                    or vcs["path_in_vcs"] != f"crates/{name}"):
                raise ReleaseError(f"{path.name} was not packaged from clean commit {commit}")

    return Crate(name, version, data, digest, upload_metadata(manifest, readme_text, readme))


def crate_checksums(path: Path) -> dict[str, str]:
    entries = {}
    for line in regular_bytes(path, MAX_METADATA_BYTES).decode().splitlines():
        match = CHECKSUM.fullmatch(line)
        if match is None:
            raise ReleaseError("invalid line in SHA256SUMS")
        digest, name = match.groups()
        if name in entries:
            raise ReleaseError(f"SHA256SUMS repeats {name}")
        entries[name] = digest
    return {name: digest for name, digest in entries.items() if name.endswith(".crate")}


def candidate(directory: Path, version: str, commit: str | None,
              checksums: Path | None = None) -> list[Crate]:
    if VERSION.fullmatch(version) is None:
        raise ReleaseError("invalid release version")
    if commit is not None and re.fullmatch(r"[0-9a-f]{40}", commit) is None:
        raise ReleaseError("expected a full Git commit SHA")
    expected = {f"{name}-{version}.crate" for name in PUBLIC_CRATES}
    if {path.name for path in directory.glob("*.crate")} != expected:
        raise ReleaseError(f"{directory} does not contain exactly the public crate archives for {version}")
    digests = crate_checksums(checksums) if checksums is not None else None
    if digests is not None and set(digests) != expected:
        raise ReleaseError("SHA256SUMS does not cover exactly the public crate archives")

    crates = {}
    for name in PUBLIC_CRATES:
        filename = f"{name}-{version}.crate"
        expected_digest = digests[filename] if digests is not None else None
        crates[name] = checked_crate(directory / filename, name, version, commit, expected_digest)
    graph = {
        name: sorted({dep["name"] for dep in crate.metadata["deps"] if dep["name"] in crates})
        for name, crate in crates.items()
    }
    try:
        return [crates[name] for name in TopologicalSorter(graph).static_order()]
    except CycleError as error:
        raise ReleaseError(f"cyclic public crate dependencies: {error.args[1]}") from error


def build() -> None:
    metadata = cargo_metadata(ROOT / "Cargo.toml")
    publishable = {
        package["name"] for package in metadata["packages"]
        if package["publish"] is None or "crates-io" in package["publish"]
    }
    if publishable != set(PUBLIC_CRATES):
        raise ReleaseError(f"public crates differ from the release inventory: {sorted(publishable)}")
    versions = {package["version"] for package in metadata["packages"]}
    if len(versions) != 1:
        raise ReleaseError("workspace packages have mixed versions")
    (version,) = versions
    args = ["cargo", "package", "--locked", "--no-verify"]
    for name in PUBLIC_CRATES:
        args += ["-p", name]
    allow_dirty = os.environ.get("NEUME_PACKAGE_ALLOW_DIRTY") == "1"
    commit = None
    if allow_dirty:
        args.append("--allow-dirty")
    else:
        commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    subprocess.run(args, cwd=ROOT, check=True)
    directory = Path(metadata["target_directory"]) / "package"
    candidate(directory, version, commit)

    # Cargo 1.97's multi-package verifier cannot unpack a dependency from
    # its temporary registry in some graphs. Verify the packaged sources by
    # compiling a standalone consumer of the exact tarballs instead.
    with TemporaryDirectory(prefix="neume-crate-consumer-") as temporary:
        verify = runpy.run_path(str(ROOT / "scripts/rehearse-release.py"))["verify_crates"]
        verify(directory, version, Path(temporary))
    print(f"Verified {len(PUBLIC_CRATES)} public crate archives in {directory}")


def publish_body(crate: Crate) -> bytes:
    metadata = json.dumps(crate.metadata, separators=(",", ":")).encode()
    return struct.pack("<I", len(metadata)) + metadata + struct.pack("<I", len(crate.data)) + crate.data


class NoRedirect(HTTPRedirectHandler):
    """Keep registry credentials on the configured upload origin."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Registry:
    def __init__(self, token: str):
        self.token = token
        self.opener = build_opener(NoRedirect())

    def request(self, url: str, *, upload: bytes | None = None) -> bytes:
        headers = {"User-Agent": "Neume hosted release (https://github.com/neume-lang/neume)"}
        if upload is not None:
            headers.update({
                "Authorization": self.token,
                "Content-Type": "application/octet-stream",
                "Accept": "application/json",
            })
        method = "PUT" if upload is not None else "GET"
        request = Request(url, data=upload, headers=headers, method=method)
        with self.opener.open(request, timeout=15) as response:
            data = response.read(MAX_CRATE_BYTES + 1)
        if len(data) > MAX_CRATE_BYTES:
            raise ReleaseError("registry response exceeds its size limit")
        return data

    def visible(self, crate: Crate) -> bool:
        name = crate.name
        try:
            data = self.request(f"{INDEX_URL}/{name[:2]}/{name[2:4]}/{name}")
        except HTTPError as error:
            if error.code == 404:
                return False
            raise
        matches = [entry for line in data.splitlines() if (entry := json.loads(line))["vers"] == crate.version]
        if not matches:
            return False
        if len(matches) != 1 or matches[0]["cksum"] != crate.checksum or matches[0]["yanked"]:
            raise ReleaseError(f"crates.io already has a differing or yanked {name} {crate.version}")
        return True

    def upload(self, crate: Crate) -> None:
        result = json.loads(self.request(PUBLISH_URL, upload=publish_body(crate)))
        if result.get("errors"):
            raise ReleaseError(f"crates.io refused {crate.name} {crate.version}")


def wait_for_index(registry: Registry, crate: Crate, *, timeout: float = 120) -> None:
    deadline = time.monotonic() + timeout
    while True:
        try:
            if registry.visible(crate):
                return
        except HTTPError as error:
            if error.code != 429 and error.code < 500:
                raise
        except (URLError, TimeoutError):
            pass
        if time.monotonic() >= deadline:
            raise ReleaseError(f"index did not confirm {crate.name} {crate.version}; rerun this candidate")
        time.sleep(3)


def publish(crates: list[Crate], registry: Registry) -> None:
    # Check every crate before the first mutation, including independent leaves.
    pending = [crate for crate in crates if not registry.visible(crate)]
    for crate in pending:
        print(f"Publishing {crate.name} {crate.version} ({crate.checksum})", flush=True)
        try:
            registry.upload(crate)
        except HTTPError as error:
            if error.code not in (408, 409) and error.code < 500:
                raise ReleaseError(f"crates.io refused {crate.name} with HTTP {error.code}") from error
        except (URLError, TimeoutError):
            # The registry may have accepted the bytes before the response was lost.
            # Reconcile against the sparse index before advancing the dependency order.
            pass
        wait_for_index(registry, crate)
    print(f"crates.io confirmed {len(crates)} archives for version {crates[0].version}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("build")
    upload = commands.add_parser("upload")
    upload.add_argument("--artifacts", type=Path, required=True)
    upload.add_argument("--checksums", type=Path, required=True)
    upload.add_argument("--version", required=True)
    upload.add_argument("--commit", required=True)
    upload.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    try:
        if args.command == "build":
            build()
        else:
            crates = candidate(args.artifacts, args.version, args.commit, args.checksums)
            if args.dry_run:
                print("Verified crates in publication order: " + ", ".join(crate.name for crate in crates))
            else:
                token = os.environ.get(TOKEN_ENV)
                if not token:
                    raise ReleaseError(f"{TOKEN_ENV} is required to publish")
                publish(crates, Registry(token))
    except (ReleaseError, OSError, ValueError, KeyError, tarfile.TarError,
            subprocess.CalledProcessError) as error:
        parser.exit(1, f"Rust release failed: {error}\n")


if __name__ == "__main__":
    main()
