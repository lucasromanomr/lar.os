"""Stage an Android-native, APT-authenticated QEMU as an independent child process."""

from pathlib import Path
import shutil
import sys

from inventory import inventory
from assemble import dependencies, local_file, stage, HERE


def assemble(work):
    repo = work / "termux"
    root = (repo / "unpacked").resolve(strict=True)
    files = dependencies(root, android=True)
    stage(work, files)
    inventory(work, root, files)
    notices = work / "runtime-notices"
    shutil.copyfile(repo / "packages.sha256", notices / "packages.sha256")
    shutil.copyfile(HERE / "termux-keys.sha256", notices / "termux-keys.sha256")
    shutil.copyfile(HERE / "README.md", notices / "README.md")
    licenses = root / "data/data/com.termux/files/usr/share/doc"
    for path in (licenses.parent / "LICENSES").glob("*.txt"):
        shutil.copyfile(local_file(root, path), notices / f"license-{path.name}")
    for path in licenses.glob("*/copyright"):
        shutil.copyfile(local_file(root, path), notices / f"{path.parent.name}.txt")
    for path in licenses.glob("*/LICENSE*"):
        if path.is_file():
            shutil.copyfile(local_file(root, path), notices / f"{path.parent.name}-{path.name}")


if __name__ == "__main__":
    assemble(Path(sys.argv[1]))
