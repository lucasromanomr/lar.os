"""Drop one unused dependency from a known GLib build before Android packaging."""
import hashlib
from pathlib import Path
import subprocess
import sys

from assemble import dependencies

GLIB = 'libdep_libglib-2.0.so.0.so'
SUPPORT = 'libandroid-support.so'


def symbols(path, option):
    lines = subprocess.check_output(['nm', '-D', option, path], text=True).splitlines()
    names = {line.split()[-1].split('@')[0] for line in lines if line.strip()}
    if not names:
        raise ValueError(f'No symbols found in {path}')
    return names


def trim(root):
    files = dependencies(root, android=True)
    for name, digest in {
        GLIB: 'ea762273b7ff7fc2a824a73e33cf06507f891ab4e513ab52be28cbb580838b3c',
        SUPPORT: '739cf829511d71dafd6c67fdbb70f3f0c6048642ea2e1967790ee961fde14430',
    }.items():
        if hashlib.sha256(files[name].read_bytes()).hexdigest() != digest:
            raise ValueError(f'Unexpected input for {name}')
    exports = symbols(files[SUPPORT], '--defined-only')
    if exports & symbols(files[GLIB], '--undefined-only'):
        raise ValueError('GLib requires symbols from Android support')
    subprocess.run(['patchelf', '--remove-needed', SUPPORT, files[GLIB]], check=True)
    if set(dependencies(root, android=True)) != set(files) - {SUPPORT}:
        raise ValueError('Unexpected dependency change')


if __name__ == '__main__':
    trim(Path(sys.argv[1]).resolve(strict=True))
