#!/usr/bin/env python3
"""Packaging contract tests; release CI separately builds and runs the real ELF."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest

sys.dont_write_bytecode = True
import package_release as release
import verify_release_install as install


class ReleasePackagingTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="bvr-packaging-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.source = self.root / "source"
        self.source.mkdir()
        self.output = self.root / "dist"
        self.epoch = "1700000000"
        self.git_env = {
            **os.environ,
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Packaging Test",
            "GIT_AUTHOR_EMAIL": "packaging@example.invalid",
            "GIT_COMMITTER_NAME": "Packaging Test",
            "GIT_COMMITTER_EMAIL": "packaging@example.invalid",
            "GIT_AUTHOR_DATE": f"@{self.epoch} +0000",
            "GIT_COMMITTER_DATE": f"@{self.epoch} +0000",
        }
        (self.source / "Cargo.toml").write_text(
            '[package]\nname = "beads_viewer_rust"\nversion = "0.5.0"\n', encoding="utf-8"
        )
        (self.source / "rust-toolchain.toml").write_text(
            '[toolchain]\nchannel = "nightly-2026-08-31"\n', encoding="utf-8"
        )
        (self.source / "README.md").write_text("Release instructions\n", encoding="utf-8")
        (self.source / "LICENSE").write_text("License fixture\n", encoding="utf-8")
        (self.source / ".gitignore").write_text("target/\n", encoding="utf-8")
        self.git("init", "--quiet", "--initial-branch=main")
        self.git("add", ".")
        self.git("commit", "--quiet", "-m", "Release fixture")
        self.git("tag", "v0.5.0")
        self.binary = self.source / "target" / release.TARGET / "release" / "bvr"

    def git(self, *args):
        return subprocess.run(
            ["git", "-C", str(self.source), "-c", "core.hooksPath=/dev/null", *args],
            env=self.git_env, check=True, capture_output=True, text=True,
        ).stdout.strip()

    def write_binary(self, version="0.5.0", target=release.TARGET):
        # An actual executable protocol fixture, not evidence of a Rust build.
        # The workflow smoke test verifies the compiled, extracted Linux ELF.
        self.binary.parent.mkdir(parents=True, exist_ok=True)
        self.binary.write_text(
            '#!/bin/sh\n[ "$1" = "--version" ] || exit 2\n'
            f"printf '%s\\n' 'bvr {version} (1.100.0-nightly, {target}, "
            "2023-11-14T22:13:20Z)' >&2\n",
            encoding="utf-8",
        )
        self.binary.chmod(0o755)

    def metadata(self, tag="v0.5.0", target=release.TARGET):
        return release.metadata(self.source, tag, target)

    def package(self, output=None):
        return release.package_release(self.source, "v0.5.0", release.TARGET, output or self.output)

    def test_metadata_uses_tag_commit_and_pinned_toolchain(self):
        info = self.metadata()
        self.assertEqual(info["version"], "0.5.0")
        self.assertEqual(info["tag"], "v0.5.0")
        self.assertEqual(info["toolchain"], "nightly-2026-08-31")
        self.assertEqual(info["source_date_epoch"], self.epoch)
        self.assertEqual(info["commit"], self.git("rev-parse", "HEAD"))
        self.assertEqual(
            info["archive"], "beads_viewer_rust-0.5.0-x86_64-unknown-linux-musl.tar.gz"
        )

    def test_rejects_wrong_tag_and_unsupported_target(self):
        for tag in ("0.5.0", "v0.4.1", "v0.5.0\ninjected=value"):
            with self.subTest(tag=tag), self.assertRaisesRegex(release.ReleaseError, "must equal"):
                self.metadata(tag=tag)
        with self.assertRaisesRegex(release.ReleaseError, "unsupported target"):
            self.metadata(target="x86_64-unknown-linux-gnu")

    def test_rejects_head_that_differs_from_tag(self):
        (self.source / "README.md").write_text("Newer source\n", encoding="utf-8")
        self.git("add", "README.md")
        self.git("commit", "--quiet", "-m", "After the release")
        with self.assertRaisesRegex(release.ReleaseError, "does not match tag"):
            self.metadata()

    def test_rejects_missing_tag(self):
        (self.source / "Cargo.toml").write_text(
            '[package]\nname = "beads_viewer_rust"\nversion = "0.6.0"\n', encoding="utf-8"
        )
        self.git("add", "Cargo.toml")
        self.git("commit", "--quiet", "-m", "Untagged version")
        with self.assertRaisesRegex(release.ReleaseError, "refs/tags/v0.6.0"):
            self.metadata(tag="v0.6.0")

    def test_rejects_dirty_sources(self):
        (self.source / "README.md").write_text("Uncommitted source\n", encoding="utf-8")
        with self.assertRaisesRegex(release.ReleaseError, "tracked changes"):
            self.metadata()

    def test_rejects_unpinned_toolchain_and_wrong_package(self):
        (self.source / "rust-toolchain.toml").write_text(
            '[toolchain]\nchannel = "nightly"\n', encoding="utf-8"
        )
        with self.assertRaisesRegex(release.ReleaseError, "must pin"):
            self.metadata()
        (self.source / "Cargo.toml").write_text(
            '[package]\nname = "bvr"\nversion = "0.5.0"\n', encoding="utf-8"
        )
        with self.assertRaisesRegex(release.ReleaseError, "package.name"):
            self.metadata()

    def test_rejects_missing_or_nonexecutable_binary_before_creating_output(self):
        with self.assertRaisesRegex(release.ReleaseError, "required release file"):
            self.package()
        self.assertFalse(self.output.exists())
        self.write_binary()
        self.binary.chmod(0o644)
        with self.assertRaisesRegex(release.ReleaseError, "not executable"):
            self.package()
        self.assertFalse(self.output.exists())

    def test_rejects_stale_version_or_wrong_target(self):
        for version, target in (("0.4.1", release.TARGET), ("0.5.0", "x86_64-unknown-linux-gnu")):
            with self.subTest(version=version, target=target):
                self.write_binary(version=version, target=target)
                with self.assertRaisesRegex(release.ReleaseError, "must report bvr 0.5.0"):
                    self.package()
                self.assertFalse(self.output.exists())

    def test_archive_contents_modes_ownership_and_checksum(self):
        self.write_binary()
        archive = self.package()
        stem = archive.name.removesuffix(".tar.gz")
        with tarfile.open(archive, "r:gz") as tar:
            entries = tar.getmembers()
            self.assertEqual([item.name for item in entries], [
                stem, f"{stem}/bvr", f"{stem}/README.md", f"{stem}/LICENSE",
            ])
            self.assertEqual([item.mode for item in entries], [0o755, 0o755, 0o644, 0o644])
            for item in entries:
                self.assertEqual((item.uid, item.gid, item.uname, item.gname), (0, 0, "", ""))
                self.assertEqual(item.mtime, int(self.epoch))
            self.assertEqual(tar.extractfile(f"{stem}/bvr").read(), self.binary.read_bytes())
            self.assertEqual(tar.extractfile(f"{stem}/README.md").read(), b"Release instructions\n")
            self.assertEqual(tar.extractfile(f"{stem}/LICENSE").read(), b"License fixture\n")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        self.assertEqual(
            Path(f"{archive}.sha256").read_text(), f"{digest}  {archive.name}\n"
        )
        subprocess.run(
            ["sha256sum", "--check", f"{archive.name}.sha256"],
            cwd=self.output, check=True, capture_output=True,
        )

    def test_archive_is_reproducible_despite_source_metadata_changes(self):
        self.write_binary()
        first = self.package()
        for name in ("README.md", "LICENSE"):
            path = self.source / name
            os.utime(path, (1_800_000_000, 1_800_000_000))
            path.chmod(0o600)
        os.utime(self.binary, (1_800_000_000, 1_800_000_000))
        self.binary.chmod(0o711)
        second = self.package(self.root / "second-dist")
        self.assertEqual(first.read_bytes(), second.read_bytes())
        self.assertEqual(first.read_bytes()[4:8], b"\0\0\0\0", "gzip timestamp must be zero")

    def test_existing_artifacts_are_never_replaced(self):
        self.write_binary()
        archive = self.package()
        before = archive.read_bytes()
        with self.assertRaisesRegex(release.ReleaseError, "refusing to replace"):
            self.package()
        self.assertEqual(archive.read_bytes(), before)

    def test_existing_checksum_prevents_archive_creation(self):
        self.write_binary()
        self.output.mkdir()
        archive_name = self.metadata()["archive"]
        checksum = self.output / f"{archive_name}.sha256"
        checksum.write_text("existing pin\n", encoding="ascii")
        with self.assertRaisesRegex(release.ReleaseError, "refusing to replace"):
            self.package()
        self.assertFalse((self.output / archive_name).exists())
        self.assertEqual(checksum.read_text(), "existing pin\n")

    def test_metadata_cli_emits_only_github_output_values(self):
        result = subprocess.run(
            [sys.executable, str(Path(__file__).with_name("package_release.py")),
             "metadata", "--source", str(self.source), "--tag", "v0.5.0", "--target", release.TARGET],
            check=True, capture_output=True, text=True,
        )
        self.assertEqual(dict(line.split("=", 1) for line in result.stdout.splitlines()), self.metadata())
        self.assertEqual(result.stderr, "")

    def test_installer_local_transport_rejects_wrong_upstream_origin(self):
        repository = "https://github.com/Dicklesworthstone/beads_viewer_rust"
        template = "{ repo }/releases/download/v{ version }/{ name }-{ version }-{ target }.tar.gz"
        self.assertEqual(
            install.local_url(template, repository, "http://127.0.0.1:12345"),
            "http://127.0.0.1:12345/Dicklesworthstone/beads_viewer_rust/releases/download/"
            "v{ version }/{ name }-{ version }-{ target }.tar.gz",
        )
        for origin in ("https://github.invalid", "http://github.com", "https://github.com:444"):
            with self.subTest(origin=origin), self.assertRaisesRegex(release.ReleaseError, "HTTPS origin"):
                install.local_url(
                    template.replace("{ repo }", origin + "/Dicklesworthstone/beads_viewer_rust"),
                    repository, "http://127.0.0.1:12345",
                )

    def test_current_installer_metadata_preserves_tagged_manifest(self):
        manifest_text = '''[package]
name = "beads_viewer_rust"
version = "0.4.1"
edition = "2024"
repository = "https://github.com/Dicklesworthstone/beads_viewer_rust"
[package.metadata.unrelated]
setting = "preserve me"
[package.metadata.binstall]
pkg-url = "https://github.com/old/release"
[features]
default = ["dashboard"]
dashboard = []
[dependencies]
serde = { version = "1.0", features = ["derive"] }
[[bin]]
name = "bvr"
path = "src/main.rs"
[[bin]]
name = "bvr-helper"
path = "src/bin/helper.rs"
required-features = ["dashboard"]
'''
        (self.source / "Cargo.toml").write_text(manifest_text, encoding="utf-8")
        (self.source / "src" / "bin").mkdir(parents=True)
        for path in ("src/main.rs", "src/bin/helper.rs"):
            (self.source / path).write_text("fn main() {}\n", encoding="utf-8")
        original = tomllib.loads(manifest_text)
        current_metadata = {
            "pkg-url": install.DEFAULT_URL,
            "bin-dir": "{ name }-{ version }-{ target }/{ bin }{ binary-ext }",
            "pkg-fmt": "tgz",
        }
        directory = self.root / "installer-manifest"
        directory.mkdir()
        path = install.current_manifest(directory, self.source, current_metadata)
        actual = tomllib.loads(path.read_text(encoding="utf-8"))
        self.assertEqual(actual["package"]["version"], "0.4.1")
        self.assertEqual(actual["package"]["name"], original["package"]["name"])
        self.assertEqual(actual["package"]["repository"], original["package"]["repository"])
        self.assertEqual(actual["bin"], original["bin"])
        self.assertEqual(actual["features"], original["features"])
        self.assertEqual(actual["dependencies"], original["dependencies"])
        self.assertEqual(actual["package"]["metadata"]["unrelated"], {"setting": "preserve me"})
        self.assertEqual(actual["package"]["metadata"]["binstall"], current_metadata)
        self.assertEqual(tomllib.loads((self.source / "Cargo.toml").read_text()), original)
        for binary in original["bin"]:
            self.assertTrue((directory / binary["path"]).is_file())


if __name__ == "__main__":
    unittest.main()
