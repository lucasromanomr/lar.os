"""Collect verified archive files for review. This does not approve redistribution."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent


def archives(work):
    native = json.loads((work / 'runtime-notices/source-packages.json').read_text())
    known = json.loads((HERE / 'runtime/source-packages.json').read_text())
    if 'laros-qemu' not in native or any(known.get(k) != v for k, v in native.items()):
        raise ValueError('Unknown native sources')
    for name, info in native.items():
        for url, digest in info['archives'].items():
            yield url, f'native/{name}/{url.split("/")[-1]}', digest
    for line in (HERE / 'guest/sources.sha256').read_text().splitlines():
        digest, path = line.split()
        yield 'https://deb.debian.org/debian/' + path, path, digest


def sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def fetch(url, relative, digest, dest):
    target = dest / relative
    if not target.resolve().is_relative_to(dest) or not re.fullmatch('[a-f0-9]{64}', digest):
        raise ValueError('Invalid source entry')
    if target.is_file() and sha256(target) == digest:
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        partial = Path(temp) / 'download'
        subprocess.run(['curl', '--proto', '=https', '-fsSL', '--retry', '2',
                        '-o', partial, url], check=True)
        if sha256(partial) != digest:
            raise ValueError(f'Source checksum mismatch for {relative}')
        partial.replace(target)


def collect(work, dest):
    dest.mkdir(parents=True, exist_ok=True)
    historical = work / 'historical.sha256'
    entries = list(archives(work))
    gaps = json.loads((HERE / 'guest/missing-sources.json').read_text())
    if gaps and historical.exists():
        # Accept only a freshly authenticated index, never trust a reused lock alone.
        subprocess.run([sys.executable, '-B', HERE / 'guest/historical.py', work], check=True)
        for line in historical.read_text().splitlines():
            digest, path = line.split()
            url = 'https://snapshot.debian.org/archive/debian/20250315T000000Z/' + path
            entries.append((url, 'historical/' + path, digest))
        gaps = []
    unavailable = []
    count = 0
    for url, path, digest in entries:
        try:
            fetch(url, path, digest, dest)
            count += 1
        except (ValueError, subprocess.CalledProcessError):
            unavailable.append(path)
    print(f'{count} verified sources. Preserve build scripts, recipes, patches and notices separately.')
    if unavailable or gaps:
        for path in unavailable:
            print('Unavailable or checksum mismatch:', path)
        raise SystemExit(f'{len(unavailable)} archives unavailable. {len(gaps)} historical references require review.')


if __name__ == '__main__':
    collect(*(Path(p).resolve() for p in sys.argv[1:]))
