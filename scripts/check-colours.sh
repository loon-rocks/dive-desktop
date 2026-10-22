#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
if hits="$(rg -n '#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b|\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color-mix)\(' "$root/crates/ui/src" "$root/crates/ui/styles" --glob '!tokens.css')"; then
  echo "Colours belong in crates/ui/styles/tokens.css:" >&2
  echo "$hits" >&2
  exit 1
fi
