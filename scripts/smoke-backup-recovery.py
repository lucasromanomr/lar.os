#!/usr/bin/env python3
"""Exercise backup and recovery with restic and two isolated LarOS trials."""

import argparse
from contextlib import contextmanager
import io
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tarfile
import tempfile
from urllib.parse import urlencode

from integration_server import Server, poll


BACKUPS = "/api/v1/backups"
RECOVERY = BACKUPS + "/recovery/snapshots"


def backup(source, password, full=False):
    assert source.api(BACKUPS)["available"], "install restic on LarOS's system PATH"
    plan = source.api(BACKUPS + "/plans", "POST", {
        "folder": "Full[1]" if full else "Copies", "password": password,
        "settings": {
            **({"profile": "full"} if full else {}),
            "name": "Full smoke" if full else "Recovery smoke", "system": True, "allApps": full, "apps": [],
            "folders": [] if full else ["Sample"], "stopApps": True, "restoreTest": False,
            "retention": {"last": 3, "daily": 7, "weekly": 4, "monthly": 6},
            "schedule": {"enabled": False, "repeat": "daily", "time": "03:30"},
        },
    })["plan"]["id"]
    source.api(f"{BACKUPS}/plans/{plan}/run", "POST")

    def completed():
        current = next(p for p in source.api(BACKUPS)["plans"] if p["id"] == plan)["lastRun"]
        if current and current["state"] in ("failed", "interrupted"):
            raise AssertionError(f"backup failed: {current}")
        return current and current["state"] == "done"

    poll(completed, "the system and folder backup")
    return plan


def verify_download(source, plan, scratch, proof, password):
    snapshots = f"{BACKUPS}/plans/{plan}/snapshots"
    folder = next(s for s in source.api(snapshots) if s["subject"]["kind"] == "folder")
    archive = source.request(f"{snapshots}/{folder['id']}/download", timeout=60)
    assert proof.read_bytes() not in archive and password.encode() not in archive
    destination = scratch / "export"
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(destination, filter="data")
    env = {k: v for k, v in os.environ.items() if not k.startswith("RESTIC_")}
    env["RESTIC_PASSWORD"] = password
    restic = ["restic", "--no-cache", "--repo", destination / "repository"]
    copies = subprocess.check_output([*restic, "snapshots", "--json"], env=env, timeout=40)
    assert len(json.loads(copies)) == 1
    restored = subprocess.check_output([*restic, "dump", "latest", proof], env=env, timeout=40)
    assert restored == proof.read_bytes()
    print("Downloaded one encrypted snapshot and restored its file with the original password.", flush=True)


def verify_full(source, password, proof):
    # Keep the original plan around. Neither repository may occur in the Files snapshot.
    app = source.directory / "data" / "apps" / "example"
    for folder in [app, source.files / "AppData", source.files / "Volumes"]:
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "excluded.txt").write_bytes(b"should be excluded")
    plan = backup(source, password, full=True)
    snapshots = source.api(f"{BACKUPS}/plans/{plan}/snapshots")
    assert sorted(s["subject"]["kind"] for s in snapshots) == ["files", "system"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("RESTIC_")}
    env["RESTIC_PASSWORD"] = password
    paths = set()
    for snapshot in snapshots:
        listing = subprocess.check_output(
            ["restic", "--no-cache", "--repo", source.files / "Full[1]", "ls", "--json", snapshot["id"]],
            env=env, timeout=40,
        )
        paths.update(Path(row["path"]) for row in map(json.loads, listing.splitlines()) if "path" in row)
    assert proof in paths
    assert all(path.name != "excluded.txt" for path in paths)
    for repository in ["Copies", "Full[1]"]:
        assert all(not path.is_relative_to(source.files / repository) for path in paths)
    print("Full backup included local files and excluded app folders, Volumes and both repositories.", flush=True)


def restic_copy(repository, password, subject, path, *args):
    env = {k: v for k, v in os.environ.items() if not k.startswith("RESTIC_")}
    env["RESTIC_PASSWORD"] = password
    subprocess.run(
        ["restic", "--no-cache", "--repo", repository, "backup", "--tag", subject, *args, path],
        env=env, capture_output=True, check=True, timeout=40,
    )


@contextmanager
def without_repository_index(repository):
    """Keep snapshots listable but prevent Restic from looking up their trees."""
    index = repository / "index"
    moved = repository.parent / "held-index"
    index.rename(moved)
    index.mkdir()
    try:
        yield
    finally:
        index.rmdir()
        moved.rename(index)


def restore(target, credentials, snapshot, expected="done"):
    started = target.api(f"{RECOVERY}/{snapshot['id']}/restore", "POST", credentials)
    assert started["state"] == "running" and started["planId"] is None

    def completed():
        overview = target.api(BACKUPS)
        result = overview["restore"]
        if overview["busy"] or result["state"] == "running":
            return None
        assert result["snapshot"] == snapshot["id"]
        if result["state"] != expected:
            tail = (target.directory / "server.log").read_text(encoding="utf-8", errors="replace")[-3500:]
            raise AssertionError(f"unexpected recovery result: {result}\n{tail}")
        return result

    return poll(completed, f"{snapshot['subject']['name'] or 'settings'} recovery ({expected})")


def read_restored(target, result, original):
    relative = Path(result["folder"]) / original.relative_to("/")
    query = urlencode({"path": relative.as_posix()})
    return target.request(f"/api/v1/files/download?{query}")


def apply_settings(target, prepared):
    return subprocess.run(
        [target.binary, "recover", "settings", prepared],
        cwd=target.directory, env=target.env, capture_output=True, text=True, timeout=25,
    )


def smoke(binary, scratch):
    source = Server(binary, scratch / "source")
    target = Server(binary, scratch / "target")
    repository = source.files / "Copies"
    target_repository = target.files / "Copies"
    credentials = {"folder": "Copies", "password": secrets.token_urlsafe(24)}
    password = credentials["password"]
    source_user = "recovery-source"
    source_password = secrets.token_urlsafe(24)

    proof = source.files / "Sample" / "proof.txt"
    proof.parent.mkdir()
    proof.write_bytes(b"Ordinary folder backup")
    with source.started():
        source.setup(source_user, source_password)
        plan = backup(source, password)
        verify_download(source, plan, scratch, proof, password)
        verify_full(source, password, proof)

    same_minute = proof.parent / "Versions" / "draft.txt"
    same_minute.parent.mkdir()
    for clock, contents in [
        ("2025-12-10 20:53:10", b"Draft one"),
        ("2025-12-10 20:53:20", b"Draft two with a different length"),
    ]:
        same_minute.write_bytes(contents)
        restic_copy(repository, password, "lar-folder=Sample/Versions", same_minute.parent, "--time", clock)

    compose = source.directory / "app" / "compose.yaml"
    compose.parent.mkdir()
    compose.write_bytes(b"services:\n  web:\n    image: docker.io/library/nginx:alpine\n")
    restic_copy(repository, password, "lar-app=smoke-app", compose.parent)
    shutil.copytree(repository, target_repository)

    with target.started():
        target.setup("recovery-target", secrets.token_urlsafe(24))
        snapshots = target.api(RECOVERY, "POST", credentials)
        folder = next(s for s in snapshots if s["subject"] == {"kind": "folder", "name": "Sample"})
        app = next(s for s in snapshots if s["subject"]["kind"] == "app")
        system = next(s for s in snapshots if s["subject"]["kind"] == "system")
        versions = [s for s in snapshots if s["subject"] == {"kind": "folder", "name": "Sample/Versions"}]
        assert len(versions) == 2 and versions[0]["time"][:16] == versions[1]["time"][:16]

        # A missing index fails promptly even with Restic versions that retry missing packs.
        with without_repository_index(target_repository):
            failed = restore(target, credentials, folder, expected="failed")
            assert not (target.files / failed["folder"]).exists(), "failed restore published a folder"
            assert not list((target.files / "Restored").iterdir()), "failed restore left staging behind"
        retried = restore(target, credentials, folder)
        assert retried["folder"] == failed["folder"]
        assert read_restored(target, retried, proof) == b"Ordinary folder backup"
        assert read_restored(target, restore(target, credentials, app), compose) == compose.read_bytes()

        latest, earlier = [restore(target, credentials, copy) for copy in versions]
        assert latest["folder"] != earlier["folder"]
        assert read_restored(target, latest, same_minute) == b"Draft two with a different length"
        assert read_restored(target, earlier, same_minute) == b"Draft one"
        print("Failed restore retried, app and folder accessible in Files, same-minute versions recovered.", flush=True)

        prepared = Path(restore(target, credentials, system)["settingsFile"])
        assert prepared.is_file() and prepared.stat().st_mode & 0o777 == 0o600
        assert not prepared.is_relative_to(target.files)
        assert target.api(BACKUPS)["plans"] == [], "recovery unexpectedly registered a plan"
        live = apply_settings(target, prepared)
        assert live.returncode != 0, "settings recovery was allowed with the target running"

    result = apply_settings(target, prepared)
    assert result.returncode == 0, result.stderr
    with target.started():
        target.api("/api/v1/auth/login", "POST", {"username": source_user, "password": source_password})
        assert target.api("/api/v1/auth/status")["user"]["username"] == source_user
        assert read_restored(target, retried, proof) == proof.read_bytes()
    print("Applied settings offline and signed in with the recovered owner on the fresh server.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to a built lar executable")
    args = parser.parse_args()
    if shutil.which("restic") is None:
        parser.error("restic is required")
    with tempfile.TemporaryDirectory(prefix="laros-recovery-smoke-") as directory:
        smoke(args.binary.resolve(), Path(directory))


if __name__ == "__main__":
    main()
