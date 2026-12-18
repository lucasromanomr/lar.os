"""Recover old Compose source references from the signed Debian build-day archive."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from source_index import authenticated_records, HERE

SNAPSHOT = 'https://snapshot.debian.org/archive/debian/20250315T000000Z/'


def matches(release, index, missing):
    match = re.search(r'^ ([0-9a-f]{64}) +\d+ main/source/Sources\.xz$', release, re.M)
    if not match:
        raise ValueError('No authenticated Sources.xz entry')
    wanted = {(item['source'], item['version']) for item in missing}
    found = {}
    for source in authenticated_records(index, match[1]):
        key = source['Package'], source['Version']
        if key not in wanted:
            continue
        wanted.remove(key)
        for line in source['Checksums-Sha256'].splitlines():
            if line.strip():
                digest, _, filename = line.split()
                path = source['Directory'] + '/' + filename
                if not re.fullmatch(r'pool/main/[a-z0-9.+-]+/[a-z0-9.+-]+/[\w.+~-]+', path) or '..' in path:
                    raise ValueError(f'Unexpected archive path {path}')
                found[path] = digest
    return found, wanted


def recover(directory):
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        for name in ('InRelease', 'main/source/Sources.xz'):
            subprocess.run(['curl', '--proto', '=https', '-fsSL', '--max-time', '90', '--retry', '2',
                            '-o', work / Path(name).name, SNAPSHOT + 'dists/sid/' + name], check=True)
        subprocess.run(['sqv', '--keyring=/usr/share/keyrings/debian-archive-keyring.gpg',
                        '--output', work / 'Release', '--cleartext', work / 'InRelease'], check=True)
        release = (work / 'Release').read_text()
        if 'Codename: sid\n' not in release:
            raise ValueError('Expected the Debian unstable index')
        missing = json.loads((HERE / 'historical-sources.json').read_text())
        found, wanted = matches(release, work / 'Sources.xz', missing)
        print(f'Matched {len(missing) - len(wanted)} of {len(missing)} historical source references')
        if wanted:
            raise ValueError(f'Unresolved historical sources {sorted(wanted)}')
        lock = ''.join(f'{digest}  {path}\n' for path, digest in sorted(found.items()))
        (directory / 'historical.sha256').write_text(lock)
        if lock != (HERE / 'historical.sha256').read_text():
            raise ValueError('Historical source hashes differ from the pinned archive')


if __name__ == '__main__':
    recover(Path(sys.argv[1]))
