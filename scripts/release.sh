#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"

missing=()
for name in APPLE_SIGNING_IDENTITY APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID; do
  [[ -n "${!name:-}" ]] || missing+=("$name")
done
if (( ${#missing[@]} )); then
  echo "release: set ${missing[*]} in mise.local.toml first" >&2
  exit 1
fi
if ! command -v jq >/dev/null 2>&1; then
  echo "release: jq is required to verify notarization output" >&2
  exit 1
fi
if [[ "$APPLE_SIGNING_IDENTITY" != "Developer ID Application:"* ]]; then
  echo "release: APPLE_SIGNING_IDENTITY must be a Developer ID Application certificate; testers' Macs block anything else" >&2
  exit 1
fi
if ! security find-identity -v -p codesigning | grep -qF "\"$APPLE_SIGNING_IDENTITY\""; then
  echo "release: \"$APPLE_SIGNING_IDENTITY\" isn't a valid signing identity here; security find-identity -v -p codesigning lists the ones that are" >&2
  exit 1
fi

args=(--bundles app dmg)
if [[ -n "${RELEASE_VERSION:-}" ]]; then
  args+=(--config "{\"version\":\"$RELEASE_VERSION\"}")
fi
target_dir="${CARGO_TARGET_DIR:-$root/target}"
bundle="$target_dir/release/bundle"
if [[ "${1:-}" == "--universal" ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  args+=(--target universal-apple-darwin)
  bundle="$target_dir/universal-apple-darwin/release/bundle"
fi

if [[ ! -t 1 ]]; then
  export CI=true
fi

rm -f "$bundle"/dmg/*.dmg
cd "$root/crates/app"
cargo tauri build "${args[@]}"

app="$bundle/macos/Dive.app"
built_dmg="$(ls -t "$bundle"/dmg/*.dmg | head -1)"
out_dir="${RELEASE_DIR:-$HOME/Desktop}"
mkdir -p "$out_dir"
dmg="$out_dir/$(basename "${built_dmg%_*}").dmg"
codesign --verify --deep --strict "$app"
spctl --assess --type execute --verbose=2 "$app"
xcrun stapler validate "$app"

stage_dir="$(mktemp -d "$out_dir/.release-stage.XXXXXX")"
trap 'rm -rf "$stage_dir"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

staged_dmg="$stage_dir/$(basename "$dmg")"
cp -f "$built_dmg" "$staged_dmg"
osascript -l JavaScript -e 'function run(argv) { ObjC.import("AppKit"); if (!$.NSWorkspace.sharedWorkspace.setIconForFileOptions($.NSImage.alloc.initWithContentsOfFile(argv[0]), argv[1], 0)) throw new Error("setting the DMG icon failed") }' "$root/crates/app/icons/icon.icns" "$staged_dmg"

notary_rc=0
notary_output="$(
  xcrun notarytool submit "$staged_dmg" \
    --apple-id "$APPLE_ID" \
    --password "$APPLE_PASSWORD" \
    --team-id "$APPLE_TEAM_ID" \
    --wait \
    --output-format json
)" || notary_rc=$?
if (( notary_rc != 0 )); then
  echo "release: DMG notarization failed (exit $notary_rc)" >&2
  exit "$notary_rc"
fi

notary_status="$(printf '%s' "$notary_output" | jq -er 'select(type == "object") | .status | select(type == "string")' 2>/dev/null || true)"
if [[ "$notary_status" != "Accepted" ]]; then
  notary_id="$(printf '%s' "$notary_output" | jq -r 'select(type == "object") | .id | select(type == "string")' 2>/dev/null || true)"
  notary_message="$(printf '%s' "$notary_output" | jq -r 'select(type == "object") | .message | select(type == "string")' 2>/dev/null || true)"
  echo "release: DMG notarization rejected: status=${notary_status:-unknown}${notary_id:+ id=$notary_id}${notary_message:+ message=$notary_message}" >&2
  exit 1
fi

xcrun stapler staple "$staged_dmg"
xcrun stapler validate "$staged_dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$staged_dmg"

mv -f "$staged_dmg" "$dmg"
echo
echo "Ready to share: $dmg"
