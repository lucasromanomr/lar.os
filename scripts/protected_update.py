"""Exercise a protected tag change against a disposable app on the test daemon."""

import secrets

from integration_server import poll


def exercise_protection(server, app, finished, docker):
    """The activity test just removed this app, so its project and image tag are reusable."""
    if not server.api("/api/v1/backups")["available"]:
        print("Skipping protected update because restic is unavailable in this Docker run")
        return
    # A local alias can have the same image id as the original, and some Docker
    # stores cannot report its registry digest. Exercise two published builds.
    docker("pull", "docker.io/library/nginx:stable-alpine")
    route = f"/api/v1/apps/{app}"
    policy = route + "/protection"
    data = server.files / "AppData" / app
    data.mkdir(parents=True, exist_ok=True)
    document = data / "proof.txt"
    document.write_text("one")
    compose = (
        "services:\n  web:\n    image: docker.io/library/nginx:alpine\n"
        f"    container_name: {app}\n    volumes:\n      - {data}:/usr/share/nginx/html\n"
    )
    ticket = server.api("/api/v1/apps/custom", "POST", {
        "id": app, "name": "Protection test", "compose": compose,
    })
    finished(server, ticket)
    original = docker("inspect", "-f", "{{.Image}}", app)
    root = server.files / "Copies"
    root.mkdir()
    plan = server.api("/api/v1/backups/plans", "POST", {
        "folder": root.name, "password": secrets.token_hex(20),
        "settings": {
            "name": "Protect", "system": False, "allApps": False, "apps": [app], "folders": [],
            "stopApps": True, "restoreTest": False,
            "retention": {"last": 3, "daily": 7, "weekly": 4, "monthly": 6},
            "schedule": {"enabled": False, "repeat": "daily", "time": "03:30"},
        },
    })["plan"]["id"]
    server.request(policy, "PUT", {"required": True, "planId": plan})
    tags = [{"service": "web", "tag": "stable-alpine"}]

    def change():
        return server.api(route + "/settings", "PATCH", {"imageTags": tags})["job"]

    # Missing backup destination must leave both the saved tag and the running app alone.
    absent = root.with_name("Unavailable")
    root.rename(absent)
    try:
        job = change()
        poll(lambda: next((j for j in server.api("/api/v1/apps/jobs")
                           if j["id"] == job["jobId"] and j["phase"] == "failed"), None),
             "protected change blocked by the missing backup destination")
        assert server.api(route + "/settings")["imageTags"] == []
        assert docker("inspect", "-f", "{{.State.Running}}", app) == "true"
        assert not server.api(policy)["points"]
    finally:
        absent.rename(root)
    finished(server, change())
    assert server.api(route + "/settings")["imageTags"] == tags
    updated = docker("inspect", "-f", "{{.Image}}", app)
    expected = docker("image", "inspect", "-f", "{{.Id}}", "nginx:stable-alpine")
    assert updated == expected and updated != original
    assert docker("image", "inspect", "-f", "{{len .RepoDigests}}", updated) != "0"
    proof = server.api(policy)
    point, = proof["points"]
    assert point["planId"] == plan and proof["canRestoreLatest"]
    document.write_text("two")
    assert docker("exec", app, "cat", "/usr/share/nginx/html/proof.txt") == "two"
    finished(server, server.api(policy + "/recover", "POST", {
        "confirmed": True, "planId": plan, "snapshot": point["snapshot"],
    }))
    assert document.read_text() == "one"
    assert any(path.read_text() == "two" for path in data.parent.rglob("proof.txt"))
    assert docker("inspect", "-f", "{{.Image}}", app) == original
    assert docker("exec", app, "cat", "/usr/share/nginx/html/proof.txt") == "one"
    assert server.api(route + "/settings")["imageTags"] == []
    print("Verified failed backup protection, image recovery and both document versions")
