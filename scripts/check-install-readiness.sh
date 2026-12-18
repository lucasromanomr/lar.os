#!/usr/bin/env bash
# Exercise the installer check with simulated machine and release data.
set -euo pipefail
cd "$(dirname "$0")/.."

fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export READINESS_AWK READINESS_TAR
READINESS_AWK=$(command -v awk)
READINESS_TAR=$(command -v tar)
export READINESS_REQUESTS="$fixture/requests"
export READINESS_WRITES="$fixture/writes"

cat > "$fixture/host" <<'EOF'
#!/usr/bin/env bash
set -eu
case ${0##*/} in
  uname)
    if [[ $1 == -s ]]; then echo Linux; else echo "${READINESS_ARCH:-aarch64}"; fi ;;
  ps) echo "${READINESS_PID1:-systemd}" ;;
  getconf)
    if [[ $1 == LONG_BIT ]]; then echo "${READINESS_BITS:-64}"; else echo "glibc ${READINESS_GLIBC:-2.31}"; fi ;;
  awk)
    if [[ $* == *'/proc/meminfo' ]]; then echo "${READINESS_RAM:-2097152}"; else exec "$READINESS_AWK" "$@"; fi ;;
  df)
    printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n'
    printf '/dev/vda1 8388608 2097152 %s 25%% /\n' "${READINESS_SPACE:-6291456}" ;;
  docker)
    [[ $1 == --host && $2 == unix:///var/run/docker.sock && -z ${DOCKER_CONTEXT:-}${DOCKER_HOST:-} ]] ||
      { echo "wrong Docker context" >> "$READINESS_WRITES"; exit 1; }
    shift 2
    case "$*" in
      --version) echo "Docker version ${READINESS_CLIENT:-27.1.0}" ;;
      'version --format {{.Server.Version}}')
        case ${READINESS_ENGINE:-} in
          idle) echo "woke up Docker" >> "$READINESS_WRITES"; exit 1 ;;
          denied) echo "permission denied on socket" >&2; exit 1 ;;
          offline) exit 1 ;;
          *) echo "${READINESS_ENGINE:-24.0.0}" ;;
        esac ;;
      'compose version --short') [[ ${READINESS_COMPOSE:-} != missing ]]; echo '2.34.0' ;;
      'compose up --help')
        echo '--pull string --wait --remove-orphans'
        if [[ ${READINESS_COMPOSE:-} != old ]]; then echo '--wait-timeout int'; fi ;;
      *) echo "$0 $*" >> "$READINESS_WRITES"; exit 1 ;;
    esac ;;
  curl)
    for url in "$@"; do
      if [[ $url == https://* ]]; then break; fi
    done
    printf '%s %s\n' "$1" "$url" >> "$READINESS_REQUESTS"
    if [[ $url == *'/releases?per_page=30' ]]; then
      if [[ ${READINESS_RELEASES:-beta} == empty ]]; then echo '[]'; exit 0; fi
      echo '[{"tag_name": "v0.2.0-beta.4", "draft": true, "prerelease": true},'
      if [[ ${READINESS_RELEASES:-beta} == stable ]]; then
        echo '{"tag_name": "v0.2.0", "draft": false, "prerelease": false},'
      fi
      echo '{"tag_name": "v0.2.0-beta.3", "draft": false, "prerelease": true}]'
    elif [[ -n ${READINESS_ARTIFACTS:-} && $url == */v0.2.0/lar-0.2.0-aarch64.tar.gz* ]]; then
      while [[ $1 != -o ]]; do shift; done
      cp "$READINESS_ARTIFACTS/${url##*/}" "$2"
    else
      [[ $1 == -fsIL ]] || { echo "$*" >> "$READINESS_WRITES"; exit 1; }
      [[ $url == *'/v0.2.0-beta.3/lar-0.2.0-beta.3-aarch64.tar.gz'* ]] || exit 1
      [[ ${READINESS_MISSING_CHECKSUM:-0} != 1 || $url != *.sha256 ]]
    fi ;;
  systemctl)
    case "$*" in
      'is-active --quiet docker.socket') [[ ${READINESS_ENGINE:-} == idle ]] ;;
      'is-active --quiet docker.service') exit 1 ;;
      *) echo "$0 $*" >> "$READINESS_WRITES"; exit 1 ;;
    esac ;;
  tar)
    [[ -n ${READINESS_ARTIFACTS:-} ]] || { echo "$0 $*" >> "$READINESS_WRITES"; exit 1; }
    exec "$READINESS_TAR" "$@" ;;
  sudo)
    echo "$0 $*" >> "$READINESS_WRITES"
    exit 1 ;;
esac
EOF
chmod +x "$fixture/host"
for program in uname ps getconf awk df docker curl sudo systemctl tar; do
  ln -s host "$fixture/$program"
done
export PATH="$fixture:$PATH"

assert_check() {
  node -e '
    const assert = require("node:assert/strict");
    const [ready, key, status, message] = process.argv.slice(1);
    const report = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    assert.equal(report.ready, ready === "true");
    const check = report.checks.find((item) => item.key === key);
    assert.equal(check.status, status);
    assert.ok(check.detail.includes(message), check.detail);
  ' "$@"
}

report=$(DOCKER_CONTEXT=other DOCKER_HOST=tcp://unused.invalid bash deploy/get.sh --check --beta --json)
assert_check true release pass 'v0.2.0-beta.3 has a published aarch64 package' <<< "$report"
assert_check true architecture pass '64-bit userspace' <<< "$report"
assert_check true docker pass 'Compose available' <<< "$report"
assert_check true docker_client pass '27.1.0' <<< "$report"
assert_check true docker_server pass '24.0.0' <<< "$report"
assert_check true docker_compose pass '2.34.0' <<< "$report"
grep -q -- '-fsIL .*aarch64.tar.gz.sha256$' "$READINESS_REQUESTS"

docker_warning() {
  local report
  report=$(bash deploy/get.sh --check --beta --json)
  assert_check true "$1" warn "$2" <<< "$report"
  assert_check true docker warn 'LarOS can run without' <<< "$report"
}
READINESS_CLIENT=23.0.0 docker_warning docker_client 'CLI 24'
READINESS_ENGINE=23.0.0 docker_warning docker_server '23.0.0'
READINESS_ENGINE=unknown docker_warning docker_server 'Could not read'
READINESS_ENGINE=denied docker_warning docker_server 'Permission denied'
READINESS_ENGINE=offline docker_warning docker_server 'not responding'
READINESS_ENGINE=idle docker_warning docker_server 'inactive'
READINESS_COMPOSE=missing docker_warning docker_compose 'plugin unavailable'
READINESS_COMPOSE=old docker_warning docker_compose '--wait-timeout'
mkdir "$fixture/clean"
for tool in bash uname ps getconf awk df curl systemctl tar sha256sum grep sed node; do
  ln -s "$(command -v "$tool")" "$fixture/clean/$tool"
done
PATH="$fixture/clean" docker_warning docker_client 'not installed'

report=$(bash deploy/get.sh --check --version v0.2.0-beta.3 --json)
assert_check true release pass 'aarch64 package' <<< "$report"

if report=$(READINESS_RELEASES=empty bash deploy/get.sh --check --json); then exit 1; fi
assert_check false release fail 'rerun with --beta' <<< "$report"
if report=$(bash deploy/get.sh --dry-run 2>&1); then exit 1; fi
grep -q 'No stable release.*--beta' <<< "$report"
if bash deploy/get.sh --check --skip-docker >/dev/null 2>&1; then exit 1; fi

if report=$(READINESS_BITS=32 READINESS_PID1=sh READINESS_GLIBC=2.30 \
  READINESS_RAM=524288 READINESS_SPACE=1048576 bash deploy/get.sh --check --beta --json); then exit 1; fi
assert_check false architecture fail '32-bit userspace' <<< "$report"
assert_check false systemd fail 'systemd must be PID 1' <<< "$report"
assert_check false glibc fail 'glibc 2.31 or later' <<< "$report"
assert_check false memory fail '1 GB of RAM is required' <<< "$report"
assert_check false install_storage fail '2 GB is required' <<< "$report"
assert_check false state_storage fail '2 GB is required' <<< "$report"

if report=$(READINESS_MISSING_CHECKSUM=1 bash deploy/get.sh --check --beta --json); then exit 1; fi
assert_check false release fail 'could not verify the aarch64 package and SHA-256 checksum' <<< "$report"

# Both channels should download and verify the first stable when it is newest.
(
  export READINESS_ARTIFACTS="$fixture" READINESS_RELEASES=stable
  name=lar-0.2.0-aarch64
  mkdir "$fixture/$name"
  pack() {
    printf '%s\n' '#!/bin/sh' "# --standalone $1" 'echo "stable preview $*"' > "$fixture/$name/install.sh"
    chmod +x "$fixture/$name/install.sh"
    (cd "$fixture" && tar -czf "$name.tar.gz" "$name" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
  }
  pack --skip-docker
  for channel in stable beta; do
    args=(--dry-run)
    if [[ $channel == beta ]]; then args+=(--beta --skip-docker); fi
    report=$(bash deploy/get.sh "${args[@]}")
    if [[ $channel == beta ]]; then
      grep -q 'stable preview .*--dry-run --skip-docker$' <<< "$report"
    else
      grep -q 'stable preview .*--dry-run$' <<< "$report"
    fi
    grep -q 'Local Docker Engine 24.0.0' <<< "$report"
  done
  pack ''
  report=$(bash deploy/get.sh --dry-run --skip-docker)
  grep -q 'stable preview .*--dry-run$' <<< "$report"
)
test ! -e "$READINESS_WRITES"
echo "Installation readiness checks passed."
