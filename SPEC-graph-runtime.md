# Spec: graph-runtime

Module `graph-runtime` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Implemented in the graph repo (`tylerdavis/graph`). No dependencies.

## Objective

A library crate, `graph-runtime`, in the graph workspace that holds everything `graph-cli` wires together today except the terminal. The desktop app embeds it and drives chats, workbench drafting, plans, the catalog, packs and config through a Rust API, with no shelling out to `graph`. `graph-cli` becomes a terminal front end over the same crate, the way `mcp_server/` already is a second front end over the command layer.

The CLI's behavior does not change. Every existing test, workbench screenshot and docs page stays as it is. The crate map in graph's `CLAUDE.md` gains the new crate.

### What moves out of graph-cli

Today graph-cli is a binary with no `lib.rs`. These parts move into `graph-runtime`.

**`runtime.rs` (723 lines)**
- Moves: `Runtime`, `PipelineHooks`, `open_store`, the thread helpers (`resolve_thread`, `load_history`, `persist_turn`, `starting_agent`, `title_from`), `load_packs` and `load_config`.
- `load_config` stops calling `eprintln!` and returns its migrate notes instead.

**Config loading**
- `Runtime::open(Workspace)` takes the workspace root and builds the layer list for `graph_config::load_from`.
- It never changes the process cwd. The embedding app sets the cwd to the workspace root before opening it, since tool and plan path defaults and tool subprocesses resolve against it.
- `GRAPH_STORAGE` and other env overrides stay CLI behavior: `graph-cli` passes them in as options.

**A chat session type**
- Wraps the `chat_cmd` flow:
  1. create the thread on the first message;
  2. `run_started`;
  3. `run_turn`;
  4. persist the turn;
  5. delete a thread created by a turn that failed.
- Also covers switching the active agent and listing threads.
- `chat_cmd` and `ask` become thin callers of it.

**Engine commands, as typed functions**
- The CLI's commands (plan, config, thread, mcp, tool, agent and pack list/show/check/add/update/remove) return an `Outcome` today, whose `body` is untyped JSON.
- Each becomes a function in `graph-runtime` that returns a typed, `Serialize` struct (`ThreadList`, `PlanSummary`, `PackInstall`, …), or a typed rejection for domain refusals.
- The CLI keeps `Outcome`. Each CLI command calls the typed function and serializes the struct into `Outcome::body`. Field names and shapes stay exactly as `--json` and the MCP server emit them today.
- `outcome::report` and every `run(Command)` dispatcher stay in the CLI.
- The clap enums those commands take (`PlanAttribute`, `StepAttribute`, `StepCommand`) become plain enums in `graph-runtime`. They derive `clap::ValueEnum` only behind an optional `clap` feature that `graph-cli` enables.

**`packs/` (about 2,700 lines)**
- Moves whole.
- Every git operation in graph's Rust code moves from shelling out to `git` (`packs/git.rs`) to gix: installs and updates (`ls_remote`, `clone_at`) and the author commands (`toplevel`, `uncommitted`, `local_tags`, `export`, `annotated_tag`). Test fixtures that build repos switch to a gix helper too. Neither graph nor Loon Dive needs `git` installed afterwards. Packs' own tools, such as the github pack's, still call `git` themselves.

**Workbench engine**

These files move:
- `workbench/agents/` (the six YAML files plus `Start`, `context_hook` and `builtin_sources`)
- `artifact.rs`
- `tools.rs` (`DraftState`, `WorkbenchTools`, `ComposedCapture`)
- `runner.rs` (`UiGate`, `UiInterlocutor`, `DebugControls`)
- `chat.rs` (`ChannelSink`)
- `effects.rs`
- `fs_tools.rs`

They talk to the UI today through `app.rs`'s `Msg`. In the new crate they send a neutral `WorkbenchEvent` instead, and `app.rs` wraps it as one `Msg` variant. The variants it needs:
- `DraftReplaced`, `ArtifactChanged`, `Saved`
- `RunStarted`, `RunFinished`
- `GateAsk` (carrying its oneshot reply)
- `AgentDelta`, `ActiveAgent`, `Step*`, `SolverDelta`, `RunUsage`
- `TurnFinished`, `Validated`, `ContextLoaded`, `Status`

A `Workbench` session type exposes the wiring recipe from `run_workbench` (mod.rs:130–337) as a constructor taking a `Runtime`, a `Start` and an event sender.

`edit.rs` and `answer.rs` stay in the CLI, since they are built on the ratatui `Form`.

**`telemetry.rs`**
- Moves. `OtlpSink` is an `EventSink`, and `Runtime` already reads `captures_content`.
- The exporter stays process-global. Its init and shutdown remain the embedding binary's job, which `graph-cli`'s `main` and the desktop core each do once.

**Cancellation**
- A turn, a plan run and a workbench run can each be stopped from outside through a cancellation handle.
- Stopping aborts at the next tool boundary, via an `ExecutionGate` like `mcp_server/progress.rs`'s `CancelGate`. It also drops the in-flight model call.
- A cancelled chat turn persists nothing it had not already persisted.

`mcp_server/` stays in `graph-cli`. It can move to `graph-runtime`'s API later; that is not part of this module.

### Out of scope

- Behavior changes to drafting. They belong to `drafting-engine`.
- Secret resolution, which belongs to `secret-resolver`.
- Publishing to crates.io.
- Windows.

## Tech stack

The Rust workspace in `tylerdavis/graph`. New dependency: `gix`, with only the features these operations need. Everything else is already in graph-cli's tree. `graph-runtime` must not depend on ratatui, crossterm, tui-textarea, reedline or rmcp's server features. It depends on clap only through the optional feature.

## Commands

The graph repo's existing tasks, unchanged:

```bash
mise run build
mise run test
mise run lint
cargo tree -p graph-runtime -e normal --no-default-features | grep -E 'ratatui|crossterm|tui-textarea|reedline|clap'   # must print nothing
```

## Project structure

```
crates/graph-runtime/
  Cargo.toml
  src/lib.rs
  src/runtime.rs          Runtime, PipelineHooks, Workspace, open_store
  src/chat.rs             chat session over Conversation and the Store
  src/ops/                engine commands returning typed structs (plan, config, thread, mcp, tool, agent, pack)
  src/packs/              moved from graph-cli, every git call through gix
  src/workbench/          agents/, artifact, tools, runner, sink, effects, fs_tools, WorkbenchEvent
  src/telemetry.rs
  src/cancel.rs
  examples/headless.rs    a chat turn and a workbench drafting session driven only through the public API
crates/graph-cli/         terminal front end: cli, output, interlocutor, chat REPL, workbench TUI, mcp_server
```

## Code style

graph's conventions apply as written in its `CLAUDE.md`:
- Conventional commits, squash merge.
- No comments in code.
- Commands return values and never print.
- Store access goes through `Arc<dyn Store>`.
- Prompts live in `.md` files next to the code that embeds them.

Additional rules for this crate:
- No `println!` or `eprintln!` anywhere in `graph-runtime`. Diagnostics go through `tracing` or return values.
- No process env reads in `graph-runtime` beyond what graph-core and graph-config already do. Front-end env such as `GRAPH_STORAGE` and `GRAPH_EVENTS` is resolved by the front end and passed in.
- The public API is the types the desktop bridge calls. Everything else is `pub(crate)`.

## Testing strategy

- **Existing tests:** graph-cli's tests move with their code. Existing `--json` output tests stay in graph-cli and must pass unchanged, which is the check that the typed structs serialize to today's shapes. A test that exercised moved code now lives in `graph-runtime`. Workbench screenshot tests stay in graph-cli and must pass unchanged, which is the check that the TUI's behavior is identical.
- **New tests in `graph-runtime`:**
  - A chat session over `MemoryStore` with scripted mock providers. It covers creating the thread on the first message, persisting turns, deleting the thread when a turn fails, and a handoff changing the active agent.
  - Opening a workspace with and without a `./.graph`, using temp dirs for both layers.
  - A cancellation test for each of: a chat turn, a plan run, and a workbench run.
  - A `WorkbenchEvent` sequence test for drafting and saving a tool.
  - A pack install from a local bare repo through gix, covering lock contents and hashes, which must match what the git implementation wrote.
- `examples/headless.rs` builds in CI. It doubles as the smoke test for the desktop bridge's needs.
- **Live verification:**
  - Run `graph chat`, `graph wb`, `graph plan run` and `graph pack add github` against the scratch pattern in `CLAUDE.md`.
  - Run `graph pack add github` in a container with no `git` on PATH.

## Boundaries

- **Always:**
  - Work in a worktree.
  - Run `graph_review_core` before finalizing.
  - Keep the docs-parity and file-version invariants.
  - Land in small PRs, each leaving the CLI fully working.
- **Ask first:**
  - Any public API shape the desktop bridge will depend on before the first desktop PR uses it.
  - New dependencies beyond gix.
  - Moving `mcp_server/`.
  - Merging `dev/desktop` into main.
- **Never:**
  - Change CLI behavior, output or exit codes as part of the extraction.
  - Move terminal-only code (TUI, REPL, `TtySink`, `TtyInterlocutor`) into `graph-runtime`.
  - Publish to crates.io.

## Success criteria

1. `crates/graph-runtime` exists, and `graph-cli` depends on it. `graph-cli/src/runtime.rs` and `graph-cli/src/packs/` are gone.
2. The `cargo tree` check above prints nothing.
3. `grep -rnE 'println!|eprintln!' crates/graph-runtime/src` prints nothing.
4. `mise run lint` and `mise run test` pass, and so do the graph-checks dogfood and drift gates.
5. `cargo run -p graph-runtime --example headless` runs a chat turn with a handoff and drafts, tries and saves a tool, using mock providers, inside a temp workspace.
6. With `git` absent from PATH, `graph pack add github` installs the pack, and the resulting lock matches the one the git implementation writes.
7. Each of a chat turn, a plan run and a workbench run can be cancelled mid-tool and returns within 1 second of the tool call ending.
8. graph's `dev/desktop` branch contains `graph-runtime`, and Loon Dive builds against it.

## Plan sketch

Five PRs against graph's `dev/desktop` branch, each leaving the CLI fully working. The desktop app pins that branch (not a release tag), and `dev/desktop` merges into main once the extraction is stable. The order follows the spike: slice 1 is days 1–3.

1. Create the crate. Move `Runtime`, `Workspace` and the chat session, and make `chat`/`ask` call them.
2. `ops/` as typed functions, with the CLI's `Outcome` wrapping them and the clap enums decoupled.
3. The workbench engine plus `WorkbenchEvent`.
4. Move `packs/`, then swap every git call for gix.
5. Cancellation.

## Open questions

None. Decided: typed structs, so a result is serialized once (to IPC by the desktop, to `Outcome` by the CLI); gix for every git operation; the desktop pins `dev/desktop`.
