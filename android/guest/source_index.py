"""Extend the verified binary inventory with Debian source and Built-Using records."""
import hashlib
import json
import lzma
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
INDEX = {
    "Packages.xz": "5b9a010e6730e4019e90fcb81c92ad59f061955890d691b7d111637d3f8d3dab",
    "Sources.xz": "b449439c113900c8607c1005f7a1ec0704d0f3b7376ba312b2150c79e4e4e06c",
}


def records(file, expected):
    return authenticated_records(file, INDEX[expected])


def authenticated_records(file, checksum):
    if hashlib.sha256(file.read_bytes()).hexdigest() != checksum:
        raise ValueError(f"Wrong index for {expected}")
    with lzma.open(file, 'rt') as stream:
        record = {}
        for line in stream:
            if line == '\n':
                yield record
                record = {}
            elif line.startswith(' '):
                record[key] += '\n' + line.strip()
            else:
                key, _, value = line.partition(':')
                record[key] = value.strip()
        if record:
            yield record


def inventory(packages, sources):
    wanted = json.loads((HERE / 'packages.json').read_text())
    requested = {}
    for binary in records(packages, 'Packages.xz'):
        name = binary['Package']
        if name not in wanted:
            continue
        if [binary['Filename'], binary['SHA256']] != wanted.pop(name):
            raise ValueError(f"Binary mismatch for {name}")
        raw = binary.get('Source', name).split()
        key = raw[0], raw[1].strip('()') if len(raw) > 1 else binary['Version']
        requested.setdefault(key, []).append((name, 'Source'))
        for field in ('Built-Using', 'Static-Built-Using'):
            for ref in binary.get(field, '').split(','):
                if not ref.strip():
                    continue
                match = re.fullmatch(r'([a-z0-9.+-]+) \(= ([^()]+)\)', ref.strip())
                if not match:
                    raise ValueError(f"Unexpected {field} value {ref}")
                requested.setdefault(match.groups(), []).append((name, field))
    if wanted:
        raise ValueError(f"Missing binary records {list(wanted)}")
    files = {}
    for source in records(sources, 'Sources.xz'):
        key = source['Package'], source['Version']
        if key not in requested:
            continue
        requested.pop(key)
        for line in source['Checksums-Sha256'].splitlines():
            if line.strip():
                checksum, _, filename = line.split()
                path = f"{source['Directory']}/{filename}"
                if files.setdefault(path, checksum) != checksum:
                    raise ValueError(f"Conflicting source hashes for {path}")
    checksum_list = ''.join(f"{files[path]}  {path}\n" for path in sorted(files))
    gaps = [dict(source=n, version=v, required_by=requested[n, v]) for n, v in sorted(requested)]
    return checksum_list, json.dumps(gaps, indent=2) + '\n'


if __name__ == '__main__':
    hashes, gaps = inventory(Path(sys.argv[1]), Path(sys.argv[2]))
    (HERE / 'sources.sha256').write_text(hashes)
    (HERE / 'historical-sources.json').write_text(gaps)
