"""Make the guest notices readable without having to boot the Linux VM."""
import json
from pathlib import Path
import shutil
import sys


def collect(work):
    source = Path(__file__).resolve().parent
    root = (work / 'root').resolve(strict=True)
    dest = work / 'assets/guest-notices'
    dest.mkdir(parents=True, exist_ok=True)
    for name in ('packages.json', 'sources.sha256', 'historical-sources.json', 'historical.sha256'):
        shutil.copyfile(source / name, dest / name)

    def copy(path, name):
        original = path.resolve(strict=True)
        if not original.is_relative_to(root) or not original.is_file() or not original.stat().st_size:
            raise ValueError(f'Invalid notice at {path}')
        target = dest / name
        target.parent.mkdir(exist_ok=True)
        shutil.copyfile(original, target)

    share = root / 'usr/share'
    for package in json.loads((source / 'packages.json').read_text()):
        copy(share / 'doc' / package / 'copyright', f'copyright/{package}.txt')
    for path in (share / 'common-licenses').iterdir():
        copy(path, f'common-licenses/{path.name}')
    for name in ('LICENSE.md', 'LICENSING.md'):
        copy(root / 'opt/lar' / name, f'laros/{name}')


if __name__ == '__main__':
    collect(Path(sys.argv[1]))
