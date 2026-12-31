# Dive

A desktop app for [Dive](https://github.com/loon-rocks/dive). It runs Dive's engine in-process (`dive-runtime`) over the same files the `dive` CLI reads: a project's `./.dive` layered over `~/.config/dive`.

## What it does

- **Chats:** talk to any agent in the workspace.
  - Replies stream in; Stop finishes the tool call in flight and then stops.
  - Questions from a plan's `ask` steps show inline.
  - Sessions are the CLI's sessions.
- **Agents:** browse every agent with its handoff and subagent network, details and YAML, and start a session with any of them.
- **Plans:** browse plans, with YAML, a step outline, validation and the agents that use each one.
- **Tools:**
  - browse user, pack, MCP and built-in tools, and try any of them;
  - connect, inspect and remove MCP servers. Servers connect only when opened.
- **Packs:** see installed packs and their requirements; install from the loon-rocks/packs registry or a git URL; update and remove.
- **Settings:** appearance (System, Light, Dark), seven built-in light and dark themes each, and custom themes, models, providers, config layers, and secrets (environment, then macOS Keychain).
- **Everywhere:**
  - ⌘K jumps to any section, agent, plan, tool or session;
  - ⌘B and ⌥⌘B hide the side panes;
  - the workspace switcher opens any project folder, with `~/.config/dive` as the default.

## Run it

```bash
mise install            # Rust 1.94 + wasm32, Tauri CLI, Trunk
mise run dev            # the app with the UI hot-reloading
mise run build          # Dive.app (unsigned) in the shared target dir
mise run test           # full workspace, CI workflow, and release-script tests (never touches the Keychain)
mise run test:portable  # portable crate tests (loon-dive-ipc, loon-dive-ui) and CI routing/gate tests
mise run test:native    # macOS-native app crate tests (loon-dive) and release-script regressions
mise run lint           # fmt, workspace clippy, wasm32 UI clippy, and the colour-token check
mise run lint:portable  # fmt, portable crate clippy, wasm32 UI clippy, and the colour-token check
mise run lint:native    # macOS-native clippy for loon-dive
mise run shots          # PNGs of every screen in light and dark, in target/shots (macOS)
```

`mise run dev`, `mise run build` and `mise run shots` can't run at the same time, because they all use the UI's `dist/`.

For a stable Keychain identity across rebuilds, set `DIVE_DEV_SIGN_IDENTITY` in `mise.local.toml` to your Apple Development certificate (`security find-identity -v -p codesigning` lists it). `mise run dev` and `mise run build` then sign with it.

## CI and Releases

CI lives in a single workflow, `.github/workflows/ci.yaml`, triggered on every PR, push to `main`, and manual dispatch (no workflow-level path filters). Checks are split between Ubuntu 24.04 and macOS 15, gated by a single Ubuntu `check` job:

| Job | Runner | What it runs | When it runs |
|---|---|---|---|
| `routing` | `ubuntu-24.04` | Read-only merge-base diff classifier (`scripts/ci-route.py`, including deletions and both sides of renames) | Every run |
| `portable` | `ubuntu-24.04` | `mise run lint:portable` (`cargo fmt --all --check`, `loon-dive-ipc` + `loon-dive-ui` Clippy, `wasm32-unknown-unknown` UI Clippy, `scripts/check-colours.sh`) and `mise run test:portable` (`loon-dive-ipc` 53 tests, `loon-dive-ui` 223 tests, `scripts/test-ci-workflow.py`) | Every run |
| `native` | `macos-15` | `mise run lint:native` (`loon-dive` Clippy) and `mise run test:native` (`loon-dive` 150 tests, `scripts/test-ci-release.sh`) | Always on `main` and manual dispatch; on PRs unless `routing` classifies every changed path as portable-only |
| `check` | `ubuntu-24.04` | Fail-closed merge gate (`scripts/ci-check-gate.py`, `if: always()`, `needs: [routing, portable, native]`) | Every run |
| `release` | `macos-15` | Signed, notarized, stapled, verified GitHub release (`mise run release:ci`) | Only after `check` succeeds on `push` or `workflow_dispatch` on `refs/heads/main` |

### Portable vs. macOS-only split

- **Moved to Ubuntu 24.04 (`portable`)**: workspace formatting, `wasm32-unknown-unknown` UI Clippy, `scripts/check-colours.sh`, CI routing/gate tests, and the `loon-dive-ipc` (53 unit tests) and `loon-dive-ui` (223 unit tests) crates. Both crates have zero platform-specific `cfg(target_os)` branches and resolve identical dependency and feature trees on `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin` (verified with `cargo tree --target` and identical test names/counts/results across both platforms).
- **Kept on macOS 15 (`native`)**: `crates/app` (`loon-dive`, 150 unit tests), which depends on Tauri 2 (`macos-private-api`), `objc2-*`, `window-vibrancy`, macOS `glass`/`snapshot` modules, and Keychain integration, plus `scripts/test-ci-release.sh` (which verifies macOS signing, `xcrun notarytool`, `xcrun stapler`, and `spctl` release gates) and real app/DMG packaging.
- **PR routing allowlist (`scripts/ci-route.py`)**: PRs may skip `native` only when every changed path (including deletions and both sides of renames) is explicitly proven portable: root `*.md`, `docs/**/*.md`, `tasks/**/*.md`, `crates/ui/src/**/*.rs`, or `crates/ui/styles/**/*.css`. Shared IPC (`crates/ipc/`), native app code (`crates/app/`), manifests (`Cargo.toml`), `Cargo.lock`, toolchains, workflows, `mise*`, build/release/packaging configs and scripts (`scripts/`, `cliff.toml`, `crates/ui/Trunk.toml`, `crates/ui/index.html`, `crates/ui/assets/`, `shots/`), mixed diffs, unknown paths, type changes, or incomplete/shallow diffs all fail closed and require `native`.
- **Required status check**: branch protection on `main` should require only the GitHub Actions `check` context from this workflow (not `native` or `release`), so portable-only PRs can merge without waiting on macOS while `check` still fails closed on any failure, cancellation, invalid/missing output, or unexpected skip.

Releases are cut by CI. On a push or manual dispatch on `main`, after `check` succeeds, the `release` job runs `mise run release:ci`, which checks the commits since the last `v*` tag. If any is `feat`, `fix`, `perf`, `refactor`, `revert` or breaking, it builds the next version, signs and notarizes `Dive.app`, then notarizes, staples, validates (`xcrun stapler validate`), and Gatekeeper-checks (`spctl --assess --type open --context context:primary-signature`) the final signed DMG before computing its `.sha256` and publishing a GitHub release with notes generated by git-cliff. Any signing, notarization, or verification failure aborts before checksumming or uploading. `chore`, `docs`, `ci`, `test` and `style` commits alone release nothing.

Versions come from the tags and stay below 1.0. A breaking commit (`feat!:` or a `BREAKING CHANGE:` footer) bumps the minor version, and everything else bumps the patch (`cliff.toml`, `[bump]`). CI refuses to produce 1.0; that release is cut by hand. The version is stamped into the build, so `version` in `crates/app/tauri.conf.json` stays `0.1.0` and only affects local builds.

CI reads `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` from Actions secrets, importing the Developer ID certificate into a temporary keychain (`$RUNNER_TEMP/signing.keychain-db`). CI runs with `MISE_ENV=ci`, so `mise.ci.toml` gives it its own `CARGO_TARGET_DIR` instead of graph's shared one.

### Local release builds

`mise run release` builds `Dive.app` and a DMG, signs both with a Developer ID Application certificate, notarizes and staples both `Dive.app` and the final DMG (`xcrun notarytool submit --wait` requiring `Accepted`, `xcrun stapler staple`, `xcrun stapler validate`), and verifies both with `spctl` (`--type execute` on the app, `--type open --context context:primary-signature` on the DMG) before moving the DMG to the Desktop (`RELEASE_DIR` changes where; `RELEASE_VERSION` overrides the version). `mise run release -- --universal` builds for Apple silicon and Intel together.

It needs the same four values in `mise.local.toml`. `APPLE_SIGNING_IDENTITY` must be a `Developer ID Application: …` certificate, and `APPLE_PASSWORD` is an app-specific password from account.apple.com.

The first run from a terminal asks to let it control Finder, which lays out the DMG window; allow it. Run without a terminal, it skips that layout and the DMG opens as a plain window.

## Logs

Dev builds copy everything the app prints, including panics and MCP servers' stderr, to `~/Library/Logs/cool.davis.loondive/dev.log`, with a header line per launch. `LOON_DIVE_LOG=<path>` logs somewhere else, in any build, and `LOON_DIVE_LOG=off` turns it off. trunk's and cargo's own output stays in the terminal.

## Screenshots

`mise run shots [script] [out]` builds a debug app, opens it, walks through a shot script and writes one PNG per shot and theme. The default script, `shots/all.toml`, covers every section, settings tab, the palette, hidden panes, the minimum window size and the design-system gallery, and opens `~/.config/dive` first, which makes it the app's most recent workspace.

A script sets `workspace`, `width`, `height`, `themes`, `start_ms` and `settle_ms` at the top, then lists `[[shot]]` entries:

```toml
[[shot]]
name = "tools-server"
section = "tools"     # chats, agents, plans, tools, packs, settings, design-system
server = "linear"     # or select = "<tool>"; agents/plans/packs/chats take select too
right_pane = false
pages = 3             # scrolls the main pane and takes a shot per screen
```

To capture the app as it is right now, pick **Take screenshot** in the ⌘K palette. The palette closes first, the PNG goes to `~/Library/Application Support/cool.davis.loondive/screenshots/` with a timestamped name, and a notice offers **Show in Finder**.

Debug builds only read `LOON_DIVE_SHOTS`; release builds ignore it. Shots come from WebKit's own snapshot of the page, so they need no screen-recording permission and leave out the native title bar.

## Layout

| Path | What |
|---|---|
| `crates/app` | Tauri core: workspace shell, commands, the bridge (event channel, questions, cancellation) |
| `crates/ui` | Leptos UI (wasm): `ds/` design system, `shell/`, one module per section |
| `crates/ipc` | serde types shared by core and UI |
| `CAPABILITY-MAP.md`, `SPEC-*.md`, `tasks/` | the capability map, module specs, plans and task lists |

`dive-runtime` comes from Dive's `main` branch; `Cargo.lock` pins the commit.
