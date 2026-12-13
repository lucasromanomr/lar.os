"""Validate launcher resources, isolation and the pinned package cache."""
from pathlib import Path
import sys
import tempfile
import xml.etree.ElementTree as xml

src = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(src))
from packages import fetch

app = src / 'app'
manifest = xml.parse(app / 'AndroidManifest.xml')
android = '{http://schemas.android.com/apk/res/android}'
service, = manifest.findall('application/service')
assert service.get(android + 'exported') == 'false'
assert service.get(android + 'stopWithTask') == 'false'
assert manifest.find('application').get(android + 'allowBackup') == 'false'
assert not any('STORAGE' in x.get(android + 'name') for x in manifest.findall('uses-permission'))


def keys(locale):
    elements = xml.parse(app / 'res' / ('values' + locale) / 'strings.xml').findall('string')
    return {item.get('name') for item in elements if item.get('translatable') != 'false'}


assert keys('') == keys('-pt')
with tempfile.TemporaryDirectory() as temp:
    cache = Path(temp)
    (cache / 'test.deb').write_bytes(b'bad')
    for path in ['pool/main/test.deb', '../test.deb']:
        try:
            fetch(cache, (path, '0' * 64))
        except ValueError:
            continue
        raise AssertionError('Invalid or corrupt package was accepted')
print('Resources, manifest and cache validation passed')

from runtime.source_index import sources

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    record = {'package': 'laros-qemu', 'version': '1'}
    entry = {'version': '1', 'recipe': 'demo', 'archives': {'https://example.org/source': 'a' * 64}}
    known = {'laros-qemu': entry}
    (root / 'demo').mkdir()
    (root / 'demo/build.sh').write_text('a' * 64)
    assert sources([record], known, root) == known
    for items in ([], [dict(record, version='2')], [record, dict(record, package='jack2')]):
        try:
            sources(items, known, root)
        except ValueError:
            continue
        raise AssertionError('Unreviewed native package accepted')
    (root / 'demo/build.sh').write_text('b' * 64)
    try:
        sources([record], known, root)
    except ValueError:
        pass
    else:
        raise AssertionError('Unreviewed archive hash accepted')
print('Native source inventory checks passed')

import hashlib
from collect_sources import fetch as fetch_source

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp).resolve()
    (root / 'archive').write_bytes(b'test')
    digest = hashlib.sha256(b'test').hexdigest()
    fetch_source('https://example.org/archive', 'archive', digest, root)
    try:
        fetch_source('https://example.org/archive', '../outside', digest, root)
    except ValueError:
        pass
    else:
        raise AssertionError('Source path escaped archive')
print('Source cache checks passed')
