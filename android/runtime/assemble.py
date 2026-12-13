"""Stage an unmodified ARM64 emulator, its ELF dependency closure and legal notices."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
LOADER = "ld-linux-aarch64.so.1"


def inspect(path, soname, android=False):
    """Refuse the wrong architecture, ABI, dynamic name or load alignment."""
    info = subprocess.check_output(
        ["readelf", "-W", "-h", "-l", "-d", path],
        text=True, env={**os.environ, "LC_ALL": "C"},
    )
    for heading in (r"Class:\s+ELF64", r"Machine:\s+AArch64", r"Type:\s+DYN"):
        if not re.search(heading, info):
            raise ValueError(f"{path} lacks {heading}")
    loads = re.findall(r"^\s*LOAD\s+.*?\s+(0x[\da-f]+)$", info, re.M)
    if not loads or any(int(value, 16) < 16384 for value in loads):
        raise ValueError(f"Insufficient ELF alignment for 16 KiB pages in {path}")
    # A few Android libraries omit DT_SONAME. Keep their exact filenames so
    # the Android linker can find them through the private library directory.
    plain = android and soname and soname.endswith(".so") and "(SONAME)" not in info
    if soname and not plain and f"Library soname: [{soname}]" not in info:
        raise ValueError(f"Wrong SONAME in {path} (required {soname})")
    interpreter = "/system/bin/linker64" if android else f"/lib/{LOADER}"
    if not soname and f"program interpreter: {interpreter}]" not in info:
        raise ValueError(f"Unexpected QEMU interpreter in {path}")
    allowed = {"/data/data/com.termux/files/usr/lib", "/data/data/com.termux/files/usr/lib/pulseaudio"}
    for paths in re.findall(r"\((?:RUNPATH|RPATH)\).*?\[([^\]]*)\]", info):
        if not android or not set(paths.split(":")).issubset(allowed):
            raise ValueError(f"Unexpected library search path in {path}: {paths}")
    return set(re.findall(r"\(NEEDED\).*?\[([^\]]+)\]", info))


def local_file(root, path):
    """Keep even symlinked files inside the extracted package tree."""
    file = path.resolve(strict=True)
    if not file.is_relative_to(root) or not file.is_file():
        raise ValueError(f"Invalid package file {path}")
    return file


def dependencies(root, android=False):
    """Resolve only DT_NEEDED libraries from the pinned ARM64 tree."""
    prefix = root / ("data/data/com.termux/files/usr" if android else "usr")
    lib = prefix / ("lib" if android else "lib/aarch64-linux-gnu")
    app = local_file(root, prefix / "bin/qemu-system-aarch64")
    files = {"libqemu.so": app}
    system = {"libc.so", "libdl.so", "liblog.so", "libm.so", "libandroid.so", "libOpenSLES.so", "libaaudio.so"} if android else set()
    pending = inspect(app, None, android) - system
    seen = set(system)
    while pending:
        name = pending.pop()
        if (android or name != LOADER) and not re.fullmatch(r"lib[\w.+-]+\.so(?:\.[\w.]+)?", name):
            raise ValueError(f"Unexpected dependency name {name}")
        path = lib / name
        if android and name.startswith("libpulsecommon-") and not path.is_file():
            path = lib / "pulseaudio" / name
        library = local_file(root, path)
        seen.add(name)
        pending |= inspect(library, name, android) - seen
        output = "libloader.so" if name == LOADER else f"libdep_{name}.so"
        if android and name.endswith(".so"):
            output = name
        if output in files or (android and output == "libloader.so"):
            raise ValueError(f"Duplicate runtime filename {output}")
        files[output] = library
    if not android and LOADER not in seen:
        raise ValueError("Missing GNU dynamic linker")
    if not any(name == "libslirp.so" or name.startswith("libslirp.so.") for name in seen):
        raise ValueError("User-mode networking library missing")
    return files


def notices(root, out):
    """Include original package copyright files and referenced license texts."""
    docs = out / "copyright"
    docs.mkdir(parents=True, exist_ok=True)
    for name in json.loads((HERE / "packages.json").read_text()):
        path = local_file(root, root / "usr/share/doc" / name / "copyright")
        shutil.copyfile(path, docs / f"{name}.txt")
    licenses = out / "common-licenses"
    licenses.mkdir(exist_ok=True)
    for path in (root / "usr/share/common-licenses").iterdir():
        shutil.copyfile(local_file(root, path), licenses / path.name)
    for name in ("packages.json", "sources.sha256", "README.md"):
        shutil.copyfile(HERE / name, out / name)


def stage(work, files):
    """Stage the exact measured ELF files for Android extraction."""
    out = work / "runtime/lib/arm64-v8a"
    out.mkdir(parents=True, exist_ok=True)
    for path in out.iterdir():
        if path.name not in files or path.is_symlink() or not path.is_file():
            raise ValueError(f"Unexpected staged file {path}, use a clean directory")
    checksums = []
    for name, src in sorted(files.items()):
        dest = out / name
        shutil.copyfile(src, dest)
        dest.chmod(0o755)
        checksums.append(f"{hashlib.sha256(dest.read_bytes()).hexdigest()}  {name}\n")
    notice_dir = work / "runtime-notices"
    notice_dir.mkdir(exist_ok=True)
    (notice_dir / "runtime.sha256").write_text("".join(checksums))
    print(f"Staged {len(files)} ARM64 ELF files in {out}")


if __name__ == "__main__":
    work = Path(sys.argv[1])
    root = (work / "runtime-root").resolve(strict=True)
    stage(work, dependencies(root))
    notices(root, work / "runtime-notices")
