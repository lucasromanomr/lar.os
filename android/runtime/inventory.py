"""Match the libraries actually shipped to authenticated binary archives."""
import hashlib
import json
import re
import subprocess


def owners(archives, relative):
    owners = {}
    for package in sorted(archives.glob("*.deb")):
        fields = subprocess.check_output([
            "dpkg-deb", "--show", "--showformat", "${Package}\\t${Version}", package
        ], text=True)
        name, version = fields.split("\t")
        with subprocess.Popen(["dpkg-deb", "--fsys-tarfile", package], stdout=subprocess.PIPE) as proc:
            listing = subprocess.check_output(["tar", "-tf", "-"], stdin=proc.stdout, text=True)
            if proc.wait() != 0:
                raise ValueError(f"Could not read {package.name}")
        for member in listing.splitlines():
            path = member.removeprefix("./")
            if path in relative:
                if path in owners:
                    raise ValueError(f"Ambiguous package ownership for {path}")
                owners[path] = {
                    "package": name,
                    "version": version,
                    "archive": hashlib.sha256(package.read_bytes()).hexdigest(),
                }
    return owners


def inventory(work, root, files):
    relative = {str(file.relative_to(root)) for file in files.values()}
    packages = owners(work / "termux/archives", relative)
    report = []
    for name, file in sorted(files.items()):
        path = str(file.relative_to(root))
        dynamic = subprocess.check_output(["readelf", "-W", "-d", file], text=True)
        entry = {
            **packages[path], "file": name,
            "sha256": hashlib.sha256(file.read_bytes()).hexdigest(),
            "needed": sorted(re.findall(r"\(NEEDED\).*?\[([^\]]+)\]", dynamic)),
        }
        print("Runtime ELF", json.dumps(entry))
        report.append(entry)
    (work / "runtime-notices/inventory.json").write_text(json.dumps(report, indent=2) + "\n")
