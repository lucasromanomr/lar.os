#!/usr/bin/env bash
# Cuts a LarOS release (docs/releasing.md). Run by the owner on his own machine
# with the GitHub CLI signed in, so tags and releases are his own actions.
#
#   scripts/release.sh prepare 0.2.0-beta.1   new branch chore/release-0.2.0-beta.1 with the
#                                             version bump and a notes file; open its PR and merge it
#   scripts/release.sh publish                on an up-to-date main: tag v<version> and publish the
#                                             GitHub Release (a pre-release when the version has "-")
#
# Stable versions look like 1.2.3, betas like 1.3.0-beta.1. Beta users get both;
# stable users only versions without "-".
set -euo pipefail
cd "$(dirname "$0")/.."

say() { printf '\n== %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }
command -v gh >/dev/null || fail "the GitHub CLI (gh) is required"

REPO=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
current_version() { sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version = "(.*)"/\1/p' Cargo.toml; }

prepare() {
  local v=$1
  [[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+(-beta\.[0-9]+)?$ ]] || fail "version must look like 1.2.3 or 1.2.3-beta.4"
  [[ -z $(git status --porcelain) ]] || fail "commit or stash your changes first"
  git fetch -q origin main
  git switch -c "chore/release-$v" origin/main
  sed -i.bak -E "/^\[workspace\.package\]/,/^\[/ s/^version = \".*\"/version = \"$v\"/" Cargo.toml && rm Cargo.toml.bak
  (cd web && npm version "$v" --no-git-tag-version --allow-same-version >/dev/null)
  cargo update --workspace --offline 2>/dev/null || cargo update --workspace
  mkdir -p docs/releases
  if [[ ! -f docs/releases/$v.md ]]; then
    printf '## What is new\n\n- \n\n## Fixes\n\n- \n\n## Notes\n\nUpdate from Settings › General › Software update, or run the install command again.\n' >"docs/releases/$v.md"
  fi
  "${EDITOR:-vi}" "docs/releases/$v.md"
  git add Cargo.toml Cargo.lock web/package.json web/package-lock.json "docs/releases/$v.md"
  git commit -m "chore(release): $v"
  git push -u origin "chore/release-$v"
  echo
  echo "Open the pull request, let the checks pass, squash-merge it, then run: scripts/release.sh publish"
}

publish() {
  git fetch -q origin main --tags
  [[ $(git rev-parse HEAD) == $(git rev-parse origin/main) ]] || fail "check out an up-to-date main first (git switch main && git pull)"
  local v tag notes pre=()
  v=$(current_version)
  tag="v$v"
  ! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "$tag already exists"
  notes="docs/releases/$v.md"
  [[ -f $notes ]] || fail "$notes is missing (scripts/release.sh prepare $v writes it)"
  [[ $v == *-* ]] && pre=(--prerelease)

  local private
  private=$(gh api "repos/$REPO" --jq .private)
  if [[ $private == true ]]; then
    # Actions are skipped on a private repository: build here.
    say "private repository: building the archives on this machine"
    scripts/build-release.sh all
    gh release create "$tag" --repo "$REPO" --target main --title "LarOS $v" --notes-file "$notes" "${pre[@]}" \
      dist/lar-"$v"-*.tar.gz dist/lar-"$v"-*.tar.gz.sha256
  else
    # .github/workflows/release.yml builds and attaches the archives.
    gh release create "$tag" --repo "$REPO" --target main --title "LarOS $v" --notes-file "$notes" "${pre[@]}"
    echo "The Release workflow is building the archives: gh run watch --repo $REPO"
  fi
  echo "Published $tag: https://github.com/$REPO/releases/tag/$tag"
}

case ${1:-} in
  prepare) [[ $# -eq 2 ]] || fail "usage: $0 prepare <version>"; prepare "$2" ;;
  publish) publish ;;
  *) echo "usage: $0 prepare <version> | publish" >&2; exit 2 ;;
esac
