#!/usr/bin/env python3
"""Refresh the editorial directory from official releases. Never change install recipes."""

from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import subprocess


SNAPSHOT = Path(__file__).resolve().parents[1] / "web/src/apps/store/directory.json"
PREVIEW = re.compile(r"(?:^|[.\s_/-]|(?<=\d))(?:alpha|beta|rc|preview|nightly|dev|canary|pre|snapshot|unstable|experimental)(?:$|[.\s_/-]|\d)", re.I)


def stable(release):
    """Some maintainers mark a beta as latest without the prerelease flag."""
    return (not release["draft"] and not release["prerelease"] and release["published_at"]
            and not PREVIEW.search(f'{release["tag_name"]} {release.get("name") or ""}'))


def fetch(path):
    return json.loads(subprocess.check_output(["gh", "api", path], timeout=40))


def review(entry):
    repo = entry["repo"]
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo, re.ASCII):
        raise ValueError(f"Invalid project {repo}")
    endpoint = f"repos/{repo}/releases"
    release = fetch(endpoint + "/latest")
    if not stable(release):
        candidates = [item for item in fetch(endpoint + "?per_page=50") if stable(item)]
        if not candidates:
            raise ValueError(f"No stable release found for {repo}")
        release = max(candidates, key=lambda item: item["published_at"])
    return {**entry, "tag": release["tag_name"], "released": release["published_at"][:10]}


def main():
    data = json.loads(SNAPSHOT.read_text(encoding="utf-8"))
    with ThreadPoolExecutor(max_workers=4) as pool:
        entries = list(pool.map(review, data["apps"]))
    # Only replace the snapshot when all lookups succeeded.
    checked = datetime.now(timezone.utc).date().isoformat()
    rows = [json.dumps(item, ensure_ascii=False) for item in entries]
    snapshot = '{"checked": "' + checked + '", "apps": [\n  ' + ',\n  '.join(rows) + '\n]}\n'
    temp = SNAPSHOT.with_suffix(".tmp")
    temp.write_text(snapshot, encoding="utf-8")
    temp.replace(SNAPSHOT)
    print(f"Checked {len(entries)} projects on {checked}. Review release tags before publishing.")


if __name__ == "__main__":
    main()
