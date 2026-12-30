#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
script_under_test="${CI_RELEASE_SCRIPT:-$root/scripts/ci-release.sh}"
release_script_under_test="${RELEASE_SCRIPT:-$root/scripts/release.sh}"
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_NOSYSTEM=1
export DIVE_SECRET_STORE=none
while IFS= read -r var; do
  [[ -n "$var" ]] && unset "$var"
done < <(compgen -e MOCK_ || true)
passed=0
failed=0

cleanup_dir() {
  local dir="${1:-}"
  [[ -n "$dir" && -d "$dir" ]] || return 0
  rm -rf "$dir"
}

assert_no_staging_dirs() {
  local out_dir="$1" msg="$2"
  [[ -d "$out_dir" ]] || return 0
  local leftover
  leftover="$(find "$out_dir" -maxdepth 1 -name '.release-stage.*' 2>/dev/null || true)"
  if [[ -n "$leftover" ]]; then
    printf '  assertion failed (%s): leftover staging dirs found:\n%s\n' "$msg" "$leftover" >&2
    return 1
  fi
}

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
  set -euo pipefail
  local dir
  dir="$(mktemp -d)"
  [[ -n "$dir" && -d "$dir" ]] || { echo "setup_fixture: mktemp failed" >&2; return 1; }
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
  [[ -n "$dir" && -d "$dir" ]] || return 1
  trap "cleanup_dir $(printf '%q' "$dir")" EXIT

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
  local name="$1" rc=0
  shift
  set +e
  (
    set -euo pipefail
    "$@"
  )
  rc=$?
  set -e
  if (( rc == 0 )); then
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

setup_notarization_fixture() {
  set -euo pipefail
  local dir
  dir="$(mktemp -d)"
  [[ -n "$dir" && -d "$dir" ]] || { echo "setup_notarization_fixture: mktemp failed" >&2; return 1; }
  mkdir -p "$dir/repo/scripts" "$dir/repo/crates/app/icons" "$dir/bin" "$dir/target"
  cp "$script_under_test" "$dir/repo/scripts/ci-release.sh"
  cp "$release_script_under_test" "$dir/repo/scripts/release.sh"
  chmod +x "$dir/repo/scripts/ci-release.sh" "$dir/repo/scripts/release.sh"
  printf 'fake-icns\n' > "$dir/repo/crates/app/icons/icon.icns"

  cat > "$dir/bin/git-cliff" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  *"--unreleased --context"*) printf '[{"commits":[{"id":"1"}]}]\n' ;;
  *"--bumped-version"*) printf 'v0.1.68\n' ;;
  *"--unreleased --tag"*) printf '### Fixes\n\n- Mock fix\n' ;;
  *) echo "unexpected git-cliff args: $*" >&2; exit 96 ;;
esac
EOF
  chmod +x "$dir/bin/git-cliff"

  cat > "$dir/bin/security" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "security $*" >> "$MOCK_LOG"
printf '  1) 0123456789ABCDEF "%s"\n' "$APPLE_SIGNING_IDENTITY"
EOF
  chmod +x "$dir/bin/security"

  cat > "$dir/bin/cargo" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "cargo $1 $2" >> "$MOCK_LOG"
bundle="$CARGO_TARGET_DIR/release/bundle"
mkdir -p "$bundle/macos/Dive.app" "$bundle/dmg"
printf 'signed-dmg-initial-%s\n' "${RELEASE_VERSION:-0.1.0}" > "$bundle/dmg/Dive_${RELEASE_VERSION:-0.1.0}_aarch64.dmg"
EOF
  chmod +x "$dir/bin/cargo"

  cat > "$dir/bin/codesign" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
target="${!#}"
echo "codesign ${*:1:$#-1} $(basename "$target")" >> "$MOCK_LOG"
EOF
  chmod +x "$dir/bin/codesign"

  cat > "$dir/bin/osascript" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
target="${!#}"
echo "osascript set-icon $(basename "$target")" >> "$MOCK_LOG"
EOF
  chmod +x "$dir/bin/osascript"

  cat > "$dir/bin/xcrun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in
  notarytool)
    shift
    subcmd="${1:-}"
    shift || true
    [[ "$subcmd" == "submit" ]] || { echo "unexpected notarytool subcommand: $subcmd" >&2; exit 94; }
    dmg_path=""
    got_apple_id=""
    got_password=""
    got_team_id=""
    got_wait="no"
    got_format=""
    while (( $# > 0 )); do
      case "$1" in
        --apple-id) got_apple_id="$2"; shift 2 ;;
        --password) got_password="$2"; shift 2 ;;
        --team-id) got_team_id="$2"; shift 2 ;;
        --wait) got_wait="yes"; shift ;;
        -f|--output-format) got_format="$2"; shift 2 ;;
        *) dmg_path="$1"; shift ;;
      esac
    done
    [[ -n "$dmg_path" && -f "$dmg_path" ]] || { echo "missing dmg path for notarytool submit: $dmg_path" >&2; exit 93; }
    [[ "$(basename "$dmg_path")" == "Dive_0.1.68.dmg" ]] || { echo "unexpected dmg basename: $dmg_path" >&2; exit 93; }
    [[ "$got_apple_id" == "$EXPECTED_APPLE_ID" ]] || { echo "wrong --apple-id: $got_apple_id" >&2; exit 92; }
    [[ "$got_password" == "$EXPECTED_APPLE_PASSWORD" ]] || { echo "wrong --password" >&2; exit 91; }
    [[ "$got_team_id" == "$EXPECTED_APPLE_TEAM_ID" ]] || { echo "wrong --team-id: $got_team_id" >&2; exit 90; }
    [[ "$got_wait" == "yes" ]] || { echo "missing --wait" >&2; exit 89; }
    [[ "$got_format" == "json" ]] || { echo "unexpected --output-format: $got_format" >&2; exit 89; }
    echo "xcrun notarytool submit $(basename "$dmg_path") --wait --output-format $got_format" >> "$MOCK_LOG"
    if [[ -n "${MOCK_NOTARY_STDOUT:-}" ]]; then
      printf '%s\n' "$MOCK_NOTARY_STDOUT"
    fi
    exit "${MOCK_NOTARY_EXIT:-0}"
    ;;
  stapler)
    shift
    subcmd="${1:-}"
    target="${2:-}"
    base="$(basename "$target")"
    echo "xcrun stapler $subcmd $base" >> "$MOCK_LOG"
    case "$subcmd" in
      staple)
        [[ "$base" == "Dive_0.1.68.dmg" && -f "$target" ]] || { echo "unexpected stapler staple target: $target" >&2; exit 88; }
        if (( ${MOCK_STAPLE_EXIT:-0} != 0 )); then
          echo "mock stapler staple error" >&2
          exit "$MOCK_STAPLE_EXIT"
        fi
        printf 'stapled-ticket\n' >> "$target"
        ;;
      validate)
        if [[ "$base" == "Dive.app" ]]; then
          [[ -d "$target" ]] || { echo "stapler validate app target missing: $target" >&2; exit 88; }
          if (( ${MOCK_VALIDATE_APP_EXIT:-0} != 0 )); then
            echo "mock stapler validate app error" >&2
            exit "$MOCK_VALIDATE_APP_EXIT"
          fi
          exit 0
        fi
        if [[ "$base" == "Dive_0.1.68.dmg" ]]; then
          [[ -f "$target" ]] || { echo "stapler validate dmg target missing: $target" >&2; exit 88; }
          if (( ${MOCK_VALIDATE_DMG_EXIT:-0} != 0 )); then
            echo "mock stapler validate dmg error" >&2
            exit "$MOCK_VALIDATE_DMG_EXIT"
          fi
          exit 0
        fi
        echo "unexpected stapler validate target: $target" >&2
        exit 88
        ;;
      *)
        echo "unexpected stapler subcommand: $subcmd" >&2
        exit 88
        ;;
    esac
    ;;
  *)
    echo "unexpected xcrun tool: $*" >&2
    exit 87
    ;;
esac
EOF
  chmod +x "$dir/bin/xcrun"

  cat > "$dir/bin/spctl" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
(( $# >= 2 )) || { echo "unexpected spctl args: $*" >&2; exit 84; }
target="${!#}"
base="$(basename "$target")"
flags="${*:1:$#-1}"
echo "spctl $flags $base" >> "$MOCK_LOG"
if [[ "$base" == "Dive.app" ]]; then
  [[ -d "$target" ]] || { echo "spctl app target missing: $target" >&2; exit 85; }
  [[ "$flags" == "--assess --type execute --verbose=2" ]] || { echo "unexpected spctl app flags: $flags" >&2; exit 86; }
  if (( ${MOCK_SPCTL_APP_EXIT:-0} != 0 )); then
    echo "mock spctl app error" >&2
    exit "$MOCK_SPCTL_APP_EXIT"
  fi
  exit 0
fi
if [[ "$base" == "Dive_0.1.68.dmg" ]]; then
  [[ -f "$target" ]] || { echo "spctl dmg target missing: $target" >&2; exit 85; }
  [[ "$flags" == "--assess --type open --context context:primary-signature --verbose=2" ]] || { echo "unexpected spctl dmg flags: $flags" >&2; exit 86; }
  if (( ${MOCK_SPCTL_DMG_EXIT:-0} != 0 )); then
    echo "mock spctl dmg error" >&2
    exit "$MOCK_SPCTL_DMG_EXIT"
  fi
  exit 0
fi
echo "unexpected spctl target: $target (flags: $flags)" >&2
exit 84
EOF
  chmod +x "$dir/bin/spctl"

  cat > "$dir/bin/shasum" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "shasum $*" >> "$MOCK_LOG"
exec /usr/bin/shasum "$@"
EOF
  chmod +x "$dir/bin/shasum"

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

draft_id="424242"

if [[ "$method" == "GET" && "$endpoint" == *"/releases/tags/"* ]]; then
  echo "HTTP/2.0 404 Not Found"
  echo ""
  echo '{"message":"Not Found"}'
  exit 1
fi

if [[ "$method" == "POST" && "$endpoint" == "repos/$GITHUB_REPOSITORY/releases" ]]; then
  [[ "$input_file" != "-" ]] || cat >/dev/null
  jq -n --argjson id "$draft_id" \
    --arg upload_url "https://uploads.github.com/repos/$GITHUB_REPOSITORY/releases/$draft_id/assets{?name,label}" \
    '{id: $id, draft: true, upload_url: $upload_url}'
  exit 0
fi

if [[ "$method" == "POST" && "$endpoint" == "https://uploads.github.com/repos/$GITHUB_REPOSITORY/releases/$draft_id/assets?name="* ]]; then
  printf '{"state":"uploaded"}\n'
  exit 0
fi

if [[ "$method" == "PATCH" && "$endpoint" == "repos/$GITHUB_REPOSITORY/releases/$draft_id" ]]; then
  printf '{"id":%s,"draft":false}\n' "$draft_id"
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
  git -C "$dir/repo" commit -q -am "fix: notarize dmg"

  printf '%s\n' "$dir"
}

run_notarization_env() {
  local dir="$1"
  shift
  env PATH="$dir/bin:$PATH" \
    CARGO_TARGET_DIR="$dir/target" \
    GITHUB_REPOSITORY="loon-rocks/dive-desktop" \
    GH_TOKEN="mock-token" \
    APPLE_SIGNING_IDENTITY="Developer ID Application: Test Team (TEAM123456)" \
    APPLE_ID="release-bot@example.com" \
    APPLE_PASSWORD="super-secret-app-password-1234" \
    APPLE_TEAM_ID="TEAM123456" \
    EXPECTED_APPLE_ID="release-bot@example.com" \
    EXPECTED_APPLE_PASSWORD="super-secret-app-password-1234" \
    EXPECTED_APPLE_TEAM_ID="TEAM123456" \
    MOCK_LOG="$dir/events.log" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT="" \
    MOCK_STAPLE_EXIT=0 \
    MOCK_VALIDATE_APP_EXIT=0 \
    MOCK_VALIDATE_DMG_EXIT=0 \
    MOCK_SPCTL_APP_EXIT=0 \
    MOCK_SPCTL_DMG_EXIT=0 \
    "$@" \
    bash "$dir/repo/scripts/ci-release.sh" 2>&1
}

line_index() {
  local file="$1" needle="$2"
  { grep -nF -- "$needle" "$file" || true; } | head -n 1 | cut -d: -f1
}

assert_order() {
  local file="$1" first="$2" second="$3" msg="$4"
  local i1 i2
  i1="$(line_index "$file" "$first")"
  i2="$(line_index "$file" "$second")"
  if [[ -z "$i1" ]]; then
    printf '  assertion failed (%s): missing first event %q\n' "$msg" "$first" >&2
    return 1
  fi
  if [[ -z "$i2" ]]; then
    printf '  assertion failed (%s): missing second event %q\n' "$msg" "$second" >&2
    return 1
  fi
  if (( i1 >= i2 )); then
    printf '  assertion failed (%s): expected %q (line %s) before %q (line %s)\n' "$msg" "$first" "$i1" "$second" "$i2" >&2
    return 1
  fi
}

test_notarization_happy_path() {
  local dir out rc=0 expected_sha actual_sha
  dir="$(setup_notarization_fixture)"
  [[ -n "$dir" && -d "$dir" ]] || return 1
  trap "cleanup_dir $(printf '%q' "$dir")" EXIT

  out="$(
    run_notarization_env "$dir" \
      MOCK_NOTARY_EXIT=0 \
      MOCK_NOTARY_STDOUT='{"id":"sub-001","message":"Processing complete","status":"Accepted"}'
  )" || rc=$?

  assert_eq "$rc" "0" "happy-path: exit 0" || return 1
  assert_not_contains "$out" "super-secret-app-password-1234" "happy-path: never logs APPLE_PASSWORD" || return 1

  assert_order "$dir/events.log" "cargo tauri" "codesign --verify --deep --strict Dive.app" "app codesign after build" || return 1
  assert_order "$dir/events.log" "codesign --verify --deep --strict Dive.app" "spctl --assess --type execute --verbose=2 Dive.app" "app spctl after codesign" || return 1
  assert_order "$dir/events.log" "spctl --assess --type execute --verbose=2 Dive.app" "xcrun stapler validate Dive.app" "app stapler validate after app spctl" || return 1
  assert_order "$dir/events.log" "osascript set-icon Dive_0.1.68.dmg" "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" "notarytool submit after final DMG icon" || return 1
  assert_order "$dir/events.log" "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" "xcrun stapler staple Dive_0.1.68.dmg" "stapler staple after notarytool submit" || return 1
  assert_order "$dir/events.log" "xcrun stapler staple Dive_0.1.68.dmg" "xcrun stapler validate Dive_0.1.68.dmg" "stapler validate after stapler staple" || return 1
  assert_order "$dir/events.log" "xcrun stapler validate Dive_0.1.68.dmg" "spctl --assess --type open --context context:primary-signature --verbose=2 Dive_0.1.68.dmg" "spctl assess after stapler validate" || return 1
  assert_order "$dir/events.log" "spctl --assess --type open --context context:primary-signature --verbose=2 Dive_0.1.68.dmg" "shasum -a 256 Dive_0.1.68.dmg" "shasum after spctl assess" || return 1
  assert_order "$dir/events.log" "shasum -a 256 Dive_0.1.68.dmg" "gh api --method POST repos/loon-rocks/dive-desktop/releases" "draft creation after shasum" || return 1
  assert_order "$dir/events.log" "gh api --method POST repos/loon-rocks/dive-desktop/releases" "assets?name=Dive_0.1.68.dmg" "dmg upload after draft creation" || return 1
  assert_order "$dir/events.log" "assets?name=Dive_0.1.68.dmg.sha256" "gh api --method PATCH repos/loon-rocks/dive-desktop/releases/424242" "publish after uploads" || return 1

  expected_sha="$(/usr/bin/shasum -a 256 "$dir/repo/out/Dive_0.1.68.dmg" | awk '{print $1}')"
  actual_sha="$(awk '{print $1}' "$dir/repo/out/Dive_0.1.68.dmg.sha256")"
  assert_eq "$actual_sha" "$expected_sha" "happy-path: checksum matches stapled DMG" || return 1
  assert_contains "$(cat "$dir/repo/out/Dive_0.1.68.dmg")" "stapled-ticket" "happy-path: published DMG contains stapled ticket" || return 1
  assert_no_staging_dirs "$dir/repo/out" "happy-path: no leftover staging dirs" || return 1
}

run_notarization_failure_case() {
  local name="$1" expected_rc="$2" expected_event="$3" expected_diag="$4" forbidden_event="$5"
  shift 5
  local dir out log rc=0
  dir="$(setup_notarization_fixture)"
  [[ -n "$dir" && -d "$dir" ]] || return 1
  trap "cleanup_dir $(printf '%q' "$dir")" EXIT

  out="$(run_notarization_env "$dir" "$@")" || rc=$?
  log="$(cat "$dir/events.log" 2>/dev/null || true)"

  assert_eq "$rc" "$expected_rc" "$name: expected exit status" || return 1
  assert_not_contains "$out" "super-secret-app-password-1234" "$name: never logs APPLE_PASSWORD" || return 1
  assert_contains "$log" "$expected_event" "$name: reached intended failure event" || return 1
  assert_contains "$out" "$expected_diag" "$name: emitted specific diagnostic" || return 1
  if [[ -n "$forbidden_event" ]]; then
    assert_not_contains "$log" "$forbidden_event" "$name: did not proceed past failed step" || return 1
  fi
  assert_not_contains "$log" "shasum " "$name: never runs shasum on failure" || return 1
  assert_not_contains "$log" "gh api --method POST" "$name: never creates draft or uploads on failure" || return 1
  assert_not_contains "$log" "gh api --method PATCH" "$name: never publishes on failure" || return 1
  if [[ -e "$dir/repo/out/Dive_0.1.68.dmg.sha256" ]]; then
    printf '  assertion failed (%s): checksum file must not exist on failure\n' "$name" >&2
    return 1
  fi
  if [[ -e "$dir/repo/out/Dive_0.1.68.dmg" ]]; then
    printf '  assertion failed (%s): unverified DMG must not remain in out/ on failure\n' "$name" >&2
    return 1
  fi
  assert_no_staging_dirs "$dir/repo/out" "$name: no leftover staging dirs" || return 1
}

run_case "release:ci notarizes, staples, validates, and assesses DMG before checksum and publish" \
  test_notarization_happy_path

run_case "notarytool status Invalid fails closed before staple, checksum, or publish" \
  run_notarization_failure_case \
    "notary-invalid" "1" \
    "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" \
    "DMG notarization rejected: status=Invalid id=sub-invalid" \
    "xcrun stapler staple" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-invalid","message":"Processing complete","status":"Invalid"}'

run_case "notarytool status Rejected fails closed before staple, checksum, or publish" \
  run_notarization_failure_case \
    "notary-rejected" "1" \
    "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" \
    "DMG notarization rejected: status=Rejected id=sub-rejected" \
    "xcrun stapler staple" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-rejected","message":"Processing complete","status":"Rejected"}'

run_case "notarytool malformed JSON fails closed before staple, checksum, or publish" \
  run_notarization_failure_case \
    "notary-malformed-json" "1" \
    "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" \
    "DMG notarization rejected: status=unknown" \
    "xcrun stapler staple" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='not-json'

run_case "notarytool missing status field fails closed before staple, checksum, or publish" \
  run_notarization_failure_case \
    "notary-missing-status" "1" \
    "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" \
    "DMG notarization rejected: status=unknown id=sub-nostatus" \
    "xcrun stapler staple" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-nostatus","message":"Processing complete"}'

run_case "notarytool nonzero exit fails closed even if stdout claims Accepted" \
  run_notarization_failure_case \
    "notary-nonzero-exit" "7" \
    "xcrun notarytool submit Dive_0.1.68.dmg --wait --output-format json" \
    "DMG notarization failed (exit 7)" \
    "xcrun stapler staple" \
    MOCK_NOTARY_EXIT=7 \
    MOCK_NOTARY_STDOUT='{"id":"sub-err","message":"error","status":"Accepted"}'

run_case "stapler staple failure fails closed before validate, spctl, checksum, or publish" \
  run_notarization_failure_case \
    "stapler-staple-fail" "65" \
    "xcrun stapler staple Dive_0.1.68.dmg" \
    "mock stapler staple error" \
    "xcrun stapler validate Dive_0.1.68.dmg" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-ok","message":"Processing complete","status":"Accepted"}' \
    MOCK_STAPLE_EXIT=65

run_case "stapler validate failure on DMG fails closed before spctl, checksum, or publish" \
  run_notarization_failure_case \
    "stapler-validate-dmg-fail" "65" \
    "xcrun stapler validate Dive_0.1.68.dmg" \
    "mock stapler validate dmg error" \
    "spctl --assess --type open" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-ok","message":"Processing complete","status":"Accepted"}' \
    MOCK_VALIDATE_DMG_EXIT=65

run_case "spctl open assessment failure on DMG fails closed before checksum or publish" \
  run_notarization_failure_case \
    "spctl-dmg-fail" "3" \
    "spctl --assess --type open --context context:primary-signature --verbose=2 Dive_0.1.68.dmg" \
    "mock spctl dmg error" \
    "" \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-ok","message":"Processing complete","status":"Accepted"}' \
    MOCK_SPCTL_DMG_EXIT=3

run_case "app spctl execute assessment failure still fails closed before app stapler, DMG notarization, or publish" \
  run_notarization_failure_case \
    "spctl-app-fail" "3" \
    "spctl --assess --type execute --verbose=2 Dive.app" \
    "mock spctl app error" \
    "xcrun stapler validate Dive.app" \
    MOCK_SPCTL_APP_EXIT=3 \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-ok","message":"Processing complete","status":"Accepted"}'

run_case "app stapler validate failure still fails closed before DMG notarization or publish" \
  run_notarization_failure_case \
    "stapler-validate-app-fail" "65" \
    "xcrun stapler validate Dive.app" \
    "mock stapler validate app error" \
    "xcrun notarytool submit" \
    MOCK_VALIDATE_APP_EXIT=65 \
    MOCK_NOTARY_EXIT=0 \
    MOCK_NOTARY_STDOUT='{"id":"sub-ok","message":"Processing complete","status":"Accepted"}'

printf 'Summary: %d passed, %d failed\n' "$passed" "$failed"
(( failed == 0 ))
