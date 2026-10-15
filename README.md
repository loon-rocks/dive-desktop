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
```

`mise run dev` and `mise run build` can't run at the same time, because both use the UI's `dist/`.

For a stable Keychain identity across rebuilds, run `mise run dev-cert` once. Then build with `GRAPH_DEV_SIGN_IDENTITY="graph dev" mise run build`.

## Layout

| Path | What |
|---|---|
| `crates/app` | Tauri core: workspace shell, commands, the bridge (event channel, questions, cancellation) |
| `crates/ui` | Leptos UI (wasm): `ds/` design system, `shell/`, one module per section |
| `crates/ipc` | serde types shared by core and UI |
| `CAPABILITY-MAP.md`, `SPEC-*.md`, `tasks/` | the capability map, module specs, plans and task lists |

`graph-runtime` comes from graph's `dev/desktop` branch; `Cargo.lock` pins the commit.
