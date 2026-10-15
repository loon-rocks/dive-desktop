#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname)" != "Darwin" ]]; then
  echo "mise run shots needs macOS" >&2
  exit 1
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
script="$(cd "$(dirname "${1:-$root/shots/all.toml}")" && pwd)/$(basename "${1:-$root/shots/all.toml}")"
target="${CARGO_TARGET_DIR:-$(cargo metadata --format-version 1 --no-deps --manifest-path "$root/Cargo.toml" | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')}"
out="${2:-$target/shots}"

(cd "$root/crates/app" && cargo tauri build --debug --no-bundle)
rm -f "$out"/*.png
mkdir -p "$out"
LOON_DIVE_SHOTS="$script" LOON_DIVE_SHOTS_OUT="$out" "$target/debug/loon-dive"
