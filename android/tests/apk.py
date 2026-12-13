"""Verify the contents of the sealed APK against both inventories."""
import hashlib
import json
from pathlib import Path
import sys
from zipfile import ZipFile


def verify(apk):
    with ZipFile(apk) as archive:
        paths = set(archive.namelist())
        if len(paths) != len(archive.infolist()):
            raise ValueError('Duplicate APK member')
        prefix = 'assets/guest-notices/'
        for name in json.loads(archive.read(prefix + 'packages.json')):
            if not archive.read(prefix + 'copyright/' + name + '.txt'):
                raise ValueError(f'Empty notice for {name}')
        for name in ('laros/LICENSE.md', 'common-licenses/GPL-2', 'sources.sha256', 'historical.sha256'):
            if not archive.read(prefix + name):
                raise ValueError(f'Empty notice {name}')
        runtime = 'assets/runtime-notices/'
        if not archive.read(runtime + 'THIRD_PARTY.md'):
            raise ValueError('Missing notice guide')
        expected = {}
        for row in archive.read(runtime + 'runtime.sha256').decode().splitlines():
            digest, name = row.split()
            expected[name] = digest
        if 'libloader.so' not in expected:
            inventory = json.loads(archive.read(runtime + 'inventory.json'))
            if "libandroid-support.so" in expected or any("libandroid-support.so" in e["needed"] for e in inventory):
                raise ValueError("Unexpected Android support library")
            server = json.loads(archive.read(runtime + 'laros/inventory.json'))
            if not server or any(not item['source'] or not item['license'] for item in server.values()):
                raise ValueError('Incomplete LarOS notices')
            for dependency in server:
                if not any(path.startswith(runtime + 'laros/' + dependency + '/') and not path.endswith('/')
                           for path in paths):
                    raise ValueError(f'Missing notices for {dependency}')
            refs = json.loads(archive.read(runtime + 'source-packages.json'))
            if {k: v['version'] for k, v in refs.items()} != {e['package']: e['version'] for e in inventory}:
                raise ValueError('Native package source versions differ')
            if {item['file']: item['sha256'] for item in inventory} != expected:
                raise ValueError('Native package inventory mismatch')
        actual = {path: hashlib.sha256(archive.read(path)).hexdigest()
                  for path in paths if path.startswith('lib/') and not path.endswith('/')}
        if 'libqemu.so' not in expected or {'lib/arm64-v8a/' + k: v for k, v in expected.items()} != actual:
            raise ValueError('Native APK contents differ from staged files')
        print(f'Verified guest notices and {len(actual)} packaged ARM64 binaries')


if __name__ == '__main__':
    verify(Path(sys.argv[1]))
