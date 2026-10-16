#!/usr/bin/env bash
set -euo pipefail

bin="$1"
identity="${GRAPH_DEV_SIGN_IDENTITY:-graph dev}"

if [[ "$(basename "$bin")" == "loon-dive" ]] && security find-certificate -c "$identity" >/dev/null 2>&1; then
  codesign --force --sign "$identity" --identifier cool.davis.loondive "$bin" 2>/dev/null
fi

exec "$@"
