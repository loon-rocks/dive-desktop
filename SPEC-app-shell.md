# Spec: app-shell

Module `app-shell` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Depends on `graph-runtime`.

## Objective

A desktop app for macOS and Linux that opens a graph workspace, runs `graph-runtime` in-process in the Tauri core, and provides the frame every v1 section renders into. When it is done, every later desktop module adds a section to a working app instead of building infrastructure.

A workspace is a project's `./.graph` layered over the global `~/.config/graph`, or the global layer alone: the same files the CLI reads and writes. The app never keeps its own copy of graph's config or data.

The shell covers:

- The window and left nav: Chats, Agents, Plans, Tools and Packs, with Settings at the bottom. Each section shows a placeholder until its module lands.
- The workspace switcher: open a project folder, the default workspace, recent projects.
- The default workspace: the global config folder, `~/.config/graph`. The app opens it on first launch and when no recent project exists. Config resolves exactly as `graph` run in that folder would, and tools run there instead of in `/`. Which folder is the default may change later; nothing else depends on it.
- Opening a workspace sets the process working directory to its root, because the engine resolves `./.graph`, tool and plan paths and tool subprocesses against it.
- The left pane hides with ⌘B and the right pane with ⌥⌘B. Each pane has a toggle button at its inner bottom corner.
- Theme: System, Light, or Dark. Dark uses the Dimmed palette.
- The IPC bridge between the Leptos UI and the runtime. Request/response commands, a streamed event channel per run, and interlocutor questions that the UI answers.
- An activity indicator for running turns, a turn waiting on the user, and pack updates. The shell provides the slot and the turn states; `packs` adds update notices.
- Local builds: `mise run build` produces an unsigned app bundle for the machine it runs on. Signing, notarization, an updater and published releases are out of v1.

Not in this module: the ⌘K command palette contents (each section registers its own entries later; the shell ships the empty palette), the design-system components beyond the colour and spacing tokens the frame itself uses, and any section's content.

Design reference: canvas boards "Information architecture" (Main), "Chats · building a network" (frame, nav, workspace header), "Agents · both panes hidden" (pane toggles), "Dark mode schemes" (Dimmed tokens).

## Tech stack

| Piece | Choice |
|---|---|
| Language | Rust stable, same toolchain as graph's CI (1.94) |
| Desktop | Tauri 2.12.3 with tauri-plugin-dialog (folder picker), tauri-plugin-window-state |
| UI | Leptos 0.8.22, client-side rendering, compiled to wasm32 by Trunk |
| Engine | `graph-runtime`, a git dependency on the `dev/desktop` branch of `github.com/tylerdavis/graph`; `Cargo.lock` holds the exact commit and `cargo update -p graph-runtime` moves it |
| Tooling | mise, matching graph's task names |

The UI talks to Tauri through `wasm-bindgen` bindings to `window.__TAURI__.core` (`withGlobalTauri: true`), with no JS bundler.

## Commands

```bash
mise run dev       # cargo tauri dev (Trunk serves the UI, the core reloads on change)
mise run build     # cargo tauri build --no-bundle on Linux; an unsigned Loon Dive.app on macOS
mise run test      # cargo test --workspace
mise run lint      # cargo fmt --check, cargo clippy --workspace --all-targets -D warnings, clippy -p loon-dive-ui --target wasm32-unknown-unknown -D warnings
```

## Project structure

```
Cargo.toml                 workspace
mise.toml                  toolchain and tasks
crates/app/                Tauri core binary (loon-dive)
  tauri.conf.json
  capabilities/            Tauri permission sets, one file per window
  icons/
  src/main.rs              builder, plugins, state, shutdown
  src/workspace.rs         open/close a workspace, recents
  src/bridge/              Tauri commands and the EventSink / Interlocutor adapters
crates/ui/                 Leptos app (loon-dive-ui), wasm32
  index.html, Trunk.toml
  src/app.rs               root component, routing between sections
  src/shell/               nav, panes, workspace switcher, activity, palette frame
  src/theme.rs             theme state and token switching
  src/ipc.rs               typed wrappers over invoke/listen/Channel
  styles/tokens.css        light and Dimmed colour tokens, 4px radius, spacing
crates/ipc/                serde types shared by app and ui (loon-dive-ipc); no tokio, builds for wasm32
CAPABILITY-MAP.md, SPEC-*.md
```

Every type that crosses the bridge lives in `crates/ipc`. `graph-runtime` types do not reach the UI crate, since the runtime does not build for wasm32. The bridge converts them into ipc types.

## Code style

```rust
#[tauri::command]
pub async fn open_workspace(
    shell: State<'_, Shell>,
    root: Option<PathBuf>,
) -> Result<WorkspaceInfo, IpcError> {
    shell.open(root).await.map_err(IpcError::from)
}
```

```rust
#[component]
pub fn Nav(current: RwSignal<Section>) -> impl IntoView {
    view! {
        <nav class="nav">
            <For each=Section::primary key=|s| *s let:section>
                <NavItem section current />
            </For>
            <NavItem section=Section::Settings current />
        </nav>
    }
}
```

- No comments in code. Explanations go in commit messages and PR descriptions.
- Conventional commits, with subjects describing the user-visible effect.
- Tauri commands are thin. They convert arguments, call the runtime, and convert the result. Engine behavior lives in `graph-runtime`, never in `crates/app`.
- UI state is view models built from ipc types. The UI never keeps an engine state the runtime also owns.
- Colours come only from `tokens.css` variables. Components never contain a hex value.

## Testing strategy

- **`crates/ipc`:** serde round-trip tests for every request, response and event type.
- **`crates/app`:** tests for the bridge and workspace logic against `graph-runtime`.
  - Use the memory store and mock model providers.
  - Use a temp dir as the global layer and another as the project.
  - The tests cover opening a workspace, first launch opening `~/.config/graph` (a temp dir in tests), invalid config (the error text matches `graph config check`), recents persistence, event ordering through the channel adapter, an interlocutor round trip, and shutdown stopping MCP children.
- **`crates/ui`:** pure state logic (pane toggles, theme resolution, nav selection) lives in plain functions with native unit tests. Component rendering is checked by hand in the first PR. wasm browser tests are added only if a regression justifies them.
- **Local build:** a manual check after `mise run build`: launch the built app, open a workspace, quit with an MCP server connected.
- **Isolation:** tests never touch the real `~/.config/graph` or the real data dir.

## Boundaries

- **Always:**
  - Branch off main and open a PR for every change.
  - Run `mise run lint` and `mise run test` before pushing.
  - Keep the CLI and the app reading the same files.
  - Shut MCP children down before the tokio runtime drops.
- **Ask first:**
  - Any dependency not listed in this spec.
  - New Tauri permissions or capabilities.
  - Moving the `graph-runtime` pin.
  - CI configuration.
  - Any change needed in the graph repo.
- **Never:**
  - Shell out to the `graph` binary for anything `graph-runtime` provides.
  - Load remote URLs in the webview.
  - Write to the user's real graph config or data in tests.
  - Reimplement config layering or file formats in the app.

## Success criteria

1. `mise run dev` opens one window on macOS and on Linux. It shows the nav with Chats, Agents, Plans, Tools and Packs, with Settings at the bottom, and selecting each shows its placeholder.
2. Opening a project folder loads its `./.graph` over the global layer through `graph-runtime`, and the header shows the workspace path. Every workspace, the default one included, loads exactly the layers `graph` would load when run in that folder, and the process working directory is always the open workspace's root. Up to 10 recent workspaces persist in the app data dir, and relaunching reopens the last one.
3. A workspace whose config fails to load shows the same error text `graph config check` prints for it, and the app keeps running.
4. ⌘B and ⌥⌘B toggle the left and right panes, and so do the buttons at each pane's inner bottom corner. Pane state survives a relaunch.
5. Theme offers System, Light and Dark. Dark uses the Dimmed tokens (ground #22272E, surface #2D333B, ink #E6EDF3). Switching applies without a reload, and System follows the OS setting live.
6. A streamed run delivers runtime events to the UI in emission order over a per-run channel. An interlocutor question raised in the runtime appears in the UI, and the answer resumes the run.
7. Quitting while an MCP server is connected leaves no child process behind, checked with `ps` after quit.
8. `mise run build` produces an app that launches from Finder on macOS, named Loon Dive, with bundle identifier `cool.davis.loondive`.
9. `mise run lint` and `mise run test` pass.

## Decisions

- One window, one workspace at a time. Picking another workspace replaces what's on screen. While turns are running, switching asks to stop them first, since their tools would otherwise run in the new workspace's folder.
- The default workspace is the global config folder, `~/.config/graph`, instead of `/`. It is treated like any other project; config is never handled differently from the CLI.
- `graph-runtime` is pinned to graph's `dev/desktop` branch, not a release tag, while the app is built locally.

## Open questions

None.
