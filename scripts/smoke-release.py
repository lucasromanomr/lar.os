#!/usr/bin/env python3
"""Verify a LarOS release archive and start an isolated copy on a matching CPU."""

import argparse
import hashlib
import http.cookiejar
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import secrets
import shutil
import socket
import subprocess
import tarfile
import tempfile
import time
from urllib.request import HTTPCookieProcessor, ProxyHandler, Request, build_opener


def verify_checksum(archive):
    sidecar = archive.with_name(archive.name + ".sha256")
    digest, filename = sidecar.read_text(encoding="ascii").strip().split(maxsplit=1)
    if filename.lstrip("*") != archive.name or not re.fullmatch(r"[0-9a-fA-F]{64}", digest):
        raise ValueError(f"invalid checksum entry for {archive.name}")
    calculated = hashlib.sha256()
    with archive.open("rb") as package:
        for block in iter(lambda: package.read(1024 * 1024), b""):
            calculated.update(block)
    if calculated.hexdigest() != digest.lower():
        raise ValueError(f"checksum mismatch for {archive.name}")


def unpack(archive, scratch, name):
    with tarfile.open(archive, "r:gz") as package:
        for entry in package:
            relative = PurePosixPath(entry.name)
            if not relative.parts or relative.parts[0] != name or ".." in relative.parts:
                raise ValueError(f"entry outside the release directory: {entry.name}")
            destination = scratch.joinpath(*relative.parts)
            if entry.isdir():
                destination.mkdir(parents=True, exist_ok=True)
            elif entry.isfile():
                destination.parent.mkdir(parents=True, exist_ok=True)
                with package.extractfile(entry) as data, destination.open("xb") as output:
                    shutil.copyfileobj(data, output)
            else:
                raise ValueError(f"unexpected archive entry type: {entry.name}")
    return scratch / name


def verify_package(package, version, arch):
    for filename in ("bin/lar", "web/index.html", "install.sh", "uninstall.sh", "lar.service", "VERSION"):
        if not (package / filename).is_file():
            raise ValueError(f"release is missing {filename}")
    if (package / "VERSION").read_text(encoding="ascii").split(maxsplit=1)[:1] != [version]:
        raise ValueError("VERSION disagrees with the archive name")
    binary = package / "bin/lar"
    with binary.open("rb") as elf:
        header = elf.read(20)
    machine = int.from_bytes(header[18:20], "little")
    if not header.startswith(b"\x7fELF\x02\x01") or machine != {"aarch64": 183, "x86_64": 62}[arch]:
        raise ValueError(f"archive does not contain a 64-bit {arch} executable")
    binary.chmod(0o700)
    return binary


def wait_until_ready(process, request, log):
    deadline = time.monotonic() + 30
    while process.poll() is None and time.monotonic() < deadline:
        try:
            if "lar listening" in log.read_text(encoding="utf8", errors="replace") and request("/api/health") == b"ok":
                return
        except OSError:
            pass
        time.sleep(0.15)
    raise ValueError(f"isolated server did not become ready\n{log.read_text(encoding='utf8', errors='replace')[-3500:]}")


def smoke_server(binary, package, scratch, version):
    if os.geteuid() == 0:
        raise ValueError("run the smoke test as a regular user")
    if subprocess.check_output([binary, "--version"], text=True, timeout=10).strip() != f"lar {version}":
        raise ValueError("the executable reports a different version")
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    address = f"http://127.0.0.1:{port}"
    opener = build_opener(ProxyHandler({}), HTTPCookieProcessor(http.cookiejar.CookieJar()))

    def request(path, payload=None):
        call = Request(address + path)
        if payload is not None:
            call.data = json.dumps(payload).encode()
            call.add_header("Content-Type", "application/json")
        with opener.open(call, timeout=5) as response:
            return response.read()

    env = {key: val for key, val in os.environ.items() if not key.startswith("LAR_")}
    env.update(
        LAR_ADDR=f"127.0.0.1:{port}",
        LAR_TRIAL="1",
        LAR_DATA_DIR=str(scratch / "data"),
        LAR_FILES_ROOT=str(scratch / "files"),
        LAR_SAMBA_CONF=str(scratch / "smb.conf"),
        LAR_WEB_DIR=str(package / "web"),
        LAR_VMS_DIR=str(scratch / "vms"),
        LAR_LEGACY_ENV=str(scratch / "legacy.env"),
        LAR_UPDATE_REPO="",
        LAR_STORE_URL="http://127.0.0.1:1/disabled",
        DOCKER_HOST=f"unix://{scratch}/disabled-docker.sock",
        RUST_LOG="info",
    )
    log = scratch / "server.log"
    with log.open("wb") as output:
        process = subprocess.Popen([binary], cwd=scratch, env=env, stdout=output, stderr=subprocess.STDOUT)
        try:
            wait_until_ready(process, request, log)
            if b"LarOS" not in request("/") or not json.loads(request("/api/v1/auth/status"))["setupRequired"]:
                raise ValueError("the web UI or first-run endpoint was unavailable")
            username = "release-smoke"
            request("/api/v1/auth/setup", {"username": username, "password": secrets.token_urlsafe(24)})
            user = json.loads(request("/api/v1/auth/status"))["user"]
            if user is None or user["username"] != username or not json.loads(request("/api/v1/system/summary"))["trial"]:
                raise ValueError("the initial owner session or trial mode was unavailable")
        finally:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="trusted release archive next to its .sha256 file")
    parser.add_argument("--check-only", action="store_true", help="verify the package without starting the binary")
    args = parser.parse_args()
    match = re.fullmatch(r"(lar-([\w.+-]+)-(aarch64|x86_64))\.tar\.gz", args.archive.name)
    if not match:
        parser.error("expected lar-<version>-<arch>.tar.gz")
    name, version, arch = match.groups()
    try:
        verify_checksum(args.archive)
        with tempfile.TemporaryDirectory(prefix="lar-release-smoke-") as temporary:
            scratch = Path(temporary)
            package = unpack(args.archive, scratch, name)
            binary = verify_package(package, version, arch)
            print(f"Verified the checksum and contents of {args.archive.name}")
            if not args.check_only:
                if platform.system() != "Linux" or platform.machine() != arch:
                    raise ValueError("running the server needs Linux on the matching CPU. Use --check-only for other hosts")
                smoke_server(binary, package, scratch, version)
                print("Verified startup, web UI, first-run owner and authenticated system status")
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, tarfile.TarError) as error:
        parser.exit(1, f"error: {error}\n")


if __name__ == "__main__":
    main()
