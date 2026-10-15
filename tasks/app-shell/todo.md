# Tasks: app-shell

One PR per task, to main. "Verify" always includes `mise run lint` and `mise run test`.

- [x] **1. Scaffold**
  - Acceptance:
    - A workspace with `crates/app` (Tauri 2.12.3), `crates/ui` (Leptos 0.8.22, CSR, Trunk) and `crates/ipc`.
    - `mise.toml` declares the toolchain and the dev, build, test and lint tasks.
    - One window titled Loon Dive shows the nav (Chats, Agents, Plans, Tools and Packs, with Settings at the bottom) using the filled type icons for Agents, Plans and Tools. Selecting a section shows its placeholder.
    - `styles/tokens.css` carries the light tokens, the 4px radius and the bundled Geist fonts.
  - Verify:
    - From a clean clone, `mise install && mise run dev` opens the window.
    - Unit tests for nav selection.
  - Files: `Cargo.toml`, `mise.toml`, `crates/app/{Cargo.toml,tauri.conf.json,capabilities/main.json,src/main.rs}`, `crates/ui/{Cargo.toml,index.html,Trunk.toml,src/app.rs,src/shell/nav.rs,styles/tokens.css}`, `crates/ipc/{Cargo.toml,src/lib.rs}`

- [x] **2. Workspace**
  - Acceptance:
    - `graph-runtime` is a git dependency on graph's `dev/desktop` branch.
    - `Shell` opens a workspace: it sets the cwd, runs `Runtime::open`, and emits `workspace-changed`.
    - First launch opens `~/.config/graph`.
    - The header shows the path. The switcher offers a folder picker (tauri-plugin-dialog), the default workspace and up to 10 recents, stored in the app data dir.
    - Relaunch reopens the last workspace.
    - A config that fails to load shows `graph config check`'s text, and the app keeps running.
  - Verify:
    - Tests over temp dirs: first launch, open, recents cap and order, relaunch, and a broken config producing the check text.
    - Live: open `~/Development/graph`.
  - Files: `crates/app/src/{shell.rs,workspace.rs,commands.rs}`, `crates/ipc/src/workspace.rs`, `crates/ui/src/shell/{header.rs,switcher.rs}`, `crates/app/Cargo.toml`

- [ ] **3. Panes and theme**
  - Acceptance:
    - ⌘B and ⌥⌘B, and the toggle buttons at each pane's inner bottom corner, hide and show the left and right panes. Pane state survives a relaunch.
    - Theme offers System, Light and Dark. Dark uses the Dimmed tokens; System follows the OS live; switching needs no reload.
  - Verify:
    - Unit tests for pane toggling and theme resolution.
    - Live: toggle both panes and switch the macOS appearance while the app runs.
  - Files: `crates/ui/src/shell/panes.rs`, `crates/ui/src/theme.rs`, `crates/ui/styles/tokens.css`, `crates/app/src/settings.rs`, `crates/ipc/src/settings.rs`

- [ ] **4. Bridge**
  - Acceptance:
    - `ChannelSink` implements `EventSink` over a `tauri::ipc::Channel<RunEvent>`.
    - `UiInterlocutor` sends `RunEvent::Ask` and resumes on the `answer` command.
    - The activity slot in the shell shows running turns and a turn waiting on the user.
    - A dev-only `smoke_run` command runs one chat turn in the open workspace so the path can be exercised before `chats` exists.
  - Verify:
    - Tests: event order through the sink, an ask answered and an ask declined, and two concurrent runs keeping their channels apart.
    - Live: `smoke_run` against the real config streams text into the activity panel.
  - Files: `crates/app/src/bridge/{sink.rs,interlocutor.rs,mod.rs}`, `crates/ipc/src/run.rs`, `crates/ui/src/{ipc.rs,shell/activity.rs}`

- [ ] **5. Shutdown, palette frame, local build**
  - Acceptance:
    - Quit blocks on `runtime.shutdown()` for at most 5 s.
    - ⌘K opens an empty palette that later sections register entries into.
    - `mise run build` produces an unsigned Loon Dive.app with bundle id `cool.davis.loondive`.
    - `mise run dev-cert` creates the `graph dev` signing identity, and `mise run build` re-signs with it when `GRAPH_DEV_SIGN_IDENTITY` is set.
  - Verify:
    - Live: quit with an MCP server connected, then `ps` shows no child.
    - The built app launches from Finder.
    - With the dev identity, a Keychain "Always allow" survives a rebuild.
  - Files: `crates/app/src/main.rs`, `crates/ui/src/shell/palette.rs`, `mise.toml`, `scripts/dev-cert.sh`, `crates/app/tauri.conf.json`
