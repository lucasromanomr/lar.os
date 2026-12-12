#!/usr/bin/env python3
"""Build a verified zstd patch from one published LarOS package to the next."""
import argparse
import gzip
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

LIMIT = 128 * 1024 * 1024
PATTERN = r"lar-(\d+\.\d+\.\d+(?:-beta\.\d+)?)-(aarch64|x86_64)\.tar\.gz"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check(path):
    name = re.fullmatch(PATTERN, path.name)
    if not name or path.stat().st_size > LIMIT:
        raise ValueError(f"invalid package {path.name}")
    line = Path(str(path) + ".sha256").read_text(encoding="ascii").strip()
    if line != f"{digest(path)}  {path.name}":
        raise ValueError(f"checksum mismatch for {path.name}")
    return name.groups()


def decompress(package, raw):
    with gzip.open(package) as source, raw.open("wb") as dest:
        while block := source.read(1024 * 1024):
            if dest.tell() + len(block) > LIMIT:
                raise ValueError("oversized package")
            dest.write(block)


def reference(archive, output):
    top = archive.name.removesuffix(".tar.gz")
    # Seek in a plain tar when ordered web files differ from archive order.
    raw = output.with_suffix(".tar")
    decompress(archive, raw)
    with tarfile.open(raw, "r:") as tar, output.open("wb") as dest:
        members = [m for m in tar if m.isfile() and (
            m.name == f"{top}/bin/lar" or m.name.startswith(f"{top}/web/"))]
        if len(members) < 2 or sum(m.size for m in members) > LIMIT:
            raise ValueError("invalid release reference")
        for member in sorted(members, key=lambda m: m.name.encode()):
            shutil.copyfileobj(tar.extractfile(member), dest)


def build(old, new):
    version, arch = check(old)
    target, cpu = check(new)
    if cpu != arch or version == target:
        raise ValueError("choose different releases for the same CPU")
    name = f"lar-{target}-{arch}.from-{version}.zst"
    with tempfile.TemporaryDirectory(dir=new.parent) as directory:
        scratch = Path(directory)
        base, raw, patch = scratch / "base", scratch / "target.tar", scratch / name
        reference(old, base)
        decompress(new, raw)
        command = ["zstd", "-q", "-M256MB", f"--patch-from={base}"]
        subprocess.run([*command, "-10", str(raw), "-o", str(patch)], check=True)
        if patch.stat().st_size >= new.stat().st_size:
            print(f"Skipping {name}: full package is smaller")
            return
        rebuilt = scratch / "rebuilt.tar"
        subprocess.run([*command, "-d", str(patch), "-o", str(rebuilt)], check=True)
        with (scratch / "verified.gz").open("wb") as compressed:
            subprocess.run(["gzip", "-n", "-6", "-c", str(rebuilt)], stdout=compressed, check=True)
        if digest(scratch / "verified.gz") != digest(new):
            raise ValueError("patch did not reproduce the official package")
        sidecar = f"{digest(patch)}  {name}\n{digest(base)}  base\n"
        print(f"{name}: {patch.stat().st_size} of {new.stat().st_size} bytes", flush=True)
        patch.replace(new.parent / name)
        (new.parent / (name + ".sha256")).write_text(sidecar, encoding="ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    build(args.previous, args.target)
