# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Loon Dive is the desktop app for [Dive](https://github.com/loon-rocks/dive): Tauri 2 core plus a Leptos (wasm) UI, running Dive's engine in-process through `dive-runtime` over the same files the `graph` CLI reads (a project's `./.graph` layered over `~/.config/graph`). Repo: `ssh://git@code.home.davis.cool/loon.rocks/desktop.git` (Forgejo).

## Commands

```bash
mise install                          # Rust 1.94 + wasm32, Tauri CLI, Trunk
mise run dev                          # app with UI hot-reload (Tyler runs this himself; see below)
mise run test                         # all tests, GRAPH_SECRET_STORE=none so the real Keychain is never touched
mise run lint                         # fmt --check, clippy (native and wasm32 UI), colour-token check
mise run shots [script] [outdir]      # isolated debug build, PNGs per shot and theme in target/shots
mise run snap [toml|-]                # screenshot the running dev build (no arg = current screen)
mise run install:cli                  # install the dive CLI at the locked engine commit, signed like the dev app so they share Keychain secrets
mise run clean [hours]                # drop build artifacts no build used in the [6] hours before the latest one; MISE_ENV=ci for the CI target
cargo test -p loon-dive-ui <name>     # one test; packages are loon-dive (app), loon-dive-ui, loon-dive-ipc
cargo check --manifest-path crates/ui/Cargo.toml --target wasm32-unknown-unknown   # fast UI compile check
```

- `CARGO_TARGET_DIR` is graph's `~/Development/graph/target` (shared), so `target/shots` lives there. CI (`MISE_ENV=ci`, `mise.ci.toml`) uses `~/Library/Caches/dive-ci/target` instead.
- Releases are automatic: `.forgejo/workflows/ci.yaml` runs lint and test on the Mac runner for every PR and push. A push to `main` with releasable commits (`feat`/`fix`/`perf`/`refactor`/`revert`/breaking) publishes the next `v0.x.y` Forgejo release via `mise run release:ci`. Breaking commits bump the minor version, everything else the patch (`cliff.toml`). Never release 1.0 from CI; Tyler makes that call. Commit types therefore decide whether a merge ships, so type them for the user-visible effect.
- `dev`, `build` and `shots` can't run at once: they share the UI's `dist/`.
- `check-colours.sh` fails on any hex colour outside `crates/ui/styles/tokens.css`. Every colour is a token, with light and Dimmed dark values.
- `dive-runtime` and friends are git dependencies on Dive's `main` branch; `Cargo.lock` pins the commit. After a Dive change merges to `main`, `cargo update -p dive-runtime` (and the other dive crates) picks it up. Engine changes are made in the Dive repo (loon-rocks/dive) as PRs against `main`, never here. File versions for the unreleased engine are consolidated: fold changes into the current numbers rather than adding a bump.

## Architecture

| Path | What |
|---|---|
| `crates/app` | Tauri core. One module per section (`agents.rs`, `plans.rs`, `tools.rs`, `packs.rs`, `secrets.rs`, …) exposing `#[tauri::command]`s, all registered in `main.rs`'s `generate_handler!`. `bridge/` adapts dive-runtime to the window: the event channel sink, `ask` questions (`interlocutor.rs`), turns, plan runs, cancellation. `shots.rs`/`snapshot.rs`/`screenshot.rs` are the screenshot harness. |
| `crates/ipc` | serde types shared by core and UI, one module per section. |
| `crates/ui` | Leptos UI. `ipc.rs` wraps every command (`invoke`, `invoke_streaming`); `ds/` is the design system (chips, rows, cards, nodes, headers, icons such as `PackName`/`OfficialBadge`, the `yaml` highlighter); `shell/` is nav, panes and the ⌘K palette; one directory per section (`chats`, `agents`, `plans`, `tools`, `packs`, `settings`), each with a `*State` of `RwSignal`s, a `list.rs` for the left pane and a `page.rs` for the main column. Styles are plain CSS in `styles/`. |

Adding a backend capability touches three places: the command in `crates/app` (plus `generate_handler!`), its types in `crates/ipc`, and the wrapper in `crates/ui/src/ipc.rs`. Anything the CLI also does belongs in `dive-runtime` first.

The left pane slot has `overflow: hidden` (it animates width), so popovers opened from the nav must stay inside its 232px width.

`CAPABILITY-MAP.md` is the index of modules, their specs and status. New specs are published as artifacts and linked from the map; older ones are `SPEC-*.md` here; `tasks/` holds plans and task lists. The UI reference is the "graph desktop v1" design canvas (https://claude.ai/artifact/2xWWGgnogRNkME28dwUAJg); boards are `project/<Name>.dc.html` indexed by `project/canvas.json`.

## Working practices

- **Worktrees always**: work in `.claude/worktrees/<name>` branched from `origin/main`, never on branches in the main clone. Say which worktree a build came from.
- **Tyler runs `mise run dev` himself.** Never start dev or other long-running processes in the background; read the dev log (`~/Library/Logs/cool.davis.loondive/dev.log`) when he asks.
  - Edits under `crates/app` or `crates/ipc` restart his app: warn him and batch them. UI and CSS edits live-reload.
- **Polish waves**: changes are applied in place in the wave's worktree (e.g. `.claude/worktrees/polish`, branch `dev/polish`) with no per-change commits or PRs. At wave end: one PR, after lint, tests and `mise run shots`.
- **Verify visual changes** with `mise run snap … </dev/null` or a small shot script, not by assumption. Downscale PNGs (`sips -Z 1440`) before reading them. "The latest screenshot" means the newest file in `~/Library/Application Support/cool.davis.loondive/screenshots/` (⌘K → Take screenshot).
- **Merging**: until v1 is done, Claude may merge its own PRs here and Dive PRs against `main` that don't change a file version unnecessarily. Still ask on spec questions, visual approvals, out-of-scope work, and a 1.0 release. Merging a `feat:` or `fix:` to `main` cuts a release, and needs no extra approval for that. Forgejo has no API token: open PRs with an AGit push (`git push origin HEAD:refs/for/main -o topic=<name>`) and merge by rebasing onto `origin/main` and fast-forward pushing.
- **Design canvas**: a canvas comment Tyler sends to Claude is a request; publish the change to the canvas, then resolve the thread. Re-read `canvas.json` right before each publish. Don't verify boards by rendering them.
- **Design rules**: ~4px corners everywhere, no pills (only the round type-icon badge is a circle); agent, plan and tool get identical treatments, distinguished by icon and colour; cards get a 3px type-colour top border. Sentence-case labels. A pack's name is always followed directly by its official checkmark (`ds::icons::PackName`).
- **Speed over ceremony**: prefer the quickest path. "Grill me" means interview one question at a time, each with a guess, then restate the intent and get an explicit yes.
- Conventional commits, no code comments, no Claude attribution.
