#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
script_under_test="${CI_RELEASE_SCRIPT:-$root/scripts/ci-release.sh}"
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_NOSYSTEM=1
passed=0
failed=0

assert_eq() {
  local got="$1" want="$2" msg="$3"
  [[ "$got" == "$want" ]] && return 0
  printf '  assertion failed (%s): got=%q want=%q\n' "$msg" "$got" "$want" >&2
  return 1
}

assert_contains() {
  local haystack="$1" needle="$2" msg="$3"
  [[ "$haystack" == *"$needle"* ]] && return 0
  printf '  assertion failed (%s): expected %q in:\n%s\n' "$msg" "$needle" "$haystack" >&2
  return 1
}

assert_not_contains() {
  local haystack="$1" needle="$2" msg="$3"
  [[ "$haystack" != *"$needle"* ]] && return 0
  printf '  assertion failed (%s): did not expect %q in:\n%s\n' "$msg" "$needle" "$haystack" >&2
  return 1
}

setup_fixture() {
  local dir
  dir="$(mktemp -d)"
  mkdir -p "$dir/repo/scripts" "$dir/bin"
  cp "$script_under_test" "$dir/repo/scripts/ci-release.sh"
  chmod +x "$dir/repo/scripts/ci-release.sh"

  cat > "$dir/repo/scripts/release.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$RELEASE_DIR"
printf 'fake-dmg-%s\n' "$RELEASE_VERSION" > "$RELEASE_DIR/Dive_${RELEASE_VERSION}.dmg"
EOF
  chmod +x "$dir/repo/scripts/release.sh"

  cat > "$dir/bin/git-cliff" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  *"--unreleased --context"*) printf '[{"commits":[{"id":"1"}]}]\n' ;;
  *"--bumped-version"*) printf 'v0.1.68\n' ;;
  *"--unreleased --tag"*) printf '### Features\n\n- Mock release\n' ;;
  *) echo "unexpected git-cliff args: $*" >&2; exit 96 ;;
esac
EOF
  chmod +x "$dir/bin/git-cliff"

  cat > "$dir/bin/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "gh $*" >> "$MOCK_LOG"

if [[ "${1:-}" != "api" ]]; then
  echo "unexpected gh subcommand: $*" >&2
  exit 98
fi
shift

method="GET"
input_file=""
endpoint=""
while (( $# > 0 )); do
  case "$1" in
    --method|-X) method="$2"; shift 2 ;;
    --input) input_file="$2"; shift 2 ;;
    -H|--header|-F|--field|-f|--raw-field) shift 2 ;;
    -i|--include|--silent) shift ;;
    *) endpoint="$1"; shift ;;
  esac
done

draft_id="${MOCK_DRAFT_ID:-424242}"

if [[ "$method" == "GET" && "$endpoint" == *"/releases/tags/"* ]]; then
  echo "HTTP/2.0 404 Not Found"
  echo ""
  echo '{"message":"Not Found"}'
  exit 1
fi

if [[ "$method" == "POST" && "$endpoint" == "repos/$GITHUB_REPOSITORY/releases" ]]; then
  [[ "$input_file" != "-" ]] || cat >/dev/null
  jq -n --argjson id "$draft_id" --arg upload_url "$MOCK_UPLOAD_URL" \
    '{id: $id, draft: true, upload_url: $upload_url}'
  exit 0
fi

if [[ "$method" == "GET" && "$endpoint" == "repos/$GITHUB_REPOSITORY/releases/$draft_id" ]]; then
  case "$MOCK_GET_STATE" in
    draft) printf '{"id":%s,"draft":true}\n' "$draft_id"; exit 0 ;;
    published) printf '{"id":%s,"draft":false}\n' "$draft_id"; exit 0 ;;
    ambiguous) printf '{"id":%s}\n' "$draft_id"; exit 0 ;;
    error) echo "mock gh get error" >&2; exit 1 ;;
    *) echo "unknown MOCK_GET_STATE: $MOCK_GET_STATE" >&2; exit 95 ;;
  esac
fi

if [[ "$method" == "DELETE" && "$endpoint" == "repos/$GITHUB_REPOSITORY/releases/$draft_id" ]]; then
  exit 0
fi

echo "unexpected gh api call: $method $endpoint" >&2
exit 97
EOF
  chmod +x "$dir/bin/gh"

  git -C "$dir/repo" init -q -b main
  git -C "$dir/repo" config user.name "Test User"
  git -C "$dir/repo" config user.email "test@example.com"
  echo "base" > "$dir/repo/file.txt"
  git -C "$dir/repo" add file.txt
  git -C "$dir/repo" commit -q -m "feat: initial"
  git -C "$dir/repo" tag v0.1.67
  echo "next" >> "$dir/repo/file.txt"
  git -C "$dir/repo" commit -q -am "feat: next release"

  printf '%s\n' "$dir"
}

run_mismatch_case() {
  local name="$1" upload_url="$2" get_state="$3" expect_delete="$4" expect_msg="$5"
  local dir out log stripped_url rc=0
  dir="$(setup_fixture)"
  trap "rm -rf $(printf '%q' "$dir")" EXIT

  out="$(
    env PATH="$dir/bin:$PATH" \
      GITHUB_REPOSITORY="loon-rocks/dive-desktop" \
      GH_TOKEN="mock-token" \
      MOCK_LOG="$dir/gh.log" \
      MOCK_DRAFT_ID="424242" \
      MOCK_UPLOAD_URL="$upload_url" \
      MOCK_GET_STATE="$get_state" \
      bash "$dir/repo/scripts/ci-release.sh" 2>&1
  )" || rc=$?
  log="$(cat "$dir/gh.log" 2>/dev/null || true)"
  stripped_url="${upload_url%%\{*}"

  assert_eq "$rc" "1" "$name: nonzero exit status" || return 1
  assert_contains "$out" "unexpected upload_url" "$name: strict URL rejection message" || return 1
  assert_not_contains "$log" "assets?name=" "$name: no asset upload" || return 1
  assert_not_contains "$log" "application/octet-stream" "$name: no upload headers" || return 1
  assert_not_contains "$log" "$stripped_url" "$name: never called unexpected upload_url" || return 1
  assert_not_contains "$log" "PATCH" "$name: no publish" || return 1
  assert_not_contains "$log" "gh release " "$name: no tag-based release command" || return 1
  assert_contains "$log" "gh api repos/loon-rocks/dive-desktop/releases/424242" "$name: verified release state by ID" || return 1

  if [[ "$expect_delete" == "yes" ]]; then
    assert_contains "$log" "gh api --method DELETE repos/loon-rocks/dive-desktop/releases/424242" "$name: deleted verified draft" || return 1
  else
    assert_not_contains "$log" "DELETE" "$name: preserved release without deleting" || return 1
  fi

  if [[ -n "$expect_msg" ]]; then
    assert_contains "$out" "$expect_msg" "$name: cleanup status message" || return 1
  fi
}

run_case() {
  local name="$1"
  shift
  if ( "$@" ); then
    passed=$((passed + 1))
    printf 'PASS: %s\n' "$name"
  else
    failed=$((failed + 1))
    printf 'FAIL: %s\n' "$name" >&2
  fi
}

run_case "unexpected upload_url deletes verified draft without uploading" \
  run_mismatch_case \
    "verified-draft" \
    "https://evil.example.com/repos/loon-rocks/dive-desktop/releases/424242/assets{?name,label}" \
    "draft" \
    "yes" \
    ""

run_case "unexpected upload_url preserves published release without uploading" \
  run_mismatch_case \
    "published-release" \
    "https://evil.example.com/repos/loon-rocks/dive-desktop/releases/424242/assets{?name,label}" \
    "published" \
    "no" \
    "already published"

run_case "unexpected upload_url preserves unverifiable release on GET error" \
  run_mismatch_case \
    "get-error" \
    "https://uploads.github.com/repos/loon-rocks/dive-desktop/releases/999999/assets{?name,label}" \
    "error" \
    "no" \
    "refusing to delete"

run_case "unexpected upload_url preserves unverifiable release on ambiguous state" \
  run_mismatch_case \
    "ambiguous-state" \
    "https://uploads.github.com/repos/other-org/dive-desktop/releases/424242/assets{?name,label}" \
    "ambiguous" \
    "no" \
    "refusing to delete"

printf 'Summary: %d passed, %d failed\n' "$passed" "$failed"
(( failed == 0 ))
