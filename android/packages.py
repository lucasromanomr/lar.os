"""Download pinned Debian archives into a cache and extract without running their scripts."""
import concurrent.futures
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def fetch(cache, entry):
    path, expected = entry
    if not path.startswith("pool/main/") or ".." in path or not path.endswith(".deb"):
        raise ValueError("Invalid Debian package path")
    target = cache / Path(path).name
    if not target.is_file():
        with tempfile.NamedTemporaryFile(dir=cache, delete=False) as part:
            try:
                subprocess.run([
                    "curl", "--fail", "--silent", "--show-error", "--location", "--retry", "3",
                    "--proto", "=https", "https://deb.debian.org/debian/" + path,
                ], check=True, stdout=part)
                part.flush()
                if hashlib.sha256(Path(part.name).read_bytes()).hexdigest() != expected:
                    raise ValueError(f"Checksum mismatch for {path}")
                Path(part.name).replace(target)
            finally:
                Path(part.name).unlink(missing_ok=True)
    if hashlib.sha256(target.read_bytes()).hexdigest() != expected:
        raise ValueError(f"Checksum mismatch for {target.name}")
    return target


def main(lock, cache, root):
    cache.mkdir(parents=True, exist_ok=True)
    root.mkdir(parents=True)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for package in pool.map(lambda item: fetch(cache, item), json.loads(lock.read_text()).values()):
            subprocess.run(["dpkg-deb", "--extract", package, root], check=True)


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
