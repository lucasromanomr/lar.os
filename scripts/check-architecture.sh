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
# Adapters may use HTTP clients (reqwest, bollard) and the hyper/tower stack under them
# to reach outside systems, but never the web server framework.
check lar-infrastructure "axum|axum-core|lar-application|lar-api"
check lar-api           "lar-infrastructure|sqlx|bollard|zbus"
