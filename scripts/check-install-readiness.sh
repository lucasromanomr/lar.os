#!/usr/bin/env bash
# Exercise the installer check with simulated machine and release data.
set -euo pipefail
cd "$(dirname "$0")/.."

fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export READINESS_AWK
READINESS_AWK=$(command -v awk)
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
    if [[ $1 == --version ]]; then echo 'Docker version 24.0.0'; else [[ $* == 'compose version' ]]; fi ;;
  curl)
    for url in "$@"; do
      if [[ $url == https://* ]]; then break; fi
    done
    printf '%s %s\n' "$1" "$url" >> "$READINESS_REQUESTS"
    if [[ $url == *'/releases?per_page=30' ]]; then
      if [[ ${READINESS_RELEASES:-beta} == empty ]]; then echo '[]'; exit 0; fi
      echo '[{"tag_name": "v0.2.0-beta.4", "draft": true, "prerelease": true},'
      echo '{"tag_name": "v0.2.0-beta.3", "draft": false, "prerelease": true}]'
    else
      [[ $1 == -fsIL ]] || { echo "$*" >> "$READINESS_WRITES"; exit 1; }
      [[ $url == *'/v0.2.0-beta.3/lar-0.2.0-beta.3-aarch64.tar.gz'* ]] || exit 1
      [[ ${READINESS_MISSING_CHECKSUM:-0} != 1 || $url != *.sha256 ]]
    fi ;;
  sudo | systemctl | tar)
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

report=$(bash deploy/get.sh --check --beta --json)
assert_check true release pass 'v0.2.0-beta.3 has a published aarch64 package' <<< "$report"
assert_check true architecture pass '64-bit userspace' <<< "$report"
assert_check true docker pass 'Compose available' <<< "$report"
grep -q -- '-fsIL .*aarch64.tar.gz.sha256$' "$READINESS_REQUESTS"

report=$(bash deploy/get.sh --check --version v0.2.0-beta.3 --json)
assert_check true release pass 'aarch64 package' <<< "$report"

if report=$(READINESS_RELEASES=empty bash deploy/get.sh --check --json); then exit 1; fi
assert_check false release fail 'rerun with --beta' <<< "$report"
if report=$(bash deploy/get.sh --dry-run 2>&1); then exit 1; fi
grep -q 'No stable release.*--beta' <<< "$report"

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

test ! -e "$READINESS_WRITES"
echo "Installation readiness checks passed."
