"""Exercise the packaged executable, QMP, user networking and TCG on Linux."""

import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time


def connect(client, path, process):
    for _ in range(300):
        if process.poll() is not None:
            raise RuntimeError(f"Emulator exited with {process.returncode}")
        try:
            client.connect(str(path))
            return
        except (FileNotFoundError, ConnectionRefusedError):
            time.sleep(0.1)
    raise TimeoutError("No QMP socket")


def query(stream, command):
    stream.write(json.dumps({"execute": command}).encode() + b"\n")
    while line := stream.readline():
        result = json.loads(line)
        if "return" in result:
            return result["return"]
        if "error" in result:
            raise RuntimeError(result["error"])
    raise EOFError("Emulator disconnected")


def check(process, directory):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(10)
        connect(client, directory / "monitor", process)
        with client.makefile("rwb", buffering=0) as monitor:
            print(json.loads(monitor.readline())["QMP"]["version"])
            query(monitor, "qmp_capabilities")
            if not query(monitor, "query-status")["running"]:
                raise RuntimeError("VM stopped unexpectedly")
            if query(monitor, "query-block")[0]["device"] != "disk":
                raise RuntimeError("No raw test disk")
            for _ in range(300):
                if b"Linux version " in (directory / "console").read_bytes():
                    print("Linux ARM64 booted through the packaged TCG emulator")
                    break
                time.sleep(0.1)
            else:
                raise TimeoutError("No kernel message on the console")
            query(monitor, "quit")
            if process.wait(timeout=10):
                raise RuntimeError("Abnormal exit after QMP quit")


def smoke(work, runner, directory):
    lib = work / "runtime/lib/arm64-v8a"
    deps = ":".join(sorted(path.name for path in lib.glob("libdep_*.so")))
    with (directory / "disk").open("wb") as disk:
        disk.truncate(8 * 1024 * 1024)
    command = [
        runner, lib / "libloader.so", "--library-path", lib, "--preload", deps,
        lib / "libqemu.so", "-M", "virt", "-cpu", "max", "-accel", "tcg",
        "-m", "1024", "-smp", "2", "-nodefaults", "-display", "none",
        "-serial", "file:console", "-qmp", "unix:monitor,server=on,wait=off",
        "-drive", "file=disk,format=raw,if=none,id=disk",
        "-device", "virtio-blk-pci,drive=disk",
        "-netdev", "user,id=lan,hostfwd=tcp:127.0.0.1:0-:3000",
        "-device", "virtio-net-pci,netdev=lan,romfile=",
        "-kernel", work / "assets/kernel", "-initrd", work / "assets/boot.cpio.gz",
        "-append", "console=ttyAMA0 earlycon=pl011,0x9000000",
    ]
    env = {**os.environ, "GLIBC_TUNABLES": "glibc.pthread.rseq=0"}
    with subprocess.Popen(command, cwd=directory, env=env) as process:
        try:
            check(process, directory)
        finally:
            if process.poll() is None:
                process.kill()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        smoke(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(temp))
