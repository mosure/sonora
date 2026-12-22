#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -f dist/index.html ]]; then scripts/web.sh; fi
exec python3 scripts/serve.py "${1:-8080}"
