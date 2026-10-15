# Plan: graph-runtime

Implements [SPEC-graph-runtime.md](../../SPEC-graph-runtime.md). All work lands as PRs against graph's `dev/desktop` branch, created from graph's main at v0.16.0 (`eb185d5`). Each PR leaves `mise run lint`, `mise run test` and the graph-checks gates green, with no change to CLI behavior.

## Workspace root (decided)

The engine resolves the project from the process's working directory:
- `project_config_path()`;
- the `./.graph/tools` and `./.graph/plans` defaults;
- user-tool subprocesses, which inherit the cwd (the github pack's `git_log` relies on this);
- the workbench's `FsTools`;
- pack layers.

Loon Dive sets the process cwd to the workspace root when it opens a workspace. When no project is open, it opens the global config folder, `~/.config/graph`, whose config resolves exactly as the CLI's would there. Switching workspaces stops running turns first. `graph-runtime` never changes the cwd itself.

Threading an explicit root through graph-config and graph-core instead stays possible later, without changing the desktop's API.

## Approach

Move code first, change it second. Each move PR is mechanical, so review can compare file by file. Each change PR is small.

### The typed-results pattern

The engine returns a struct; the CLI renders the text and builds the `Outcome` from it. Field names keep today's `--json` shape through serde renames, which the existing `cli_contract.rs` tests pin.

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSummary {
    pub id: String,
    pub title: String,
    pub message_count: usize,
    pub updated_at: DateTime<Utc>,
    pub owner: Option<String>,
    pub active: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreadList {
    pub threads: Vec<ThreadSummary>,
    pub count: usize,
}

pub async fn list_threads(store: &dyn Store) -> Result<ThreadList> { … }
```

Domain refusals become a typed error enum per command group, such as `PackError::AlreadyInstalled`. The CLI maps them to `Outcome::rejected`, so exit codes stay the same.

### gix everywhere

Every function in `packs/git.rs` moves to gix, so neither binary needs `git`.

| Today | gix |
|---|---|
| `ls_remote` (`ls-remote --symref`) | remote connect, ref listing with symrefs and peeled tags |
| `clone_at` (shallow clone of a ref) | shallow clone at a ref, worktree checkout, `.git` removed |
| `toplevel` | `gix::discover` |
| `uncommitted` (`status --porcelain -- .`) | `Repository::status` limited to the pack's path, with untracked files included and ignores honored |
| `local_tags` | `references().tags()` |
| `export` (`git archive` piped to `tar -xf`) | walk the tree at `ref:path` and write its blobs, keeping executable bits |
| `annotated_tag` | `Repository::tag` with the tagger from git config |

Test fixtures in `pack_cmd/tests.rs` and `tests/pack_author.rs` that build repos with `git` switch to a shared gix helper. `user_tools_tests.rs` keeps its `git` fixture, because the pack tools it tests call `git` themselves. The `tar` dependency goes away, and so does the `tar` binary.

## Order and dependencies

```
1 crate + Runtime ──┬─> 2 chat session ──> 3 cancellation
                    ├─> 4 ops: thread, plan, config ──> 5 ops: tool, agent, mcp ──> 6 ops: pack (move packs/)  ──> 7 gix installs ──> 7b gix author commands
                    └─> 8 WorkbenchEvent (in graph-cli) ──> 9 move workbench engine
10 telemetry move (after 1, anytime)
```

- The desktop's `app-shell` work can start after task 2.
- Task 3 is needed before `chats` ships.
- Tasks 4–7 are needed by `tools`, `packs` and `settings`.
- Tasks 8–9 are needed by `agents` and `plans`, and by drafting in `chats`.

Tasks that can run in parallel once task 1 lands: 2–3, 4–7, and 8–9.

## Checkpoints

- **After task 2:** `examples/headless.rs` runs a chat turn through the public API. This is the spike's days 1–3 exit, and Loon Dive's `app-shell` starts against `dev/desktop`.
- **After task 7:** a container with no `git` installs the github pack.
- **After task 9:** the workbench screenshot tests pass unchanged, and the headless example drafts, tries and saves a tool.

## Risks

| Risk | Mitigation |
|---|---|
| The workbench move (about 5,100 lines across 7 files) produces an unreviewable diff | Task 8 changes the coupling inside graph-cli, and task 9 is a pure `git mv` plus import fixes |
| Typed structs drift from today's `--json` shapes | `cli_contract.rs` and the pack integration tests stay in graph-cli unchanged; any diff in them is a failure |
| gix shallow clone of a tag behaves differently from `git clone --depth 1 --branch` (annotated tags, default branch) | Integration tests against a local bare repo with an annotated tag, a lightweight tag and a branch; lock sha and pack hash compared with the git implementation in the same test run |
| gix status differs from `git status --porcelain` on untracked or ignored files | Tests covering modified, staged, untracked, ignored and renamed files under the pack path, compared with `git status` output while `git` is still available in CI |
| A gix annotated tag lacks a tagger when git config has no `user.name`/`user.email` | Same refusal as `git tag -a` today, naming the missing config key |
| gix adds compile time and binary size to the `graph` CLI | Minimal gix features (blocking https via reqwest or curl, ssh through the system `ssh` binary); the build-time and binary-size difference is reported in the task 7 PR |
| The drift gate flags crate moves as undocumented behavior changes | CLI behavior is unchanged; the CLAUDE.md crate map is updated in task 1 |
| `dev/desktop` falls behind main | Merge main into `dev/desktop` after each graph release |
