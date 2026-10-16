#!/usr/bin/env bash
set -euo pipefail

cargo "$@"

if [[ "${1:-}" != "build" || "$(uname)" != "Darwin" ]]; then
  exit 0
fi

identity="${GRAPH_DEV_SIGN_IDENTITY:-graph dev}"
if ! security find-certificate -c "$identity" >/dev/null 2>&1; then
  exit 0
fi

profile="debug"
for arg in "$@"; do
  [[ "$arg" == "--release" ]] && profile="release"
done
target="${CARGO_TARGET_DIR:-$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')}"
bin="$target/$profile/loon-dive"
[[ -f "$bin" ]] || exit 0

if ! codesign --force --sign "$identity" --identifier cool.davis.loondive "$bin" 2>/dev/null; then
  echo "cargo-signed: couldn't sign with \"$identity\"; running unsigned. Allow codesign to use its key: security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k <login password> ~/Library/Keychains/login.keychain-db" >&2
fi
