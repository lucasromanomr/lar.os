#!/usr/bin/env bash
# Optional first-install step. install.sh checks for upgrades, trial mode and old
# LarOS data before calling this. Never repair or replace an existing runtime.
set -euo pipefail
umask 022
export LC_ALL=C

skip() { echo "Docker setup skipped: $*"; exit 0; }
fail() { echo "Docker setup failed: $*" >&2; exit 1; }
dry_run=0
for arg in "$@"; do
  case $arg in
    --dry-run) dry_run=1 ;;
    --skip-docker) skip "disabled by owner" ;;
    *) fail "unexpected option" ;;
  esac
done

for command in apt-get dpkg dpkg-query curl sha256sum systemctl timeout; do
  command -v "$command" >/dev/null || skip "missing $command"
done
[[ $(ps -p 1 -o comm=) == systemd ]] || skip "systemd required"
arch=$(dpkg --print-architecture)
[[ $arch == amd64 || $arch == arm64 ]] || skip "unsupported package architecture"
[[ -r /etc/os-release ]] || skip "unknown distribution"
. /etc/os-release
suite=${VERSION_CODENAME:-}
case ${ID:-}:$suite in
  debian:bookworm|debian:trixie|raspbian:bookworm|raspbian:trixie)
    distro=debian
    mirror=https://deb.debian.org/debian
    security=https://deb.debian.org/debian-security ;;
  ubuntu:jammy|ubuntu:noble|ubuntu:resolute)
    distro=ubuntu
    if [[ $arch == arm64 ]]; then
      mirror=https://ports.ubuntu.com/ubuntu-ports
      security=$mirror
    else
      mirror=https://archive.ubuntu.com/ubuntu
      security=https://security.ubuntu.com/ubuntu
    fi ;;
  *) skip "unsupported distribution" ;;
esac
archive_key=/usr/share/keyrings/$distro-archive-keyring.gpg
[[ -r $archive_key ]] || skip "missing distribution archive keyring"

[[ -z ${DOCKER_HOST:-}${DOCKER_CONTEXT:-}${DOCKER_CONFIG:-}${DOCKER_TLS:-}${DOCKER_TLS_VERIFY:-}${DOCKER_API_VERSION:-} ]] ||
  skip "Docker environment already configured"
for tool in docker dockerd docker-compose containerd runc podman nerdctl; do
  if command -v "$tool" >/dev/null; then skip "$tool already present"; fi
done
for path in /etc/{docker,containerd,containers} /root/.docker /home/*/.docker /var/lib/{docker,containerd,containers} \
  /run/{docker,docker.sock,containerd} /var/snap/docker /etc/apt/keyrings/*docker* /etc/apt/sources.list.d/*docker*; do
  if [[ -e $path || -L $path ]]; then skip "existing container data or configuration"; fi
done
for source in /etc/apt/sources.list /etc/apt/sources.list.d/*.{list,sources}; do
  if [[ -f $source ]] && grep -qi 'download\.docker\.com' "$source"; then skip "existing Docker repository"; fi
done
packages=$(dpkg-query -W -f='${Package}\n') || skip "could not inspect installed packages"
if grep -Eq '^(docker([.-].*)?|containerd(\.io)?|runc|podman(-docker)?|moby-.*)$' <<< "$packages" ||
  grep -q '^docker:' /etc/group; then skip "existing container packages or group"; fi
for unit in docker.service docker.socket containerd.service; do
  if systemctl cat "$unit" >/dev/null 2>&1; then skip "existing container service"; fi
done

# Published Docker ports can bypass host firewall policies. Leave such hosts
# to the administrator, including machines with custom rules outside systemd.
if systemctl is-active --quiet firewalld nftables netfilter-persistent ||
  grep -qi '^ENABLED=yes' /etc/ufw/ufw.conf 2>/dev/null; then
  skip "managed firewall"
fi
if (( dry_run )); then
  echo "[dry-run] prepare Docker Engine and Compose from the signed $distro and Docker repositories if the firewall permits"
  exit 0
fi
[[ $EUID == 0 ]] || fail "requires administrator privileges"
if getent group docker >/dev/null; then skip "existing Docker group"; fi
if command -v nft >/dev/null; then
  rules=$(nft list tables) || skip "cannot inspect firewall"
  [[ -z $rules ]] || skip "existing firewall rules"
fi
for save in iptables-save ip6tables-save; do
  if command -v "$save" >/dev/null; then
    rules=$("$save") || skip "cannot inspect firewall"
    if grep -Eq '^-A |^:.* (DROP|REJECT) ' <<< "$rules"; then skip "existing firewall rules"; fi
  fi
done

echo "Preparing Docker Engine and Compose for $distro $suite ($arch)"
work=$(mktemp -d /tmp/lar-docker.XXXXXXXX)
trap 'rm -r -- "$work"' EXIT
chmod 755 "$work"
repo=https://download.docker.com/linux/$distro
# Pin both the downloaded public key and the fingerprint allowed to sign APT
# metadata. Minimal server images need no extra GnuPG installation.
fingerprint=9DC858229FC7DD38854AE2D88D81803C0EBFCD88
key_sha256=1500c1f56fa9e26b9b8f42452a553675796ade0807cdce11975eb98170b3a570
key=$(curl -q -fsS --max-time 30 --max-filesize 8192 "$repo/gpg")
printf '%s\n' "$key" > "$work/docker.asc"
echo "$key_sha256  $work/docker.asc" | sha256sum --check --status || fail "unexpected Docker signing key"
docker_source() { echo "deb [arch=$arch signed-by=$1,$fingerprint] $repo $suite stable"; }

# Resolve the complete transaction from signed vendor sources, isolated from
# third-party lists and cached metadata. Keep normal system updates available.
{
  docker_source "$work/docker.asc"
  echo "deb [arch=$arch signed-by=$archive_key] $mirror $suite main"
  echo "deb [arch=$arch signed-by=$archive_key] $mirror $suite-updates main"
  echo "deb [arch=$arch signed-by=$archive_key] $security $suite-security main"
} > "$work/sources.list"
mkdir "$work/lists"
options=(-o Dir::Etc::sourcelist="$work/sources.list" -o Dir::Etc::sourceparts=-
  -o Dir::State::lists="$work/lists" -o Dir::Cache::pkgcache= -o Dir::Cache::srcpkgcache=
  -o APT::Get::AllowUnauthenticated=false -o Acquire::AllowInsecureRepositories=false
  -o APT::Update::Error-Mode=any -o Acquire::Retries=1 -o Acquire::https::Timeout=30)
export DEBIAN_FRONTEND=noninteractive
apt-get "${options[@]}" update </dev/null
apt-get "${options[@]}" install -y --no-remove --no-install-recommends \
  docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin </dev/null

mkdir -p /etc/apt/keyrings
(
  set -o noclobber
  cat "$work/docker.asc" > /etc/apt/keyrings/docker.asc
  docker_source /etc/apt/keyrings/docker.asc > /etc/apt/sources.list.d/docker.list
)
systemctl enable --now docker.service containerd.service
local_docker() { timeout -k 2 10 docker --host unix:///var/run/docker.sock "$@" </dev/null; }
server=$(local_docker version --format '{{.Server.Version}}')
[[ $server =~ ^([0-9]+)\. ]] && (( BASH_REMATCH[1] >= 24 )) || fail "local Docker Engine 24 or later required"
compose=$(local_docker compose version --short)
help=$(local_docker compose up --help)
[[ $help =~ --pull[[:space:]] && $help =~ --wait[[:space:]] && $help =~ --wait-timeout[[:space:]] ]] ||
  fail "incompatible Compose plugin"
echo "Local Docker Engine $server and Compose $compose are ready"
