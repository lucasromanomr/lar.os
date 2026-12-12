"""Collect third-party notices from the locked ARM64 server and web dependency trees."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

REVISION = 'dc2fd679927509616a6c53def181d50a1585f0b9'
# These crates omit workspace-level licenses from their archives. Use the exact
# upstream commit in .cargo_vcs_info.json and independently pin each text.
EXTRA = {
    'asn1-rs-impl': ('rusticata/asn1-rs', {
        'LICENSE-MIT': 'a5c61b93b6ee1d104af9920cf020ff3c7efe818e31fe562c72261847a728f513',
        'LICENSE-APACHE': 'a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2',
    }),
    'bollard-stubs': ('fussybeaver/bollard', {
        'LICENSE': '9231b34da0d3ca12b3122afbdcb91637a5bc91c3195fa74c871b8fe73c821e0e',
    }),
    'ts-rs': ('Aleph-Alpha/ts-rs', {
        'LICENSE': 'db7f7f8e7236a2d0b41b855b2501b7b913caebbcda6ce498637a304ad1706ce1',
    }),
}


def notices(package, source, output):
    output.mkdir(parents=True, exist_ok=True)
    for path in source.rglob('*'):
        if 'node_modules' in path.relative_to(source).parts or path.is_symlink() or not path.is_file():
            continue
        if not any(re.match(r'^(licen[cs]es?|notice|copyright|copying|unlicense|ofl)([._-]|$)', part, re.I)
                   for part in path.relative_to(source).parts):
            continue
        target = output / path.relative_to(source)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
    key = 'ts-rs' if package == 'ts-rs-macros' else package
    if key in EXTRA:
        repo, documents = EXTRA[key]
        commit = json.loads((source / '.cargo_vcs_info.json').read_text())['git']['sha1']
        if not re.fullmatch('[0-9a-f]{40}', commit):
            raise ValueError('Invalid upstream revision')
        for name, digest in documents.items():
            url = f'https://raw.githubusercontent.com/{repo}/{commit}/{name}'
            text = subprocess.check_output(['curl', '--proto', '=https', '-fsSL', '--retry', '2', url])
            if hashlib.sha256(text).hexdigest() != digest:
                raise ValueError(f'Unexpected license for {package}')
            (output / name).write_bytes(text)
    if not any(output.iterdir()):
        raise ValueError(f'Missing license notice for {package}')


def collect(cargo, web, dest):
    tree = subprocess.check_output([
        'cargo', 'tree', '-p', 'lar-server', '--locked', '--target', 'aarch64-unknown-linux-gnu',
        '--edges', 'normal', '--prefix', 'none', '--format', '{p}\t{l}',
    ], cwd=cargo, text=True)
    crates = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo')) / 'registry/src'
    inventory = {}
    for row in sorted(set(line.removesuffix(' (*)') for line in tree.splitlines())):
        package, license_id = row.split('\t')
        if ' (' in package and '(proc-macro)' not in package:
            if 'PolyForm' not in license_id:
                raise ValueError(f'Unexpected non-registry package {package}')
            continue
        name, version = package.split()[:2]
        folder = name + '-' + version[1:]
        source, = crates.glob('index.crates.io-*/' + folder)
        key = 'cargo/' + folder
        notices(name, source, dest / key)
        inventory[key] = dict(license=license_id, source=f'https://crates.io/api/v1/crates/{name}/{version[1:]}/download')
    lock = json.loads((web / 'package-lock.json').read_text())
    for path, info in lock['packages'].items():
        if not path or info.get('dev') or info.get('optional'):
            continue
        name = path.rsplit('node_modules/', 1)[1]
        source = (web / path).resolve(strict=True)
        if not source.is_relative_to(web.resolve()) or not re.fullmatch(r'[@a-zA-Z0-9._/-]+', name) or '..' in name:
            raise ValueError(f'Unexpected package {name}')
        current = json.loads((source / 'package.json').read_text())
        if current['version'] != info['version'] or current['name'] != name:
            raise ValueError(f'Wrong package for {name}')
        key = 'npm/' + name + '-' + info['version']
        notices(name, source, dest / key)
        inventory[key] = dict(license=info['license'], source=info['resolved'], integrity=info['integrity'])
    (dest / 'inventory.json').write_text(json.dumps(inventory, sort_keys=True, indent=2) + '\n')
    print(f'Collected {len(inventory)} server and web dependency notices')


def prepare(work):
    version, commit = (work / 'root/opt/lar/VERSION').read_text().split()
    if not re.fullmatch('[0-9a-f]{7,40}', commit) or not REVISION.startswith(commit):
        raise ValueError('Notice revision does not match the embedded release')
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp)
        subprocess.run(['git', 'init', '-q'], cwd=source, check=True)
        subprocess.run(['git', 'fetch', '--no-tags', '--depth=1',
                        'https://github.com/lucasromanomr/lar.os.git', REVISION], cwd=source, check=True)
        subprocess.run(['git', 'checkout', '-q', '--detach', REVISION], cwd=source, check=True)
        if json.loads((source / 'web/package.json').read_text())['version'] != version:
            raise ValueError('Notice version does not match embedded server')
        subprocess.run(['npm', 'ci', '--include=dev', '--omit=optional', '--ignore-scripts',
                        '--no-audit', '--no-fund'], cwd=source / 'web', check=True)
        collect(source, source / 'web', work / 'runtime-notices/laros')


if __name__ == '__main__':
    prepare(Path(sys.argv[1]))
