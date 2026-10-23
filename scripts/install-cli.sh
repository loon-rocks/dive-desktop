#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
rev="$(grep -A2 '^name = "dive-cli"$\|^name = "dive-runtime"$' "$root/Cargo.lock" | grep -o '#[0-9a-f]\{40\}' | head -1 | tr -d '#')"
if [[ -z "$rev" ]]; then
  echo "install-cli: no dive commit in Cargo.lock" >&2
  exit 1
fi

cargo install --locked --force --git https://github.com/loon-rocks/dive --rev "$rev" dive-cli
bin="${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin/dive"

identity="${DIVE_DEV_SIGN_IDENTITY:-${GRAPH_DEV_SIGN_IDENTITY:-}}"
if [[ "$(uname)" != "Darwin" ]]; then
  exit 0
fi
if [[ -z "$identity" ]]; then
  echo "install-cli: DIVE_DEV_SIGN_IDENTITY isn't set, so $bin is unsigned and can't read secrets the app stores" >&2
  exit 0
fi
codesign --force --sign "$identity" --identifier cool.davis.loondive "$bin"
echo "Installed dive ${rev:0:7} at $bin, signed with \"$identity\" as cool.davis.loondive so it shares Keychain secrets with the dev app"
