#!/usr/bin/env python3
"""Validate tagged sources and package the Linux release using Python 3.11+."""

import argparse
import gzip
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tomllib


PACKAGE = "beads_viewer_rust"
TARGET = "x86_64-unknown-linux-musl"
VERSION_PATTERN = r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?"
TOOLCHAIN_PATTERN = r"(?:[0-9]+\.[0-9]+\.[0-9]+|(?:nightly|beta)-[0-9]{4}-[0-9]{2}-[0-9]{2})"


class ReleaseError(Exception):
    """An input is unsuitable for a release; no existing artifact is replaced."""


def git(source: Path, *args: str) -> str:
    try:
        result = subprocess.run(
            ["git", "-C", str(source), *args],
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )
    except subprocess.CalledProcessError as error:
        raise ReleaseError(f"git {' '.join(args)} failed: {error.stderr.strip()}") from error
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ReleaseError(f"cannot inspect source repository: {error}") from error
    return result.stdout.strip()


def toml_table(path: Path, name: str) -> dict:
    try:
        with path.open("rb") as stream:
            table = tomllib.load(stream).get(name)
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ReleaseError(f"cannot read {path}: {error}") from error
    if not isinstance(table, dict):
        raise ReleaseError(f"{path} must contain a [{name}] table")
    return table


def metadata(source: Path, tag: str, target: str) -> dict[str, str]:
    """Return metadata only when this clean checkout is the requested version tag."""
    source = source.resolve()
    if target != TARGET:
        raise ReleaseError(f"unsupported target {target!r}; expected {TARGET}")
    package = toml_table(source / "Cargo.toml", "package")
    if package.get("name") != PACKAGE:
        raise ReleaseError(f"Cargo.toml package.name must be {PACKAGE!r}")
    version = package.get("version")
    if not isinstance(version, str) or not re.fullmatch(VERSION_PATTERN, version):
        raise ReleaseError("Cargo.toml package.version must be a literal version")
    if tag != f"v{version}":
        raise ReleaseError(f"release tag {tag!r} must equal v{version}")
    toolchain = toml_table(source / "rust-toolchain.toml", "toolchain").get("channel")
    if not isinstance(toolchain, str) or not re.fullmatch(TOOLCHAIN_PATTERN, toolchain):
        raise ReleaseError("rust-toolchain.toml must pin a Rust version or dated toolchain")
    commit = git(source, "rev-parse", "--verify", "HEAD^{commit}")
    tagged_commit = git(source, "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}")
    if commit != tagged_commit:
        raise ReleaseError(f"HEAD {commit} does not match tag {tag} ({tagged_commit})")
    if git(source, "status", "--porcelain", "--untracked-files=no"):
        raise ReleaseError("release source has tracked changes; build from a clean tag checkout")
    epoch = git(source, "show", "-s", "--format=%ct", commit)
    if not epoch.isdecimal():
        raise ReleaseError(f"tagged commit has an invalid timestamp: {epoch!r}")
    return {
        "version": version,
        "tag": tag,
        "target": target,
        "archive": f"{PACKAGE}-{version}-{target}.tar.gz",
        "toolchain": toolchain,
        "source_date_epoch": epoch,
        "commit": commit,
    }


def validate_binary(binary: Path, info: dict[str, str]) -> None:
    if not os.access(binary, os.X_OK):
        raise ReleaseError(f"release binary is not executable: {binary}")
    try:
        result = subprocess.run(
            [str(binary), "--version"],
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ReleaseError(f"release binary --version failed: {error}") from error
    # bvr prints its version to stderr. Accept stdout as well, but require the
    # full version record so a differently targeted or stale binary is refused.
    reported = (result.stdout + result.stderr).strip()
    match = re.fullmatch(r"bvr (\S+) \(([^,]+), ([^,]+), ([^)]+)\)", reported)
    if not match or match[1] != info["version"] or match[3] != info["target"]:
        raise ReleaseError(
            f"release binary must report bvr {info['version']} for {info['target']}; "
            f"reported {reported!r}"
        )


def package_release(source: Path, tag: str, target: str, output: Path) -> Path:
    source = source.resolve()
    info = metadata(source, tag, target)
    binary = source / "target" / target / "release" / "bvr"
    members = [(binary, "bvr", 0o755), (source / "README.md", "README.md", 0o644),
               (source / "LICENSE", "LICENSE", 0o644)]
    for path, _, _ in members:
        if path.is_symlink() or not path.is_file():
            raise ReleaseError(f"required release file is missing or is not a regular file: {path}")
    validate_binary(binary, info)
    output = output.resolve()
    archive = output / info["archive"]
    checksum = output / f"{info['archive']}.sha256"
    for path in (archive, checksum):
        if path.exists() or path.is_symlink():
            raise ReleaseError(f"refusing to replace existing release artifact: {path}")
    output.mkdir(parents=True, exist_ok=True)
    stem = info["archive"].removesuffix(".tar.gz")
    epoch = int(info["source_date_epoch"])
    # Explicit TarInfo records avoid filesystem owner, timestamp, and permission
    # differences; the gzip header carries no source filename or wall-clock time.
    with archive.open("xb") as raw:
        with gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT) as tar:
                directory = tarfile.TarInfo(f"{stem}/")
                directory.type = tarfile.DIRTYPE
                directory.mode = 0o755
                directory.mtime = epoch
                tar.addfile(directory)
                for path, name, mode in members:
                    entry = tarfile.TarInfo(f"{stem}/{name}")
                    entry.mode = mode
                    entry.mtime = epoch
                    entry.size = path.stat().st_size
                    with path.open("rb") as stream:
                        tar.addfile(entry, stream)
    with archive.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    with checksum.open("x", encoding="ascii", newline="\n") as stream:
        stream.write(f"{digest}  {archive.name}\n")
    return archive


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("metadata", "package"):
        command = commands.add_parser(name)
        command.add_argument("--source", type=Path, required=True)
        command.add_argument("--tag", required=True)
        command.add_argument("--target", required=True)
        if name == "package":
            command.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == "metadata":
            for key, value in metadata(args.source, args.tag, args.target).items():
                print(f"{key}={value}")
        else:
            archive = package_release(args.source, args.tag, args.target, args.output)
            print(f"Packaged {archive}")
            print(f"Checksum {archive}.sha256")
    except (ReleaseError, OSError) as error:
        print(f"release packaging: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
