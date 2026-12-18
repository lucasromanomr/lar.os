"""Start the actual Linux guest on an isolated disposable disk, twice."""
from contextlib import contextmanager
from http.cookiejar import CookieJar
import json
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import build_opener, HTTPCookieProcessor, ProxyHandler, Request


@contextmanager
def server(work, temp):
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
    http = build_opener(ProxyHandler({}), HTTPCookieProcessor(CookieJar()))

    def api(path, data=None):
        payload = None if data is None else json.dumps(data).encode()
        request = Request(f'http://127.0.0.1:{port}/api/v1/{path}', payload, {'Content-Type': 'application/json'})
        with http.open(request, timeout=55) as result:
            return json.loads(result.read())

    log = temp / 'console'
    command = [
        'qemu-system-aarch64', '-no-reboot', '-nodefaults', '-display', 'none',
        '-machine', 'virt,accel=tcg', '-cpu', 'max', '-smp', '2', '-m', '1500',
        '-kernel', work / 'assets/kernel', '-initrd', work / 'assets/boot.cpio.gz',
        '-append', 'console=ttyAMA0 panic=1 loglevel=4',
        '-drive', 'if=none,file=guest.raw,format=raw,id=disk', '-device', 'virtio-blk-pci,drive=disk',
        '-netdev', f'user,id=lan,restrict=on,hostfwd=tcp:127.0.0.1:{port}-:3000',
        '-device', 'virtio-net-pci,netdev=lan,romfile=', '-serial', 'stdio', '-monitor', 'none',
        '-qmp', 'unix:ctrl.sock,server=on,wait=off',
    ]
    with log.open('wb') as output, subprocess.Popen(
        command, cwd=temp, stdin=subprocess.PIPE, stdout=output, stderr=subprocess.STDOUT,
    ) as vm:
        try:
            deadline = time.monotonic() + 240
            while vm.poll() is None and time.monotonic() < deadline:
                if b'LAR_ENGINE_READY' in log.read_bytes():
                    try:
                        api('auth/status')
                        break
                    except OSError:
                        pass
                time.sleep(1)
            else:
                raise RuntimeError('Guest did not start')
            yield api
            vm.stdin.write(b'shutdown\n')
            vm.stdin.flush()
            assert vm.wait(timeout=60) == 0 and b'Power down' in log.read_bytes()
        finally:
            if vm.poll() is None:
                vm.kill()


def verify(work, temp):
    disk = temp / 'guest.raw'
    shutil.copyfile(work / 'guest.img', disk)
    with disk.open('r+b') as file:
        file.truncate(12 << 30)
    account = dict(username='test-owner', password=secrets.token_urlsafe(24))
    for method in ['setup', 'login']:
        with server(work, temp) as api:
            api('auth/' + method, account)
            assert api('apps')['dockerAvailable']
            catalog = api('store/apps?source=laros.local')
            assert len(catalog) == 65
            plan = api('apps/plan?storeId=laros--memos')
            assert plan['supported'] and plan['webPort'] == 5230
            print(method, 'Docker available, 65 local apps and Memos installation plan verified', flush=True)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as folder:
        verify(Path(sys.argv[1]).resolve(), Path(folder))
