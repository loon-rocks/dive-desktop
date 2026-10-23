#!/usr/bin/env bash
set -euo pipefail

identity="${DIVE_DEV_SIGN_IDENTITY:-${GRAPH_DEV_SIGN_IDENTITY:-}}"
if [[ -z "$identity" || "$(uname)" != "Darwin" ]]; then
  exit 0
fi

target="${CARGO_TARGET_DIR:-$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')}"
app="$target/release/bundle/macos/Dive.app"
codesign --force --deep --sign "$identity" "$app"
codesign --verify --verbose=1 "$app"
echo "Signed $app with \"$identity\""
