#!/usr/bin/env bash
# Enforces the dependency rule: inner layers never depend on outer layers or frameworks.
set -euo pipefail

check() { # crate, forbidden regex
  local found
  found=$(cargo tree -p "$1" -e normal --prefix none --format '{p}' | awk '{print $1}' | sort -u | grep -E "^($2)$" || true)
  if [[ -n "$found" ]]; then
    echo "✗ $1 must not depend on: $(echo "$found" | tr '\n' ' ')"
    exit 1
  fi
  echo "✓ $1"
}

WEB='axum|axum-core|hyper|tower|tower-http|reqwest'
IO='tokio|sqlx|bollard|zbus'
check lar-domain        "$WEB|$IO|lar-application|lar-infrastructure|lar-api"
check lar-application   "$WEB|$IO|lar-infrastructure|lar-api"
# HTTP clients (bollard, reqwest) bring hyper and tower, and reqwest always brings tower-http
# (redirects); only the web framework is off limits here, and tower-http as a direct dependency.
check lar-infrastructure "axum|axum-core|lar-application|lar-api"
if cargo tree -p lar-infrastructure -e normal --depth 1 --prefix none --format '{p}' | grep -q '^tower-http '; then
  echo "✗ lar-infrastructure must not depend on tower-http directly"
  exit 1
fi
check lar-api           "lar-infrastructure|sqlx|bollard|zbus"

# Reusable libraries (libs/*) must not know about the app crates, and the domain must not
# depend on them: only infrastructure adapters wrap a library (ADR 0005).
LIBS=''
for manifest in libs/*/Cargo.toml; do
  [[ -f "$manifest" ]] || continue
  name=$(sed -n 's/^name = "\(.*\)"/\1/p' "$manifest" | head -1)
  check "$name" "lar-domain|lar-application|lar-infrastructure|lar-api|lar-server"
  LIBS="${LIBS:+$LIBS|}$name"
done
if [[ -n "$LIBS" ]]; then
  check lar-domain "$LIBS"
fi
