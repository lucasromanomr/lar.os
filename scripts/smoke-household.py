"""Exercise admin, member and anonymous access through a single isolated trial."""

from base64 import urlsafe_b64encode
from contextlib import contextmanager
from copy import copy
from http.cookiejar import CookieJar
from pathlib import Path
from secrets import token_hex
import sys
from tempfile import TemporaryDirectory
from urllib.request import HTTPCookieProcessor, ProxyHandler, build_opener

from integration_server import Server


def visitor(server):
    other = copy(server)
    other.http = build_opener(ProxyHandler({}), HTTPCookieProcessor(CookieJar()))
    return other


@contextmanager
def denied(status):
    try:
        yield
    except AssertionError as exc:
        if getattr(exc.__cause__, "code", None) != status:
            raise
    else:
        raise AssertionError(f"expected HTTP {status}")


def membership(server):
    login = {"username": "ana", "password": token_hex(18)}
    user = server.api("/api/v1/users", "POST", {**login, "role": "member"})
    access = "/api/v1/app-access"
    groups = access + "/groups"
    usage = access + "/usage"
    group = server.api(groups, "POST", {
        "id": None, "name": "Home", "members": [user["id"]], "apps": ["photos"], "revision": 0,
    })
    saved = server.api(groups, "POST", {**group, "name": "Family"})
    assert saved["revision"] == group["revision"] + 1
    with denied(409):
        server.api(groups, "POST", group)
    assert server.api(groups) == [saved]
    assert server.api(f"{access}/users/{user['id']}")["apps"] == []
    server.request(f"{usage}/{user['id']}", "PUT", {"limitMib": 500})
    member = visitor(server)
    member.api("/api/v1/auth/login", "POST", login)
    mine = member.api(usage + "/mine")
    assert len(mine) == 1 and mine[0]["limitMib"] == 500 and mine[0]["user"] == user["id"]
    for path in [groups, usage, "/api/v1/file-requests"]:
        with denied(403):
            member.api(path)
    server.request(f"{groups}/{saved['id']}/{saved['revision']}", "DELETE")
    assert not server.api(groups)


def send_only(server):
    endpoint = "/api/public/file-requests"
    manage = "/api/v1/file-requests"
    guest = visitor(server)
    created = server.api(manage, "POST", {"lifetime": 300, "total": 64, "perFile": 32})
    token = created["urlPath"].split("#")[1]
    headers = {"X-Request-Token": token}
    assert set(guest.api(endpoint, headers=headers)) == {"expiresAt", "perFile"}
    upload = {**headers, "X-File-Name": urlsafe_b64encode(b"note.txt").decode().rstrip("="),
              "Content-Type": "application/octet-stream"}
    guest.request(endpoint, "POST", b"hello", headers=upload)
    row, = server.api(manage)
    assert row["used"] == 5 and row["received"] == 1
    assert token not in str(row)
    server.request(f"{manage}/{row['id']}", "DELETE")
    with denied(404):
        guest.request(endpoint, "POST", b"again", headers=upload)
    assert token not in (server.directory / "server.log").read_text()


with TemporaryDirectory() as tmp:
    trial = Server(sys.argv[1], Path(tmp) / "trial")
    with trial.started():
        trial.setup("owner", token_hex(18))
        membership(trial)
        send_only(trial)
    print("Group revisions, member usage and a revoked send-only request passed")
