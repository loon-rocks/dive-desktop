#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

for name in FORGEJO_SERVER_URL FORGEJO_REPOSITORY FORGEJO_TOKEN; do
  [[ -n "${!name:-}" ]] || { echo "ci-release: $name is not set" >&2; exit 1; }
done

sha="$(git rev-parse HEAD)"
released="$(git tag --list 'v[0-9]*' --contains "$sha")"
if [[ -n "$released" ]]; then
  echo "ci-release: $sha is already in $(echo "$released" | head -1); nothing to release"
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
echo "ci-release: releasing $version ($releasable commits)"

out="$root/out"
rm -rf "$out"
RELEASE_VERSION="${version#v}" RELEASE_DIR="$out" "$root/scripts/release.sh"

dmg="$(ls "$out"/*.dmg)"
(cd "$out" && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256")

api="$FORGEJO_SERVER_URL/api/v1/repos/$FORGEJO_REPOSITORY"
auth=(-H "Authorization: token $FORGEJO_TOKEN")

id="$(jq -n --arg tag "$version" --arg sha "$sha" --arg body "$notes" \
  '{tag_name: $tag, target_commitish: $sha, name: $tag, body: $body, draft: true}' \
  | curl -fsS "${auth[@]}" -H "Content-Type: application/json" -d @- "$api/releases" | jq -r .id)"

drop_draft() {
  curl -fsS "${auth[@]}" -X DELETE "$api/releases/$id" >/dev/null || true
}
trap drop_draft ERR

for asset in "$dmg" "$dmg.sha256"; do
  curl -fsS "${auth[@]}" -F "attachment=@$asset" "$api/releases/$id/assets?name=$(basename "$asset")" >/dev/null
done

curl -fsS "${auth[@]}" -H "Content-Type: application/json" -X PATCH -d '{"draft": false}' "$api/releases/$id" >/dev/null
trap - ERR

echo "ci-release: published $FORGEJO_SERVER_URL/$FORGEJO_REPOSITORY/releases/tag/$version"
