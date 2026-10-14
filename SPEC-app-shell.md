# Spec: app-shell

Module `app-shell` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Depends on `graph-runtime`.

## Objective

A desktop app for macOS and Linux that opens a graph workspace, runs `graph-runtime` in-process in the Tauri core, and provides the frame every v1 section renders into. When it is done, every later desktop module adds a section to a working, signed, self-updating app instead of building infrastructure.

A workspace is a project's `./.graph` layered over the global `~/.config/graph`, or the global layer alone: the same files the CLI reads and writes. The app never keeps its own copy of graph's config or data.

The shell covers:

- The window and left nav: Chats, Agents, Plans, Tools and Packs, with Settings at the bottom. Each section shows a placeholder until its module lands.
- The workspace switcher: open a project folder, global only, recent projects.
- The left pane hides with ⌘B and the right pane with ⌥⌘B. Each pane has a toggle button at its inner bottom corner.
- Theme: System, Light, or Dark. Dark uses the Dimmed palette.
- The IPC bridge between the Leptos UI and the runtime. Request/response commands, a streamed event channel per run, and interlocutor questions that the UI answers.
- An activity indicator for running turns, a turn waiting on the user, and pack updates. The shell provides the slot and the turn states; `packs` adds update notices.
- Packaging: a signed and notarized dmg (macOS arm64), an AppImage (Linux x86_64), and an in-app updater.

Not in this module: the ⌘K command palette contents (each section registers its own entries later; the shell ships the empty palette), the design-system components beyond the colour and spacing tokens the frame itself uses, and any section's content.

Design reference: canvas boards "Information architecture" (Main), "Chats · building a network" (frame, nav, workspace header), "Agents · both panes hidden" (pane toggles), "Dark mode schemes" (Dimmed tokens).

## Tech stack

| Piece | Choice |
|---|---|
| Language | Rust stable, same toolchain as graph's CI (1.94) |
| Desktop | Tauri 2.12.3 with tauri-plugin-dialog (folder picker), tauri-plugin-updater, tauri-plugin-window-state |
| UI | Leptos 0.8.22, client-side rendering, compiled to wasm32 by Trunk |
| Engine | `graph-runtime`, pinned by git tag on `github.com/tylerdavis/graph` (a branch rev until the first tag that contains it) |
| Tooling | mise, matching graph's task names |

The UI talks to Tauri through `wasm-bindgen` bindings to `window.__TAURI__.core` (`withGlobalTauri: true`), with no JS bundler.

## Commands

```bash
mise run dev       # cargo tauri dev (Trunk serves the UI, the core reloads on change)
mise run build     # cargo tauri build: dmg on macOS, AppImage on Linux
mise run test      # cargo test --workspace
mise run lint      # cargo fmt --check, cargo clippy --workspace --all-targets -D warnings, clippy -p graph-desktop-ui --target wasm32-unknown-unknown -D warnings
mise run release   # tag, build, sign, and publish the updater manifest (see Open questions)
```

## Project structure

```
Cargo.toml                 workspace
mise.toml                  toolchain and tasks
crates/app/                Tauri core binary (graph-desktop)
  tauri.conf.json
  capabilities/            Tauri permission sets, one file per window
  icons/
  src/main.rs              builder, plugins, state, shutdown
  src/workspace.rs         open/close a workspace, recents
  src/bridge/              Tauri commands and the EventSink / Interlocutor adapters
crates/ui/                 Leptos app (graph-desktop-ui), wasm32
  index.html, Trunk.toml
  src/app.rs               root component, routing between sections
  src/shell/               nav, panes, workspace switcher, activity, palette frame
  src/theme.rs             theme state and token switching
  src/ipc.rs               typed wrappers over invoke/listen/Channel
  styles/tokens.css        light and Dimmed colour tokens, 4px radius, spacing
crates/ipc/                serde types shared by app and ui (graph-desktop-ipc); no tokio, builds for wasm32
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
  - The tests cover opening a workspace, global only, invalid config (the error text matches `graph config check`), recents persistence, event ordering through the channel adapter, an interlocutor round trip, and shutdown stopping MCP children.
- **`crates/ui`:** pure state logic (pane toggles, theme resolution, nav selection) lives in plain functions with native unit tests. Component rendering is checked by hand in the first PR. wasm browser tests are added only if a regression justifies them.
- **Packaging:** a manual checklist per release on macOS arm64 and Linux x86_64. Covers install, launch, opening a workspace, quitting with an MCP server connected, and updating to the next build.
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
  - Signing identities, the updater endpoint and its key.
  - Any change needed in the graph repo.
- **Never:**
  - Shell out to the `graph` binary for anything `graph-runtime` provides.
  - Load remote URLs in the webview.
  - Commit signing keys, certificates or updater private keys.
  - Write to the user's real graph config or data in tests.
  - Reimplement config layering or file formats in the app.

## Success criteria

1. `mise run dev` opens one window on macOS and on Linux. It shows the nav with Chats, Agents, Plans, Tools and Packs, with Settings at the bottom, and selecting each shows its placeholder.
2. Opening a project folder loads its `./.graph` over the global layer through `graph-runtime`, and the header shows the workspace path. "Global only" loads just `~/.config/graph`. Up to 10 recent workspaces persist in the app data dir, and relaunching reopens the last one.
3. A workspace whose config fails to load shows the same error text `graph config check` prints for it, and the app keeps running.
4. ⌘B and ⌥⌘B toggle the left and right panes, and so do the buttons at each pane's inner bottom corner. Pane state survives a relaunch.
5. Theme offers System, Light and Dark. Dark uses the Dimmed tokens (ground #22272E, surface #2D333B, ink #E6EDF3). Switching applies without a reload, and System follows the OS setting live.
6. A streamed run delivers runtime events to the UI in emission order over a per-run channel. An interlocutor question raised in the runtime appears in the UI, and the answer resumes the run.
7. Quitting while an MCP server is connected leaves no child process behind, checked with `ps` after quit.
8. `mise run build` produces a signed and notarized arm64 dmg and an x86_64 AppImage. An installed build finds a newer build at the updater endpoint, installs it and relaunches.
9. `mise run lint` and `mise run test` pass.

## Open questions

1. **CI:** do Forgejo Actions runners exist on code.home.davis.cool, and is one of them a Mac? Signing and notarizing need macOS. Without a Mac runner, release builds run locally through `mise run release`.
2. **Release and updater hosting:** the updater endpoint and the downloads must be publicly reachable. The options are a Forgejo release here, GitHub releases on a public repo, or a static host.
3. **Apple Developer ID:** is a Developer ID Application certificate available for signing and notarization?
4. **Identity:** the app name ("graph"?) and the bundle identifier.
5. **Windows:** single window with one workspace at a time in v1, or a window per workspace? This spec assumes a single window.
