#!/usr/bin/env bash
# Test both migration backup formats and standalone detection without installing.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root"/{bin,web,tools,backup/system}
cp deploy/lar.service deploy/lar.env.example "$root"
# Keep the caller's LarOS installation out of the fixture.
sed -e "s|^PREFIX=.*|PREFIX=$root/program|" -e "s|^CONF_DIR=.*|CONF_DIR=$root/config|" \
    -e "s|^DATA_DIR=.*|DATA_DIR=$root/data|" -e "s|^UNIT=.*|UNIT=$root/service|" \
    -e "s|/var/lib/home-server/stacks|$root/stacks|" deploy/install.sh > "$root/install.sh"
touch "$root/web/index.html"
cp /bin/true "$root/bin/lar"
cat >"$root/tools/systemctl" <<'EOF'
#!/bin/sh
case "$*" in
  'cat home-server.service') test "${PREVIOUS_UNIT:-}" = yes ;;
  'is-active --quiet docker.socket') test "${CONTAINERS:-}" = idle ;;
  *) exit 1 ;;
esac
EOF
cat >"$root/tools/docker" <<'EOF'
#!/bin/sh
echo "$*" >> "$PROBES"
test "$*" = '--host unix:///var/run/docker.sock ps -a --format {{.Names}}' || exit 1
case "${CONTAINERS:-}" in
  stopped) echo homeio ;;
  offline) exit 1 ;;
esac
EOF
cat >"$root/prepare-docker.sh" <<'EOF'
#!/bin/sh
echo "prepare $*" >> "$PROBES"
test "${SETUP_ERROR:-}" != yes
EOF
printf '#!/bin/sh\necho port >> "$PROBES"\n' >"$root/tools/ss"
cat >"$root/tools/ip" <<'EOF'
#!/bin/sh
if [ "$*" = "-4 route show default" ]; then
  echo 'default via 10.0.0.1 dev eth0'
else
  echo '2: docker0 inet 172.17.0.1/16 scope global docker0'
  if [ "${BRIDGE_ONLY:-}" != yes ]; then
    echo '3: wlan0 inet 192.168.1.2/24 scope global wlan0'
    echo '4: eth0 inet 10.0.0.4/24 scope global eth0'
  fi
fi
EOF
chmod +x "$root"/tools/*
export LEGACY_DIR="$root/previous" PATH="$root/tools:$PATH" PROBES="$root/probes"
trial() {
  : >"$PROBES"
  bash "$root/install.sh" --dry-run "$@" >"$root/log" 2>&1
}
no_setup() {
  if grep -q '^prepare' "$PROBES"; then echo 'Unexpected Docker setup' >&2; exit 1; fi
}
trial --standalone
grep -q 'dry run finished' "$root/log"
test "$(grep -c ' ps ' "$PROBES")" = 1
test "$(sed -n '2p' "$PROBES")" = 'prepare --dry-run'
test "$(sed -n '3p' "$PROBES")" = port
grep -qF 'http://10.0.0.4:80' "$root/log"
SSH_CONNECTION='192.168.1.3 54321 192.168.1.2 22' trial --standalone
grep -qF 'http://192.168.1.2:80' "$root/log"
BRIDGE_ONLY=yes trial --standalone
grep -qF 'http://127.0.0.1:80' "$root/log"
trial --standalone --skip-docker
no_setup
SETUP_ERROR=yes trial --standalone
grep -q 'Docker setup did not finish' "$root/log"
grep -q 'dry run finished' "$root/log"
for path in program config data service; do
  touch "$root/$path"
  trial --standalone
  no_setup
  rm "$root/$path"
done
CONTAINERS=offline trial --standalone
grep -q 'could not check local Docker' "$root/log"
CONTAINERS=idle trial --standalone
if grep -q ' ps ' "$PROBES"; then exit 1; fi
if PREVIOUS_UNIT=yes trial --standalone || CONTAINERS=stopped trial --standalone; then exit 1; fi
no_setup
trial --no-homeio
mkdir "$LEGACY_DIR"
if trial --standalone || trial --no-homeio || trial; then
  echo 'A detected installation requires a backup' >&2
  exit 1
fi
(
  cd "$root/backup"
  touch database.dump config.tar.gz system/volumes.txt
  sha256sum ./database.dump ./config.tar.gz ./system/volumes.txt >sums
)
for format in legacy homeio; do
  {
    printf 'lar-backup %s 1\ncreated test\n' "$format"
    cat "$root/backup/sums"
  } >"$root/backup/MANIFEST"
  trial --backup-dir "$root/backup"
  grep -q 'Migration backup verified' "$root/log"
  grep -q 'trial mode' "$root/log"
  no_setup
done
rmdir "$LEGACY_DIR"
CONTAINERS=stopped trial --backup-dir "$root/backup"
grep -q 'trial mode' "$root/log"
test "$(grep -c ' ps ' "$PROBES")" = 1
no_setup
CONTAINERS=offline trial --backup-dir "$root/backup"
grep -q 'trial mode' "$root/log"
no_setup
trial --backup-dir "$root/backup"
no_setup
echo changed >>"$root/backup/database.dump"
if trial --backup-dir "$root/backup"; then exit 1; fi
grep -q 'checksums differ' "$root/log"
echo 'Trial installer checks passed.'
