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
# Adapters may call out over HTTP (ACME, Cloudflare, Tailscale installer), so only
# server frameworks are off limits there.
check lar-infrastructure "axum|axum-core|tower-http|lar-application|lar-api"
check lar-api           "lar-infrastructure|sqlx|bollard|zbus"
