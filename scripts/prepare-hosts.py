#!/usr/bin/env python3
"""Pin a disposable host build checkout to both verified Linux release packages."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile


def replace(source, pattern, value, count=1):
    result, changed = re.subn(pattern, lambda _: value, source)
    if changed != count:
        raise ValueError(f'Expected {count} matches of {pattern}, found {changed}')
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('host', choices=('windows', 'android'))
    parser.add_argument('packages', type=Path)
    args = parser.parse_args()
    version = json.loads(Path('web/package.json').read_text())['version']
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Expected a stable release')
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    hashes = {}
    for arch in ('aarch64', 'x86_64'):
        name = f'lar-{version}-{arch}'
        archive = args.packages / f'{name}.tar.gz'
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        if Path(str(archive) + '.sha256').read_text().split() != [digest, archive.name]:
            raise ValueError(f'Invalid checksum for {archive}')
        with tarfile.open(archive, 'r:gz') as package:
            label, commit = package.extractfile(f'{name}/VERSION').read(128).decode().split()
        if label != version or not re.fullmatch('[a-f0-9]{7,40}', commit) or not revision.startswith(commit):
            raise ValueError(f'Wrong release revision in {archive}')
        hashes[arch] = digest
    semver = r'\d+\.\d+\.\d+'
    if args.host == 'windows':
        shell = Path('windows/start.sh')
        code = replace(shell.read_text(), r'(?:(?<=lar-)|(?<=/v))' + semver, version, 3)
        for arch, digest in hashes.items():
            code = replace(code, f'arch={arch}; digest=[a-f0-9]{{64}}', f'arch={arch}; digest={digest}')
        launcher = Path('windows/Launcher.cs')
        ui = replace(launcher.read_text(), 'AssemblyVersion\\("' + semver + r'\.\d+"', f'AssemblyVersion("{version}.0"')
        ui = replace(ui, r'AssemblyInformationalVersion\("[^"]+"', f'AssemblyInformationalVersion("{version}"')
        outputs = {shell: code, launcher: ui}
    else:
        shell = Path('android/guest/build.sh')
        code = replace(shell.read_text(), r'(?:(?<=lar-)|(?<=/v))' + semver, version, 2)
        code = replace(code, '[a-f0-9]{64}', hashes['aarch64'])
        notices = Path('android/guest/lar_notices.py')
        metadata = replace(notices.read_text(), "REVISION = '[a-f0-9]{40}'", f"REVISION = '{revision}'")
        package = Path('android/package.sh')
        major, minor, patch = map(int, version.split('.'))
        if minor >= 1000 or patch >= 1000:
            raise ValueError('Version exceeds Android field width')
        number = major * 1000000 + minor * 1000 + patch
        manifest = replace(package.read_text(), r'--version-code \d+ --version-name \S+',
                           f'--version-code {number} --version-name {version}-test')
        outputs = {shell: code, notices: metadata, package: manifest}
    for path, value in outputs.items():
        path.write_text(value)
    print(f'Using {version} at {revision} for {args.host}')


if __name__ == '__main__':
    main()
