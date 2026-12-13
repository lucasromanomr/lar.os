#!/usr/bin/env bash
# Embedded by the Windows host. Executed only in the dedicated WSL 2 guest.
set -euo pipefail
export LC_ALL=C DEBIAN_FRONTEND=noninteractive
umask 022
install_server() (
    local arch digest work
    case "$(uname -m)" in
        x86_64) arch=x86_64; digest=21400e97abc99313434ba208ab09fee8646fc38b827d6cc433f4d62b4701b952 ;;
        aarch64) arch=aarch64; digest=209c3bbb04de14127c0e5adbadc2bdd79ed2a6c9ee9078e88ec2a8f43bc54253 ;;
        *) exit 1 ;;
    esac
    work=$(mktemp -d /opt/lar-stage.XXXXXXXX)
    trap 'rm -r -- "$work"' EXIT
    curl -q --proto '=https' --proto-redir '=https' -fsSL --retry 3 --max-time 240 \
        "https://github.com/lucasromanomr/lar.os/releases/download/v0.3.4/lar-0.3.4-$arch.tar.gz" -o "$work/release.tgz"
    echo "$digest  $work/release.tgz" | sha256sum -c -
    tar -xzf "$work/release.tgz" -C "$work"
    test ! -e /opt/lar
    mv -T "$work/lar-0.3.4-$arch" /opt/lar
)

main() {
    echo "Guest init: $(cat /proc/1/comm) / $(uname -m) / $(uname -r)"
    [[ $EUID == 0 && $(cat /proc/1/comm) == systemd ]] || { echo "WSL systemd required"; exit 1; }
    grep -qi microsoft /proc/sys/kernel/osrelease
    [[ $(. /etc/os-release; echo "$VERSION_CODENAME") == noble ]]
    [[ ! -e /mnt/c/Windows ]] || { echo "Windows drive automount still active"; exit 1; }
    grep -qx 'enabled=false' /etc/wsl.conf
    if [[ ! -f /etc/lar/windows-ready ]]; then
        # Use Ubuntu's signed archives in this fresh distribution. Never
        # configure a daemon supplied by Desktop integration or another guest.
        if [[ -S /var/run/docker.sock && ! -x /usr/bin/dockerd ]]; then exit 1; fi
        apt-get -o Acquire::Retries=3 -o APT::Update::Error-Mode=any update
        apt-get -o DPkg::Lock::Timeout=120 install -y --no-install-recommends \
            ca-certificates curl docker.io docker-compose-v2
        install -d -m 700 /etc/lar /var/lib/lar
        install -d -m 755 /DATA /opt
        if [[ ! -e /opt/lar ]]; then install_server; fi
        test -x /opt/lar/bin/lar
        if [[ ! -e /etc/lar/lar.env ]]; then
            cat > /etc/lar/lar.env.new <<'ENV'
LAR_ADDR=127.0.0.1:3100
LAR_HTTPS_ADDR=
LAR_DATA_DIR=/var/lib/lar
LAR_FILES_ROOT=/DATA
LAR_WEB_DIR=/opt/lar/web
LAR_TRIAL=0
RUST_LOG=info
ENV
            chmod 600 /etc/lar/lar.env.new
            mv /etc/lar/lar.env.new /etc/lar/lar.env
        fi
        install -m644 /opt/lar/lar.service /etc/systemd/system/lar.service
        systemctl daemon-reload
    fi
    systemctl start docker.service
    timeout 30 docker --host unix:///var/run/docker.sock info >/dev/null
    docker compose version
    systemctl start lar.service
    for i in {1..45}; do
        if systemctl is-active --quiet lar && [[ $(curl -q -fs --max-time 2 http://127.0.0.1:3100/api/health) == ok ]]; then
            [[ $instance =~ ^[0-9a-f]{32}$ ]]
            printf '%s' "$instance" > /opt/lar/web/windows-instance.txt
            touch /etc/lar/windows-ready
            return
        fi
        sleep 1
    done
    exit 1
}
main </dev/null
