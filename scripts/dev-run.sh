#!/usr/bin/env bash
set -euo pipefail

bin="$1"
identity="${GRAPH_DEV_SIGN_IDENTITY:-graph dev}"

if [[ "$(basename "$bin")" == "loon-dive" ]] && security find-certificate -c "$identity" >/dev/null 2>&1; then
  if ! codesign --force --sign "$identity" --identifier cool.davis.loondive "$bin" 2>/dev/null; then
    echo "dev-run: couldn't sign with \"$identity\"; running unsigned. Allow codesign to use its key: security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k <login password> ~/Library/Keychains/login.keychain-db" >&2
  fi
fi

exec "$@"
