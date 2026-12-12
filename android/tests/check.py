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
