#!/usr/bin/env bash
set -euo pipefail
exec python3 "$(dirname "$0")/assemble.py" "${1:?pass the build work directory}"
