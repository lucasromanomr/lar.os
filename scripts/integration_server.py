"""An isolated LarOS trial with a local HTTP client for integration checks."""

from contextlib import contextmanager
from http.cookiejar import CookieJar
import json
import os
from pathlib import Path
import socket
import subprocess
import time
from urllib.error import HTTPError
from urllib.request import HTTPCookieProcessor, ProxyHandler, Request, build_opener


def poll(action, description, seconds=55):
    """Wait for a truthy result from a bounded loopback operation."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = action()
        if result:
            return result
        time.sleep(0.2)
    raise AssertionError(f"timed out waiting for {description}")


class Server:
    """Runs one LarOS process with test storage and a cookie-keeping client."""

    def __init__(self, binary, directory, web=None):
        if os.geteuid() == 0:
            raise ValueError("run the integration test as a regular user")
        self.binary = Path(binary).resolve()
        self.directory = Path(directory).resolve()
        self.directory.mkdir()
        self.files = self.directory / "files"
        self.files.mkdir()
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        self.url = f"http://127.0.0.1:{port}"
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("LAR_")}
        self.env.update(
            LAR_ADDR=f"127.0.0.1:{port}",
            LAR_TRIAL="1",
            LAR_DATA_DIR=str(self.directory / "data"),
            LAR_FILES_ROOT=str(self.files),
            LAR_WEB_DIR=str(Path(web).resolve() if web else self.directory / "web"),
            LAR_VMS_DIR=str(self.directory / "vms"),
            LAR_SAMBA_CONF=str(self.directory / "smb.conf"),
            LAR_LEGACY_ENV=str(self.directory / "legacy.env"),
            LAR_UPDATE_REPO="",
            LAR_STORE_URL="http://127.0.0.1:1/disabled",
            DOCKER_HOST=f"unix://{self.directory}/disabled-docker.sock",
            RUST_LOG="info",
        )

    def request(self, path, method="GET", body=None, *, headers=None, timeout=10):
        headers = dict(headers or {})
        payload = body
        if body is not None and not isinstance(body, bytes):
            payload = json.dumps(body).encode()
            headers.setdefault("Content-Type", "application/json")
        request = Request(self.url + path, data=payload, method=method, headers=headers)
        try:
            with self.http.open(request, timeout=timeout) as response:
                return response.read()
        except HTTPError as error:
            detail = error.read().decode(errors="replace")
            raise AssertionError(f"{method} {path}: {error.code} {detail}") from error

    def api(self, path, method="GET", body=None, *, headers=None):
        return json.loads(self.request(path, method, body, headers=headers))

    def setup(self, username, password):
        assert self.api("/api/v1/auth/status")["setupRequired"]
        self.api("/api/v1/auth/setup", "POST", {"username": username, "password": password})

    @contextmanager
    def started(self):
        self.http = build_opener(ProxyHandler({}), HTTPCookieProcessor(CookieJar()))
        log = self.directory / "server.log"
        with log.open("wb") as output:
            process = subprocess.Popen(
                [self.binary], cwd=self.directory, env=self.env, stdout=output,
                stderr=subprocess.STDOUT, umask=0o077,
            )

            def serving():
                if process.poll() is not None:
                    raise AssertionError(f"LarOS trial server exited with {process.returncode}")
                try:
                    return self.request("/api/health") == b"ok"
                except OSError:
                    return False

            try:
                try:
                    poll(serving, "the trial server", seconds=30)
                except AssertionError as error:
                    tail = log.read_text(encoding="utf-8", errors="replace")[-3500:]
                    raise AssertionError(f"{error}\n{tail}") from error
                yield
            finally:
                if process.poll() is None:
                    process.terminate()
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
