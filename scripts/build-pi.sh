#!/usr/bin/env bash
# Raspberry Pi (arm64) archive only: dist/lar-<version>-aarch64.tar.gz.
exec "$(dirname "$0")/build-release.sh" aarch64
