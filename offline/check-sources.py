"""Check archives against the guest and native manifests sealed in the signed APK."""
import hashlib
import json
from pathlib import Path
import tarfile

base = Path('assets')
guest = base / 'guest-notices'
native = base / 'runtime-notices'
expected = {}
for name, prefix in [('sources', ''), ('historical', 'historical/')]:
    for line in (guest / (name + '.sha256')).read_text().splitlines():
        checksum, path = line.split()
        expected[prefix + path] = checksum
for name, item in json.loads((native / 'source-packages.json').read_text()).items():
    for link, value in item['archives'].items():
        expected['native/' + name + '/' + link.split('/')[-1]] = value
with tarfile.open('upstream.tar', 'r:') as source:
    for member in source:
        if not member.isfile():
            continue
        path = member.name
        if path not in expected and path.startswith('native/libandroid-support/'):
            continue
        with source.extractfile(member) as stream:
            if hashlib.file_digest(stream, 'sha256').hexdigest() != expected.pop(path):
                raise ValueError(path)
if expected:
    raise ValueError(list(expected))
print('All archives required by both inventories are present')
