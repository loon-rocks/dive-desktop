# Loon Dive

A desktop app for [graph](https://github.com/tylerdavis/graph). It runs graph's engine in-process (`graph-runtime`) over the same files the `graph` CLI reads: a project's `./.graph` layered over `~/.config/graph`.

## What it does

- **Chats:** talk to any agent in the workspace.
  - Replies stream in; Stop finishes the tool call in flight and then stops.
  - Questions from a plan's `ask` steps show inline.
  - Threads are the CLI's threads.
- **Agents:** browse every agent with its handoff and subagent network, details and YAML, and start a thread with any of them.
- **Plans:** browse plans, with YAML, a step outline, validation and the agents that use each one.
- **Tools:**
  - browse user, pack, MCP and built-in tools, and try any of them;
  - connect, inspect and remove MCP servers. Servers connect only when opened.
- **Packs:** see installed packs and their requirements; install from the graph-packs registry or a git URL; update and remove.
- **Settings:** theme (System, Light, Dimmed dark), models, providers, config layers, and secrets (environment, then macOS Keychain).
- **Everywhere:**
  - ⌘K jumps to any section, agent, plan, tool or thread;
  - ⌘B and ⌥⌘B hide the side panes;
  - the workspace switcher opens any project folder, with `~/.config/graph` as the default.

## Run it

```bash
mise install      # Rust 1.94 + wasm32, Tauri CLI, Trunk
mise run dev      # the app with the UI hot-reloading
mise run build    # Loon Dive.app (unsigned) in the shared target dir
mise run test     # all tests (never touches the Keychain)
mise run lint     # fmt, clippy for the core and the wasm UI, and the colour-token check
mise run shots    # PNGs of every screen in light and dark, in target/shots (macOS)
```

`mise run dev`, `mise run build` and `mise run shots` can't run at the same time, because they all use the UI's `dist/`.

For a stable Keychain identity across rebuilds, set `GRAPH_DEV_SIGN_IDENTITY` in `mise.local.toml` to your Apple Development certificate (`security find-identity -v -p codesigning` lists it). `mise run dev` and `mise run build` then sign with it.

## Release builds

`mise run release` builds `Loon Dive.app` and a DMG, signs both with a Developer ID Application certificate, notarizes them with Apple and staples the ticket, then checks the result with `spctl`. The DMG lands in `target/release/bundle/dmg/`. `mise run release -- --universal` builds for Apple silicon and Intel together.

It needs four values in `mise.local.toml`: `APPLE_SIGNING_IDENTITY` (`Developer ID Application: …`), `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password from account.apple.com) and `APPLE_TEAM_ID`. The version is `version` in `crates/app/tauri.conf.json`.

The first run from a terminal asks to let it control Finder, which lays out the DMG window; allow it. Run without a terminal, it skips that layout and the DMG opens as a plain window.

## Logs

Dev builds copy everything the app prints, including panics and MCP servers' stderr, to `~/Library/Logs/cool.davis.loondive/dev.log`, with a header line per launch. `LOON_DIVE_LOG=<path>` logs somewhere else, in any build, and `LOON_DIVE_LOG=off` turns it off. trunk's and cargo's own output stays in the terminal.

## Screenshots

`mise run shots [script] [out]` builds a debug app, opens it, walks through a shot script and writes one PNG per shot and theme. The default script, `shots/all.toml`, covers every section, settings tab, the palette, hidden panes, the minimum window size and the design-system gallery, and opens `~/.config/graph` first, which makes it the app's most recent workspace.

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

`graph-runtime` comes from graph's `dev/desktop` branch; `Cargo.lock` pins the commit.
