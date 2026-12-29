#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

for name in GITHUB_REPOSITORY GH_TOKEN; do
  [[ -n "${!name:-}" ]] || { echo "ci-release: $name is not set" >&2; exit 1; }
done

sha="$(git rev-parse HEAD)"
released="$(git tag --list 'v[0-9]*' --contains "$sha")"
if [[ -n "$released" ]]; then
  echo "ci-release: $sha is already in ${released%%$'\n'*}; nothing to release"
  exit 0
fi

releasable="$(git cliff --unreleased --context 2>/dev/null | jq '[.[].commits[]] | length')"
if [[ "$releasable" == "0" ]]; then
  echo "ci-release: no feat, fix, perf, refactor, revert or breaking commits since the last release; nothing to release"
  exit 0
fi

version="$(git cliff --bumped-version 2>/dev/null)"
if [[ ! "$version" =~ ^v0\.[0-9]+\.[0-9]+$ ]]; then
  echo "ci-release: next version would be $version; releases stay below 1.0 until Tyler cuts 1.0 by hand" >&2
  exit 1
fi
notes="$(git cliff --unreleased --tag "$version" --strip all 2>/dev/null)"

existing_out=""
existing_rc=0
existing_out="$(gh api -i "repos/$GITHUB_REPOSITORY/releases/tags/$version" 2>&1)" || existing_rc=$?
if (( existing_rc == 0 )); then
  echo "ci-release: release $version already exists on GitHub; refusing to overwrite" >&2
  exit 1
fi
if [[ "$existing_out" != *"HTTP/"*" 404 "* && "$existing_out" != *"404 Not Found"* ]]; then
  echo "ci-release: failed to verify whether release $version already exists: $existing_out" >&2
  exit 1
fi

echo "ci-release: releasing $version ($releasable commits)"

out="$root/out"
rm -rf "$out"
RELEASE_VERSION="${version#v}" RELEASE_DIR="$out" "$root/scripts/release.sh"

shopt -s nullglob
dmgs=("$out"/*.dmg)
shopt -u nullglob
if (( ${#dmgs[@]} != 1 )); then
  echo "ci-release: expected 1 DMG in $out, found ${#dmgs[@]}" >&2
  exit 1
fi
dmg="${dmgs[0]}"
(cd "$out" && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256")

draft_id=""
cleanup_draft() {
  local rc="${1:-1}"
  trap - ERR INT TERM
  (( rc != 0 )) || rc=1
  if [[ -n "$draft_id" ]]; then
    local id="$draft_id"
    draft_id=""
    local raw state="unknown"
    if raw="$(gh api "repos/$GITHUB_REPOSITORY/releases/$id" 2>/dev/null)"; then
      state="$(printf '%s' "$raw" | jq -r 'if .draft == true then "draft" elif .draft == false then "published" else "unknown" end' 2>/dev/null || echo "unknown")"
    fi
    if [[ "$state" == "draft" ]]; then
      gh api --method DELETE "repos/$GITHUB_REPOSITORY/releases/$id" >/dev/null 2>&1 || true
    elif [[ "$state" == "published" ]]; then
      echo "ci-release: release $id ($version) is already published; leaving it intact" >&2
    else
      echo "ci-release: could not verify draft state for release $id ($version); refusing to delete" >&2
    fi
  fi
  exit "$rc"
}

release_json="$(
  jq -n --arg tag "$version" --arg sha "$sha" --arg body "$notes" \
    '{tag_name: $tag, target_commitish: $sha, name: $tag, body: $body, draft: true}' \
    | gh api --method POST "repos/$GITHUB_REPOSITORY/releases" --input -
)"
draft_id="$(printf '%s' "$release_json" | jq -er '.id | select(type == "number")')"
if [[ ! "$draft_id" =~ ^[0-9]+$ ]]; then
  echo "ci-release: unexpected release id from GitHub API: $draft_id" >&2
  draft_id=""
  exit 1
fi
trap 'cleanup_draft $?' ERR
trap 'cleanup_draft 130' INT
trap 'cleanup_draft 143' TERM

upload_url="$(printf '%s' "$release_json" | jq -er '.upload_url | select(type == "string")')"
upload_url="${upload_url%%\{*}"
if [[ "$upload_url" != "https://uploads.github.com/repos/$GITHUB_REPOSITORY/releases/$draft_id/assets" ]]; then
  echo "ci-release: unexpected upload_url from GitHub API: $upload_url" >&2
  cleanup_draft 1
fi

for asset in "$dmg" "$dmg.sha256"; do
  asset_name="$(basename "$asset")"
  encoded_name="$(printf '%s' "$asset_name" | jq -sRr @uri)"
  asset_size="$(wc -c < "$asset" | tr -d '[:space:]')"
  gh api --method POST \
    -H "Content-Type: application/octet-stream" \
    -H "Content-Length: $asset_size" \
    --input "$asset" \
    "$upload_url?name=$encoded_name" >/dev/null
done

publish_json="$(
  gh api --method PATCH "repos/$GITHUB_REPOSITORY/releases/$draft_id" -F draft=false
)"
published_state="$(
  printf '%s' "$publish_json" \
    | jq -r --arg id "$draft_id" 'if .id == ($id | tonumber) and .draft == false then "published" else "ambiguous" end' 2>/dev/null \
    || echo "ambiguous"
)"
if [[ "$published_state" != "published" ]]; then
  echo "ci-release: ambiguous publish response for release $draft_id ($version); leaving release intact" >&2
  draft_id=""
  trap - ERR INT TERM
  exit 1
fi

draft_id=""
trap - ERR INT TERM

echo "ci-release: published https://github.com/$GITHUB_REPOSITORY/releases/tag/$version"
