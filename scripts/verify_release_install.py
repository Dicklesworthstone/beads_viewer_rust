#!/usr/bin/env python3
"""Install the real release archive with cargo-binstall before publishing it."""

import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import tomllib
from urllib.parse import unquote, urlsplit

sys.dont_write_bytecode = True
import package_release as release


# A documented cargo-binstall default candidate, also supported by v0.5.0's
# already-published manifest. No binary path or archive format is overridden.
DEFAULT_URL = "{ repo }/releases/download/v{ version }/{ name }-{ version }-{ target }.tar.gz"


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def toml_value(value) -> str:
    """Encode manifest values as TOML literals, including nested inline tables."""
    if isinstance(value, dict):
        entries = (f"{json.dumps(key)} = {toml_value(item)}" for key, item in value.items())
        return "{ " + ", ".join(entries) + " }"
    if isinstance(value, list):
        return "[" + ", ".join(map(toml_value, value)) + "]"
    if isinstance(value, (str, bool, int, float)):
        return json.dumps(value, ensure_ascii=False, allow_nan=False)
    raise release.ReleaseError(f"unsupported installer metadata value: {value!r}")


def current_manifest(directory: Path, source: Path, binstall: dict) -> Path:
    # Keep the released package's identity, even when main has moved to another
    # version. Only installer metadata changes; binary definitions, features,
    # and all other tagged manifest values remain intact.
    with (source / "Cargo.toml").open("rb") as stream:
        document = tomllib.load(stream)
    document["package"].setdefault("metadata", {})["binstall"] = binstall
    lines = [f"{toml_value(key)} = {toml_value(value)}" for key, value in document.items()]
    path = directory / "Cargo.toml"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    for name in ("src", "tests", "benches", "examples"):
        if (source / name).exists():
            (directory / name).symlink_to(source / name, target_is_directory=True)
    return path


def local_url(template: str, repository: str, origin: str) -> str:
    if not isinstance(template, str):
        raise release.ReleaseError("binstall pkg-url must be a string")
    expanded = re.sub(r"\{\s*repo\s*\}", lambda _: repository, template)
    parsed = urlsplit(expanded)
    upstream = urlsplit(repository)
    if parsed.scheme != "https" or parsed.netloc != upstream.netloc or parsed.fragment:
        raise release.ReleaseError(f"release URL must use the repository's HTTPS origin: {template!r}")
    # Only transport changes. The real manifest's release path, filename, and
    # version/target templates still have to resolve to the produced asset.
    return origin + parsed.path + (f"?{parsed.query}" if parsed.query else "")


def archive_handler(archive: Path, expected_path: str, downloads: list):
    class Handler(BaseHTTPRequestHandler):
        def respond(self, body):
            if unquote(urlsplit(self.path).path) != expected_path:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "application/gzip")
            self.send_header("Content-Length", str(archive.stat().st_size))
            self.end_headers()
            if body:
                downloads.append(self.path)
                try:
                    with archive.open("rb") as stream:
                        shutil.copyfileobj(stream, self.wfile)
                except (BrokenPipeError, ConnectionResetError):
                    pass  # Concurrent installer probes may cancel a request.

        def do_HEAD(self):
            self.respond(False)

        def do_GET(self):
            self.respond(True)

        def log_message(self, *_args):
            pass

    return Handler


def verify(args) -> None:
    source = args.source.resolve()
    info = release.metadata(source, args.tag, args.target)
    package = release.toml_table(source / "Cargo.toml", "package")
    current = release.toml_table(args.metadata_manifest, "package")
    current_binstall = current.get("metadata", {}).get("binstall", {})
    if current.get("name") != release.PACKAGE or not current_binstall.get("pkg-url"):
        raise release.ReleaseError("metadata manifest must describe this package's binstall release URL")
    repository = package.get("repository")
    if not isinstance(repository, str) or urlsplit(repository).netloc != "github.com":
        raise release.ReleaseError("tagged package must identify its GitHub repository")
    if sys.platform != "linux" or os.uname().machine != "x86_64" or not os.confstr("CS_GNU_LIBC_VERSION"):
        raise release.ReleaseError("run this installation check on Linux x86-64 with glibc")
    binstall = args.binstall.resolve()
    if not binstall.is_file() or not os.access(binstall, os.X_OK):
        raise release.ReleaseError(f"cargo-binstall executable is missing: {binstall}")
    archive = args.dist.resolve() / info["archive"]
    checksum = Path(f"{archive}.sha256").read_text(encoding="ascii").split()
    if checksum != [digest(archive), archive.name]:
        raise release.ReleaseError("release archive does not match its SHA-256 sidecar")
    member = f"{archive.name.removesuffix('.tar.gz')}/bvr"
    with tarfile.open(archive, "r:gz") as tar:
        if not tar.getmember(member).isfile():
            raise release.ReleaseError("release archive must contain a regular bvr executable")
        with tar.extractfile(member) as stream:
            binary_digest = hashlib.file_digest(stream, "sha256").hexdigest()

    # Keep HOME unchanged. Explicit roots/settings and a fresh working directory
    # isolate installs; no credentials, Cargo target overrides, or proxies leak in.
    environment = {key: os.environ[key] for key in ("HOME", "TMPDIR") if key in os.environ}
    environment.update({
        "PATH": "/usr/bin:/bin",
        "LANG": "C.UTF-8",
        "NO_PROXY": "127.0.0.1,localhost",
        "no_proxy": "127.0.0.1,localhost",
        "CARGO_HTTP_USER_AGENT": "beads_viewer_rust-agent (+https://github.com/Dicklesworthstone/beads_viewer_rust)",
    })
    if any(shutil.which(command, path=environment["PATH"]) for command in ("cargo", "rustc")):
        raise release.ReleaseError("installation smoke-test PATH must not expose Cargo or rustc")
    repo_path = urlsplit(repository.rstrip("/").removesuffix(".git")).path
    expected_path = f"{repo_path}/releases/download/{info['tag']}/{archive.name}"
    downloads = []
    with tempfile.TemporaryDirectory(prefix="bvr-release-install-") as temporary:
        root = Path(temporary)
        manifest = current_manifest(root, source, current_binstall)
        tagged_binstall = package.get("metadata", {}).get("binstall", {})
        cases = [
            ("tagged-manifest", source / "Cargo.toml", tagged_binstall.get("pkg-url", DEFAULT_URL)),
            ("current-metadata", manifest, current_binstall["pkg-url"]),
        ]
        with ThreadingHTTPServer(("127.0.0.1", 0), archive_handler(archive, expected_path, downloads)) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                origin = f"http://127.0.0.1:{server.server_port}"
                for label, manifest, template in cases:
                    case = root / label
                    case.mkdir()
                    install = case / "installed"
                    install.mkdir()
                    before = len(downloads)
                    command = [
                        str(binstall), release.PACKAGE, "--version", info["version"],
                        "--manifest-path", str(manifest),
                        "--pkg-url", local_url(template, repository, origin),
                        "--strategies", "crate-meta-data", "--no-confirm", "--no-track",
                        "--disable-telemetry", "--no-discover-github-token", "--allow-insecure-http",
                        "--install-path", str(install), "--root", str(case),
                        "--settings", str(case / "settings.toml"),
                    ]
                    # No target override: exercise host detection and GNU-to-musl
                    # selection. crate-meta-data excludes source/third-party fallback.
                    result = subprocess.run(
                        command, cwd=case, env=environment, capture_output=True, text=True, timeout=120,
                    )
                    if result.returncode:
                        raise release.ReleaseError(f"{label} installation failed:\n{result.stdout}{result.stderr}")
                    installed = install / "bvr"
                    if len(downloads) == before or not installed.is_file() or digest(installed) != binary_digest:
                        raise release.ReleaseError(f"{label} did not download and install the packaged bvr bytes")
                    release.validate_binary(installed, info)
                    print(f"PASS {label}: downloaded, installed, and ran the exact packaged bvr {info['version']}")
            finally:
                server.shutdown()
                thread.join()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("binstall", "source", "dist", "metadata-manifest"):
        parser.add_argument(f"--{flag}", type=Path, required=True)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--target", required=True)
    try:
        verify(parser.parse_args())
    except (release.ReleaseError, OSError, ValueError, KeyError, tarfile.TarError, subprocess.SubprocessError) as error:
        print(f"release installation: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
