# Tasks: graph-runtime

Each task is one PR against graph's `dev/desktop` branch, built in a worktree and reviewed with `graph plan run graph_review_core --input base=dev/desktop` before it is opened. "Verify" always includes `mise run lint` and `mise run test`. Move tasks touch more than 5 files, but every move is a `git mv` with import fixes only.

- [ ] **1. Create `graph-runtime` and move `Runtime` into it**
  - Acceptance:
    - `crates/graph-runtime` holds `Runtime`, `PipelineHooks`, `open_store` and the thread helpers. `graph-cli/src/runtime.rs` is gone.
    - A `Workspace` (a root path) builds the layer list for `load_from`: the global config plus `<root>/.graph/config.toml` when present.
    - `load_config` returns migrate notes instead of printing them, and graph-cli prints them as before.
    - The `GRAPH_STORAGE` override and `captures_content` reach `Runtime` as options set by graph-cli.
    - The CLAUDE.md crate map lists the new crate.
  - Verify:
    - Every CLI test passes unchanged.
    - `rg 'println!|eprintln!' crates/graph-runtime/src` is empty.
    - The spec's `cargo tree` check prints nothing.
  - Files: workspace `Cargo.toml`, `crates/graph-runtime/{Cargo.toml,src/lib.rs,src/runtime.rs}`, `crates/graph-cli/{Cargo.toml,src/main.rs}`, import fixes in graph-cli callers, `CLAUDE.md`

- [ ] **2. Chat session**
  - Acceptance:
    - A `ChatSession` covers the `chat_cmd` flow:
      - opens or resumes a thread;
      - creates the thread on the first message and titles it from that message;
      - runs `run_started`, then `run_turn`;
      - persists the turn;
      - deletes a thread created by a turn that failed;
      - `set_active_agent`.
    - `chat_cmd.rs` and `ask.rs` call it.
    - `examples/headless.rs` runs one turn with a scripted mock provider.
  - Verify:
    - New tests over `MemoryStore`: first-message thread creation, persistence, failure cleanup, handoff changing `active`.
    - `cargo run -p graph-runtime --example headless`.
    - `graph chat` live against the scratch config.
  - Files: `graph-runtime/src/chat.rs`, `graph-runtime/examples/headless.rs`, `graph-cli/src/commands/{chat_cmd,ask}.rs`
  - Checkpoint: the spike's days 1–3 exit, after which Loon Dive's `app-shell` starts.

- [ ] **3. Cancellation**
  - Acceptance:
    - A `CancelHandle` stops a chat turn, a plan run or a workbench run. It aborts through an `ExecutionGate` at the next tool boundary and drops the in-flight model call.
    - A cancelled chat turn persists nothing new.
    - Ctrl-C in `graph chat` behaves as today.
  - Verify: tests that cancel each of the three run kinds mid-tool, using a slow mock tool, and assert the call returns within 1 s of the tool ending and the store is unchanged.
  - Files: `graph-runtime/src/cancel.rs`, `graph-runtime/src/chat.rs`, `graph-runtime/src/runtime.rs`, the cancel-gate tests

- [ ] **4. Typed ops: threads, plans, config**
  - Acceptance:
    - `ops::thread` (list, show, rm), `ops::plan` (list, show, validate, migrate) and `ops::config` (show, path, check, migrate, init) return typed structs.
    - The graph-cli commands render text and build `Outcome` from them.
    - The plan-edit clap enums move to plain enums behind the optional `clap` feature.
  - Verify: `cli_contract.rs` and every `--json` test pass unchanged.
  - Files: `graph-runtime/src/ops/{mod,thread,plan,config}.rs`, `graph-cli/src/commands/{thread_cmd,plan_cmd,plan_edit,config_cmd}.rs`, `graph-cli/src/cli.rs`

- [ ] **5. Typed ops: tools, agents, MCP**
  - Acceptance: `ops::tool`, `ops::agent` and `ops::mcp` (list, tools, test) return typed structs, and the CLI and MCP server use them.
  - Verify: `mcp_server.rs` tests and the `--json` tests pass unchanged.
  - Files: `graph-runtime/src/ops/{tool,agent,mcp}.rs`, `graph-cli/src/commands/{tool_cmd,agent_cmd,mcp_cmd}.rs`

- [ ] **6. Move `packs/` and type the pack ops**
  - Acceptance:
    - `graph-cli/src/packs/` moves to `graph-runtime/src/packs/` with no logic change.
    - `ops::pack` (add, update, remove, list, plus the major-version flow) returns typed structs and a `PackError` enum.
    - The author commands stay in graph-cli, calling the moved code.
  - Verify: `pack_update.rs`, `pack_requirements.rs`, `pack_extraction.rs` and `pack_author.rs` pass unchanged.
  - Files: `git mv` of `packs/`, `graph-runtime/src/ops/pack.rs`, `graph-cli/src/commands/{pack_cmd,pack_cmd/major,pack_cmd/author}.rs`

- [ ] **7. Pack installs and updates through gix**
  - Acceptance:
    - `ls_remote` and `clone_at` use gix, with tags (annotated and lightweight), branches and the default branch resolved as before.
    - The lock sha and pack hash are identical to the git implementation's.
    - Build time and binary size changes are reported in the PR.
  - Verify:
    - Integration tests against a local bare repo.
    - `graph pack add github` in a container without `git`.
  - Files: `graph-runtime/Cargo.toml`, `graph-runtime/src/packs/{git,layer}.rs`, a new gix test module

- [ ] **7b. Author commands and test fixtures through gix**
  - Acceptance:
    - `toplevel`, `uncommitted`, `local_tags`, `export` and `annotated_tag` use gix, and `packs/git.rs` no longer spawns any process.
    - The `tar` binary is no longer invoked.
    - Repo-building test fixtures use a shared gix helper.
    - `rg 'Command::new\("(git|tar)"\)' crates --glob '!*user_tools_tests.rs'` is empty.
  - Verify:
    - `pack_author.rs` passes unchanged.
    - New status and export tests compare gix output with `git` output while CI still has `git`.
    - `graph pack check` and `graph pack release` work in a container without `git`.
  - Files: `graph-runtime/src/packs/git.rs`, `graph-runtime/src/packs/author.rs`, `graph-cli/src/commands/pack_cmd/{author,tests}.rs`, `graph-cli/tests/pack_author.rs`, the gix test helper

- [ ] **8. `WorkbenchEvent` (inside graph-cli)**
  - Acceptance:
    - The workbench engine files (`tools`, `artifact`, `runner`, `chat`, `effects`) send a neutral `WorkbenchEvent` over an `UnboundedSender<WorkbenchEvent>`.
    - `app.rs` maps it to one `Msg::Workbench` variant.
    - No engine file imports `app.rs`.
  - Verify:
    - The workbench screenshot tests and the reducer tests pass unchanged.
    - `rg 'use super::app|crate::workbench::app' crates/graph-cli/src/workbench/{tools,artifact,runner,chat,effects}.rs` is empty.
  - Files: `workbench/{event.rs (new),tools,artifact,runner,chat,effects,app}.rs`

- [ ] **9. Move the workbench engine and add `Workbench`**
  - Acceptance:
    - `agents/`, `artifact`, `tools`, `runner`, `chat` (as `sink`), `effects`, `fs_tools`, `event` and their prompts move to `graph-runtime/src/workbench/`.
    - A `Workbench` constructor takes `Runtime`, `Start`, the workspace root and an event sender, replacing the wiring in `run_workbench`.
    - The headless example drafts, tries and saves a tool.
  - Verify:
    - The screenshot tests pass unchanged.
    - `cargo run -p graph-runtime --example headless`.
    - `graph wb` live.
  - Files: `git mv` of the engine files, `graph-runtime/src/workbench/mod.rs`, `graph-cli/src/workbench/mod.rs`, `examples/headless.rs`

- [ ] **10. Move telemetry**
  - Acceptance:
    - `telemetry.rs` moves to `graph-runtime`.
    - The process-global exporter's init and shutdown stay with the embedding binary, which `graph-cli`'s `main` calls as before.
  - Verify: `tests/telemetry.rs` passes unchanged.
  - Files: `git mv telemetry.rs`, `graph-cli/src/main.rs`, `graph-runtime/src/lib.rs`
