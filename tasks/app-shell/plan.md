# Plan: app-shell

Implements [SPEC-app-shell.md](../../SPEC-app-shell.md). PRs go to this repo's main. `graph-runtime` is a git dependency on graph's `dev/desktop` branch, which already has the crate, `Workspace`, `RuntimeOptions` and the chat session (graph #177, #179).

## Toolchain

Nothing for Tauri or Leptos is installed yet. `mise.toml` declares all of it, so `mise install` brings up a fresh machine:

| Tool | mise entry |
|---|---|
| Rust 1.94 with the wasm target | `rust = { version = "1.94", components = "rustfmt,clippy", targets = "wasm32-unknown-unknown" }` |
| Tauri CLI 2.x | `"cargo:tauri-cli" = "2"` |
| Trunk | `"cargo:trunk" = "latest"`; it fetches the `wasm-bindgen` CLI matching the UI crate's version |

## Approach

**The core owns state, the UI renders it.**
- The Tauri core (`crates/app`) holds one `Shell`: the open `Workspace`, its `Runtime`, recents and the pane and theme settings.
- The Leptos UI holds view models built from `crates/ipc` types and calls Tauri commands to change anything.

**Runtime on Tauri's tokio runtime.**
- `graph-runtime` runs on `tauri::async_runtime`, which is tokio, so MCP children belong to the same runtime.
- On `RunEvent::ExitRequested`, the core blocks on `runtime.shutdown()` before letting the app exit. That covers spec success criterion 7.

**Opening a workspace**, in order:
1. Stop running turns, once turns exist.
2. Shut the old runtime down.
3. `std::env::set_current_dir(root)`.
4. `Runtime::open(&Workspace::new(root), options)`.
5. Emit `workspace-changed`.

If the runtime fails to open, the workspace still counts as open, but in a failed state. The UI shows `graph config check`'s text for it in place of the sections.

**Streaming.**
- Each run gets a `tauri::ipc::Channel<RunEvent>` from the UI.
- A `ChannelSink` implements `EventSink` by sending ipc events in emission order.
- Interlocutor questions go out as a `RunEvent::Ask { id, prompt, schema }`. The UI answers through an `answer(id, value)` command, which completes a oneshot the `UiInterlocutor` awaits.
- This adapter pair is what `chats` builds on.

**Fonts and assets.**
- The canvas uses Geist and Geist Mono. Both are OFL-licensed and bundled under `crates/ui/assets/fonts`, since the webview loads no remote URLs.

## Tasks and order

```
1 scaffold ──> 2 workspace ──> 4 bridge
          └──> 3 panes + theme ──> 5 shutdown, palette, build
```

- Tasks 2 and 3 can run in parallel after task 1.
- `chats` needs task 4.
- `design-system` can start after task 3, which brings the tokens.

## Checkpoints

- **After task 1:** `mise run dev` opens Loon Dive with the nav. This is the first thing to look at.
- **After task 2:** opening `~/Development/graph` shows its path in the header. A broken config shows the check text instead.
- **After task 5:** `mise run build` produces an app that launches from Finder, quitting leaves no MCP children, and every spec success criterion is checked.

## Risks

| Risk | Mitigation |
|---|---|
| Leptos 0.8 + Trunk + Tauri 2 version skew, especially the `wasm-bindgen` versions on the crate and the CLI | Pin `wasm-bindgen` exactly in `crates/ui`; Trunk resolves the CLI from it. Task 1 only lands once `mise run dev` and `mise run build` both work from a clean clone. |
| `graph-runtime` pulls a large dependency tree (rmcp, reqwest, opentelemetry), so builds of `crates/app` are slow | Core and UI are separate crates, so UI edits never rebuild the core. Clean and incremental build times are reported in the task 2 PR. |
| `set_current_dir` is process-global | One workspace per window (decided). Switching stops running turns first, and nothing else reads the cwd concurrently. |
| `ExitRequested` with a blocking shutdown can hang quit if an MCP server ignores shutdown | Bounded wait (5 s), then exit, logged through `tracing`. |
| Depending on a moving branch could make builds non-reproducible | `Cargo.lock` holds the commit; `cargo update -p graph-runtime` is the only way it moves (spec boundary: ask first). |
