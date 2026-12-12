#!/usr/bin/env bash
# Test the first-install Docker helper without a network, real service or package manager.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(mktemp -d /tmp/lar-docker-fixtures.XXXXXXXX)
trap 'rm -r -- "$root"' EXIT
mkdir "$root/tools"

# The only commands available to the helper are these tools and the stubs below.
for tool in bash cat chmod grep ln mkdir mktemp rm sha256sum; do
  ln -s "$(type -P "$tool")" "$root/tools/$tool"
done
cat > "$root/tools/stub" <<'STUB'
#!/usr/bin/env bash
set -eu
case ${0##*/} in
  ps) echo systemd ;;
  dpkg) echo "$ARCH" ;;
  dpkg-query)
    [[ $CASE != dpkg-failed ]] || exit 1
    if [[ $CASE == conflict ]]; then echo containerd; else echo curl; fi ;;
  systemctl)
    case $1 in
      cat) [[ $CASE == unit && $2 == docker.socket ]] ;;
      is-active) [[ $CASE == firewall ]] ;;
      enable) echo "$*" >> "$DIR/changes" ;;
      *) exit 2 ;;
    esac ;;
  getent) exit 2 ;;
  nft)
    if [[ $CASE == rules ]]; then echo "table inet firewall"; fi ;;
  curl)
    echo "$*" >> "$DIR/changes"
    if [[ $CASE == bad-key ]]; then echo untrusted; else echo fixture-key; fi ;;
  apt-get)
    echo "$*" >> "$DIR/changes"
    [[ $DEBIAN_FRONTEND == noninteractive && $* == *Dir::Etc::sourceparts=-* &&
       $* == *Dir::State::lists="$DIR"/tmp/* && $* == *AllowUnauthenticated=false* ]]
    if [[ ${!#} == update ]]; then
      cat "$DIR"/tmp/lar-docker.*/sources.list > "$DIR/transaction.list"
      [[ $CASE != update-failed ]]
    else
      [[ $CASE != install-failed && $* == *"install -y --no-remove"* ]]
      ln -s "${PATH##*:}/stub" "$DIR/bin/docker"
    fi ;;
  timeout) shift 3; exec "$@" ;;
  docker)
    echo "$*" >> "$DIR/changes"
    [[ $1 == --host && $2 == unix://*/var/run/docker.sock ]]
    shift 2
    case "$*" in
      version*)
        [[ $CASE != daemon-down ]] || exit 1
        if [[ $CASE == old ]]; then echo 23.0.0; else echo 29.0.0; fi ;;
      'compose version --short') echo 2.40.3 ;;
      'compose up --help')
        echo '--pull policy --wait enabled'
        if [[ $CASE != old-compose ]]; then echo '--wait-timeout int'; fi ;;
      *) exit 2 ;;
    esac ;;
  *) exit 2 ;;
esac
STUB
chmod +x "$root/tools/stub"
for tool in ps dpkg dpkg-query getent curl apt-get systemctl timeout nft; do
  ln -s stub "$root/tools/$tool"
done

checksum=$(printf 'fixture-key\n' | sha256sum)
check() {
  local name=$1 dir=$root/$1 expected=$2 distro=${3:-debian} suite=${4:-bookworm} arch=${5:-arm64}
  local args=() context="" result=ok
  mkdir -p "$dir"/{bin,etc/apt/sources.list.d,tmp,usr/share/keyrings}
  touch "$dir"/usr/share/keyrings/{ubuntu,debian}-archive-keyring.gpg "$dir/etc/group"
  printf 'ID=%s\nVERSION_CODENAME=%s\n' "$distro" "$suite" > "$dir/etc/os-release"
  # Redirect all host paths in a copy. No environment-controlled root in the installer.
  sed -E -e "s#/(etc|var|root|home|run|usr/share|tmp)/#$dir/\\1/#g" \
    -e 's/\$EUID/0/g' -e "s/^key_sha256=.*/key_sha256=${checksum%% *}/" \
    deploy/prepare-docker.sh > "$dir/helper.sh"
  case $name in
    dry) args=(--dry-run) ;;
    skip) args=(--skip-docker) ;;
    context) context=remote ;;
    data) mkdir -p "$dir/var/lib/docker" ;;
    socket) mkdir "$dir/run"; ln -s missing "$dir/run/docker.sock" ;;
    group) echo 'docker:x:180:someone' > "$dir/etc/group" ;;
    repo) echo 'deb https://download.docker.com/linux/debian bookworm stable' > "$dir/etc/apt/sources.list.d/old.list" ;;
    cli) ln -s "$root/tools/stub" "$dir/bin/docker" ;;
  esac
  env -i DIR="$dir" CASE="$name" ARCH="$arch" DOCKER_CONTEXT="$context" PATH="$dir/bin:$root/tools" \
    bash "$dir/helper.sh" "${args[@]}" > "$dir/log" 2>&1 || result=failed
  if [[ $expected == failed ]]; then
    [[ $result == failed ]] || { cat "$dir/log"; exit 1; }
    ! grep -q 'are ready' "$dir/log" || exit 1
    if [[ $name == bad-key || $name == update-failed || $name == install-failed ]]; then
      [[ ! -e $dir/etc/apt/keyrings/docker.asc && ! -e $dir/etc/apt/sources.list.d/docker.list ]]
      if [[ $name == bad-key ]]; then ! grep -q 'install -y\|sourcelist' "$dir/changes" || exit 1; fi
    fi
  elif [[ $expected == skip || $expected == dry ]]; then
    [[ $result == ok && ! -e $dir/changes ]] || { cat "$dir/log"; exit 1; }
    if [[ $expected == dry ]]; then grep -q '^\[dry-run\]' "$dir/log"; else grep -q 'setup skipped' "$dir/log"; fi
  else
    [[ $result == ok ]] || { cat "$dir/log"; exit 1; }
    [[ $distro != raspbian ]] || distro=debian
    grep -q "https://download.docker.com/linux/$distro/gpg" "$dir/changes"
    grep -q 'docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin' "$dir/changes"
    grep -q '^enable --now docker.service containerd.service' "$dir/changes"
    grep -q "signed-by=.*docker.asc,9DC858229FC7DD38854AE2D88D81803C0EBFCD88.* $suite stable" "$dir/transaction.list"
    grep -q "$distro-archive-keyring.gpg.* $suite-security main" "$dir/transaction.list"
    grep -q "$dir/etc/apt/keyrings/docker.asc" "$dir/etc/apt/sources.list.d/docker.list"
    grep -q 'Local Docker Engine 29.0.0 and Compose 2.40.3 are ready' "$dir/log"
  fi
}

check dry dry
for scenario in skip data socket cli group unit conflict dpkg-failed repo context firewall rules; do check "$scenario" skip; done
check unsupported skip other bookworm
check release skip debian sid
check arch skip debian trixie armhf
for scenario in bad-key update-failed install-failed daemon-down old old-compose; do check "$scenario" failed; done
check debian ok debian trixie amd64
check pi ok raspbian bookworm
check ubuntu ok ubuntu noble
check ubuntu-pc ok ubuntu jammy amd64
echo "Docker preparation checks passed."
