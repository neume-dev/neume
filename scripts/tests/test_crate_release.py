from contextlib import redirect_stdout
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import runpy
import struct
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch
from urllib.error import URLError


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("crate_release", ROOT / "scripts/crate-release.py")
release = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = release
spec.loader.exec_module(release)

VERSION = "0.1.0"
COMMIT = "2" * 40


class CrateReleaseTests(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.checksums = self.directory / "SHA256SUMS"
        for name in release.PUBLIC_CRATES:
            self.archive(name)
        self.write_checksums()

    def archive(self, name, *, dirty=False, license_bytes=None, extra_manifest=""):
        dependencies = {
            "neume-cat": '[dependencies]\nneume-core = "0.1.0"',
            "neume-bus": '[build-dependencies]\nneume-cat = "0.1.0"',
            "neume-hierarchy": '[dev-dependencies]\nneume-cat = "0.1.0"',
            "neume-package": '[target."cfg(unix)".dependencies]\ncat = { package = "neume-cat", version = "0.1.0" }',
        }
        manifest = f'''[package]
name = "{name}"
version = "{VERSION}"
description = "Example crate"
license = "MIT"
readme = "README.md"

[lib]
path = "src/lib.rs"

{dependencies.get(name, "")}
{extra_manifest}
'''
        prefix = f"{name}-{VERSION}"
        files = {
            "Cargo.toml": manifest.encode(),
            "LICENSE": (ROOT / "LICENSE").read_bytes() if license_bytes is None else license_bytes,
            "README.md": b"A crate for tests.\n",
            "src/lib.rs": b"",
            ".cargo_vcs_info.json": json.dumps({
                "git": {"sha1": COMMIT, "dirty": dirty},
                "path_in_vcs": f"crates/{name}",
            }).encode(),
        }
        with tarfile.open(self.directory / f"{prefix}.crate", "w:gz") as archive:
            for filename, data in files.items():
                info = tarfile.TarInfo(f"{prefix}/{filename}")
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))

    def write_checksums(self):
        self.checksums.write_text(
            "".join(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n"
                    for path in sorted(self.directory.glob("*.crate"))),
            encoding="utf-8",
        )

    def candidate(self):
        return release.candidate(self.directory, VERSION, COMMIT, self.checksums)

    def test_rehearsal_inventory_matches_publisher(self):
        rehearsal = runpy.run_path(str(ROOT / "scripts/rehearse-release.py"))
        self.assertEqual(set(rehearsal["PUBLIC_CRATES"]), set(release.PUBLIC_CRATES))

    def test_order_includes_build_dev_and_target_dependencies(self):
        crates = self.candidate()
        self.assertEqual([crate.name for crate in crates], [
            "neume-core", "neume-cat", "neume-bus", "neume-hierarchy", "neume-package",
        ])
        self.assertEqual(crates[-1].metadata["deps"][0], {
            "name": "neume-cat",
            "version_req": "^0.1.0",
            "features": [],
            "optional": False,
            "default_features": True,
            "target": "cfg(unix)",
            "kind": "normal",
            "registry": None,
            "explicit_name_in_toml": "cat",
        })

    def test_upload_frame_preserves_exact_bytes(self):
        crate = self.candidate()[0]
        frame = release.publish_body(crate)
        (metadata_size,) = struct.unpack_from("<I", frame)
        metadata_end = 4 + metadata_size
        self.assertEqual(json.loads(frame[4:metadata_end]), crate.metadata)
        (archive_size,) = struct.unpack_from("<I", frame, metadata_end)
        self.assertEqual(archive_size, len(crate.data))
        self.assertEqual(frame[metadata_end + 4:], crate.data)

    def test_candidate_rejects_differing_checksum(self):
        name = "neume-core"
        path = self.directory / f"{name}-{VERSION}.crate"
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        self.checksums.write_text(self.checksums.read_text().replace(digest, "0" * 64))
        with self.assertRaisesRegex(release.ReleaseError, "SHA256SUMS disagrees"):
            self.candidate()

    def test_exact_digest_cannot_authorize_a_dirty_archive(self):
        self.archive("neume-core", dirty=True)
        self.write_checksums()
        with self.assertRaisesRegex(release.ReleaseError, "not packaged from clean commit"):
            self.candidate()

    def test_archive_requires_the_mit_notice(self):
        self.archive("neume-core", license_bytes=b"modified notice")
        self.write_checksums()
        with self.assertRaisesRegex(release.ReleaseError, "repository's MIT notice"):
            self.candidate()

    def test_dependency_cycle_fails_before_upload(self):
        self.archive("neume-core", extra_manifest='[dev-dependencies]\nneume-bus = "0.1.0"')
        self.write_checksums()
        with self.assertRaisesRegex(release.ReleaseError, "cyclic public crate dependencies"):
            self.candidate()

    def test_every_registry_version_is_checked_before_any_upload(self):
        crates = self.candidate()
        registry = Mock()
        registry.visible.side_effect = [False, False, release.ReleaseError("different bytes")]
        with self.assertRaisesRegex(release.ReleaseError, "different bytes"):
            release.publish(crates, registry)
        registry.upload.assert_not_called()

    def test_lost_response_reconciles_index_before_advancing(self):
        crates = self.candidate()[:2]
        registry = Mock()
        registry.visible.side_effect = [False, False, True, True]
        registry.upload.side_effect = [URLError("reply lost"), None]
        with redirect_stdout(io.StringIO()):
            release.publish(crates, registry)
        self.assertEqual([call.args[0].name for call in registry.method_calls], [
            "neume-core", "neume-cat", "neume-core", "neume-core", "neume-cat", "neume-cat",
        ])
        self.assertEqual(registry.upload.call_count, 2)

    def test_archives_already_at_the_index_are_resumable(self):
        crates = self.candidate()
        registry = Mock(visible=Mock(return_value=True))
        with redirect_stdout(io.StringIO()):
            release.publish(crates, registry)
        registry.upload.assert_not_called()

    def test_index_rejects_differing_or_yanked_versions(self):
        crate = self.candidate()[0]
        registry = release.Registry("unused-test-token")
        for row in (
            {"vers": crate.version, "cksum": "0" * 64, "yanked": False},
            {"vers": crate.version, "cksum": crate.checksum, "yanked": True},
        ):
            with patch.object(registry, "request", return_value=json.dumps(row).encode()):
                with self.assertRaisesRegex(release.ReleaseError, "differing or yanked"):
                    registry.visible(crate)


if __name__ == "__main__":
    unittest.main()
