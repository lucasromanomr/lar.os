#!/usr/bin/env python3
"""Check that files uploaded over HTTP are readable by an unprivileged container."""

import argparse
from pathlib import Path
import secrets
import stat
import subprocess
import tempfile

from integration_server import Server


def upload_files(server, exchange):
    byte_headers = {"Content-Type": "application/octet-stream"}
    direct = b"direct upload\x00\xff\n"
    entry = server.api("/api/v1/files/upload?dir=exchange&name=direct.bin", "POST", direct, headers=byte_headers)
    if entry["path"] != "exchange/direct.bin" or entry["sizeBytes"] != len(direct):
        raise ValueError("the direct upload returned the wrong file")

    first = b"first part\x00"
    second = b"\xffsecond part\n"
    resumed = first + second
    session = server.api("/api/v1/files/uploads", "POST", {
        "dir": "exchange", "name": "resumed.bin", "size": len(resumed),
    })
    if session["received"] != 0 or session["size"] != len(resumed):
        raise ValueError("the resumable upload returned the wrong initial size or offset")
    path = f"/api/v1/files/uploads/{session['id']}"
    partial = server.api(f"{path}?offset=0", "PATCH", first, headers=byte_headers)
    if partial != {"received": len(first), "entry": None} or (exchange / "resumed.bin").exists():
        raise ValueError("the first upload part was not staged correctly")
    status = server.api(path)
    if status["received"] != len(first) or status["size"] != len(resumed):
        raise ValueError("the upload status returned the wrong resume offset")

    finished = server.api(f"{path}?offset={status['received']}", "PATCH", second, headers=byte_headers)
    if finished["received"] != len(resumed) or (finished["entry"] or {}).get("path") != "exchange/resumed.bin":
        raise ValueError("the second upload part did not publish the complete file")
    return {"direct.bin": direct, "resumed.bin": resumed}


def verify_files(exchange, expected):
    for name, content in expected.items():
        file = exchange / name
        mode = stat.S_IMODE(file.stat().st_mode)
        if mode != 0o644:
            raise ValueError(f"{name} has mode {mode:04o}, expected 0644 under service umask 0077")
        if file.read_bytes() != content:
            raise ValueError(f"{name} does not contain the uploaded bytes")

    # Docker parses mount options as CSV, including paths under a custom TMPDIR.
    source = str(exchange.resolve()).replace('"', '""')
    container = subprocess.run([
        "docker", "run", "--rm", "--network", "none", "--read-only", "--cap-drop", "ALL",
        "--user", "65534:65534", "--mount", f'type=bind,"source={source}",target=/uploads,readonly',
        "--entrypoint", "/bin/cat", "docker.io/library/nginx:alpine",
        *(f"/uploads/{name}" for name in expected),
    ], stdout=subprocess.PIPE, check=True, timeout=180)
    if container.stdout != b"".join(expected.values()):
        raise ValueError("the unprivileged container read unexpected bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to a built LarOS executable")
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory(prefix="lar-http-uploads-") as temporary:
            server = Server(args.binary.resolve(strict=True), Path(temporary) / "server")
            with server.started():
                server.setup("upload-smoke", secrets.token_urlsafe(24))
                exchange = server.files / "exchange"
                exchange.mkdir()
                exchange.chmod(0o755)
                expected = upload_files(server, exchange)
                verify_files(exchange, expected)
    except (OSError, ValueError, KeyError, AssertionError, subprocess.SubprocessError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Verified direct and resumable HTTP uploads with mode 0644 and non-root Docker read access")


if __name__ == "__main__":
    main()
