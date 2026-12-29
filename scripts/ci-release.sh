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
  echo "ci-release: $sha is already in $(printf '%s\n' "$released" | head -n 1); nothing to release"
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

shopt -s nullglob
dmgs=("$out"/*.dmg)
shopt -u nullglob
if (( ${#dmgs[@]} != 1 )); then
  echo "ci-release: expected 1 DMG in $out, found ${#dmgs[@]}" >&2
  exit 1
fi
dmg="${dmgs[0]}"
(cd "$out" && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256")

notes_file="$out/notes.md"
printf '%s\n' "$notes" > "$notes_file"

gh release create "$version" --repo "$GITHUB_REPOSITORY" \
  --draft --target "$sha" --title "$version" --notes-file "$notes_file" >/dev/null

drop_draft() {
  gh release delete "$version" --repo "$GITHUB_REPOSITORY" --yes >/dev/null 2>&1 || true
}
trap drop_draft ERR

gh release upload "$version" --repo "$GITHUB_REPOSITORY" "$dmg" "$dmg.sha256" >/dev/null
gh release edit "$version" --repo "$GITHUB_REPOSITORY" --draft=false >/dev/null
trap - ERR

echo "ci-release: published https://github.com/$GITHUB_REPOSITORY/releases/tag/$version"
