#!/usr/bin/env python3
"""Follow a background app through HTTP, Docker and the notification center."""

import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile

from integration_server import Server, poll
from protected_update import exercise_protection


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True, timeout=30).strip()


def finished(server, ticket):
    def result():
        jobs = server.api("/api/v1/apps/jobs")
        return next((job for job in jobs if job["id"] == ticket["jobId"] and
                     job["phase"] in ("done", "failed")), None)

    job = poll(result, "background job")
    assert job["phase"] == "done", job


def check_selection(server):
    """Plan every packaged app through HTTP while the community catalog is offline."""
    selection = server.api("/api/v1/store/apps?source=laros.local")
    home = server.api("/api/v1/store")
    assert home["fetchedAt"] is None and selection, home
    featured = {"laros--" + key for key in ("omni", "memos", "gitea", "kuma", "excalidraw")}
    snapshot = Path(__file__).resolve().parents[1] / "web/src/apps/store/directory.json"
    projects = {"laros--" + entry["key"] for entry in json.loads(snapshot.read_text())["apps"]}
    assert {app["id"] for app in home["featured"]} == featured
    assert len(projects) == 60 and {app["id"] for app in selection} == featured | projects
    rows = [
        "### Bundled Store recipes",
        "Each plan passed in this run. The dates below come from recorded image checks.",
        "",
        "| App | Version | Platform | Manifest reviewed | Installed | Restored |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for app in selection:
        plan = server.api("/api/v1/apps/plan?storeId=" + app["id"])
        assert plan["supported"] and plan["permissions"]["elevated"] == (app["id"] == "laros--wgeasy"), app["id"]
        assert "LAROS_RANDOM_" not in json.dumps(plan), app["id"]
        assert plan["webPort"] == app["webPort"] and plan["notes"], plan
        detail = server.api("/api/v1/store/apps/" + app["id"])
        assert app["thumbnail"] and detail["screenshots"] and detail["description"], app["id"]
        proof = detail.get("verification")
        if proof is None:
            assert app["id"] in projects
            rows.append(f"| {app['id']} | {detail['version']} | Both | Unrecorded | Untested | Untested |")
            continue
        assert {p["arch"] for p in proof["platforms"]} == {"amd64", "arm64"}
        for platform in proof["platforms"]:
            cells = [app["id"], detail["version"], platform["arch"], proof["checked"],
                     platform["installed"] or "Untested", platform["restored"] or "Untested"]
            assert all(re.fullmatch(r"[a-zA-Z0-9._+-]+", cell) for cell in cells)
            rows.append("| " + " | ".join(cells) + " |")
    summary = os.getenv("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as output:
            print(*rows, sep="\n", file=output)
    print(f"Verified {len(selection)} offline store recipes and their Docker plans")


def exercise(server, app, compose):
    server.setup("app-owner", secrets.token_urlsafe(24))
    check_selection(server)
    route = f"/api/v1/apps/{app}"
    ticket = server.api("/api/v1/apps/custom", "POST", {"id": app, "name": "Web demo", "compose": compose})
    finished(server, ticket)
    assert docker("inspect", "-f", "{{.State.Running}}", app) == "true"

    for tag in (app, "alpine"):
        tags = [{"service": "web", "tag": tag}] if tag == app else []
        saved = server.api(route + "/settings", "PATCH", {"imageTags": tags})
        finished(server, saved["job"])
        assert server.api(route + "/settings")["imageTags"] == tags
        image = docker("inspect", "-f", "{{.Config.Image}}", app)
        assert image.endswith(f"nginx:{tag}"), image

    finished(server, server.api(route + "?deleteData=true", "DELETE"))
    # No browser or event stream subscribed during the jobs.
    def history():
        entries = server.api("/api/v1/notifications?limit=50")["items"]
        return [item for item in entries if item["code"].startswith("app_job_")]

    poll(lambda: len(history()) >= 4, "four notification entries")
    items = history()
    assert sorted(item["code"] for item in items) == [
        "app_job_installed", "app_job_reconfigured", "app_job_reconfigured", "app_job_removed",
    ], items
    assert all(item["category"] == "apps" and not item["read"]
               and item["params"] == {"app": "Web demo", "app_id": app} for item in items), items
    server.request("/api/v1/notifications/read", "POST")
    assert all(item["read"] for item in history())


def main():
    app = "activity-" + secrets.token_hex(6)
    image = f"docker.io/library/nginx:{app}"
    compose = f"services:\n  web:\n    image: docker.io/library/nginx:alpine\n    container_name: {app}\n"
    with tempfile.TemporaryDirectory(prefix="lar-activity-") as directory:
        directory = Path(directory)
        file = directory / "compose.yml"
        file.write_text(compose)
        try:
            docker("tag", "docker.io/library/nginx:alpine", image)
            server = Server(Path(sys.argv[1]).resolve(), directory / "trial")
            # Only this Docker fixture needs a live daemon. Other trials keep the disabled socket.
            server.env["DOCKER_HOST"] = os.environ.get("DOCKER_HOST", "unix:///var/run/docker.sock")
            with server.started():
                exercise(server, app, compose)
                exercise_protection(server, app, finished, docker)
        finally:
            subprocess.run(["docker", "compose", "-f", str(file), "-p", f"lar-{app}", "down", "-v"],
                           check=False, timeout=45, capture_output=True)
            subprocess.run(["docker", "image", "rm", image], check=False, timeout=30, capture_output=True)
    print("Verified app install, service tag, reset, removal and four unread notifications over HTTP")


if __name__ == "__main__":
    main()
