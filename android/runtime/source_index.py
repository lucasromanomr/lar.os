"""Map the real ELF inventory to pinned sources. Never execute package metadata."""
import json
from pathlib import Path
import shutil
import sys


def sources(entries, known, recipes):
    packages = {}
    for entry in entries:
        name = entry['package']
        info = known.get(name)
        if info is None or entry['version'] != info['version']:
            raise ValueError(f"Unreviewed source version for {name} {entry['version']}")
        recipe = (recipes / info['recipe'] / 'build.sh').read_text()
        for checksum in info['archives'].values():
            if checksum not in recipe:
                raise ValueError(f'Source checksum absent from pinned recipe for {name}')
        packages[name] = info
    if 'laros-qemu' not in packages:
        raise ValueError('Missing minimal ARM64 emulator')
    return dict(sorted(packages.items()))


def collect(work):
    dest = work / 'runtime-notices'
    recipes = work / 'recipes/packages'
    known = json.loads(Path(__file__).with_name('source-packages.json').read_text())
    selected = sources(json.loads((dest / 'inventory.json').read_text()), known, recipes)
    (dest / 'source-packages.json').write_text(json.dumps(selected, indent=2) + '\n')
    shutil.copyfile(recipes.parent / 'LICENSE.md', dest / 'recipes-license.md')
    shutil.copytree(recipes / 'laros-qemu', dest / 'laros-qemu')
    print(f'Pinned source references for {len(selected)} native packages')


if __name__ == '__main__':
    collect(Path(sys.argv[1]))
