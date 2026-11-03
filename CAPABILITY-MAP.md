# Capability map: Dive v1

Dive, the desktop app for [graph](https://github.com/loon-rocks/dive): everything the workbench does, a chat experience, pack installs and tool management, running the graph engine in-process over the same files the CLI reads.

Decisions this map rests on are recorded in the stack DACI (closed 2026-10-14). The UI reference is the "graph desktop v1" design canvas. Each module spec links the boards it implements.

| Module id | Repo | Responsibility | Depends on | Spec | Status |
|---|---|---|---|---|---|
| `dive-runtime` | graph | Library crate extracted from graph-cli: runtime wiring, conversations, workbench agents and drafting, plans, catalog, packs, config, events, as an API an embedding app calls | — | [SPEC-dive-runtime.md](SPEC-dive-runtime.md) | done (graph #177–#192) |
| `secret-resolver` | graph | Resolve `${VAR}` from the environment, then the OS credential store; `graph secret` commands; pack env checks use the resolver | — | [SPEC-secret-resolver.md](SPEC-secret-resolver.md) | done (graph #184, #188, #190) |
| `drafting-engine` | graph | network_drafter architect (interview, sketch, push back), kind drafters as subagent builders, a network draft in the pane, test runs of unsaved networks, forward references | `dive-runtime` | [SPEC-drafting-engine.md](SPEC-drafting-engine.md) | built (graph #197, #199, #200); 3 decisions open |
| `app-shell` | desktop | Tauri 2 + Leptos app: window, nav, panes, keyboard shortcuts, theme switching, local builds | `dive-runtime` | [SPEC-app-shell.md](SPEC-app-shell.md) | done |
| `design-system` | desktop | Leptos components for agent/plan/tool: chip, row, card, node, header, status labels, light and Dimmed dark tokens | `app-shell` | [SPEC-design-system.md](SPEC-design-system.md) | done; gallery awaiting Tyler's review |
| `chats` | desktop | Threads, handoffs, subagent runs, tool-call and plan-run blocks, drafting inside chat, one transcript for chats and drafts | `design-system`, `dive-runtime` | [SPEC-chats.md](SPEC-chats.md), [SPEC-transcript.md](SPEC-transcript.md), [SPEC-chat-attachments.md](SPEC-chat-attachments.md) | v1 done, incl. single-item drafting; drafts share the chat transcript; one chat with attachments in progress |
| `tools` | desktop | Catalog grouped User / Packs / MCP / Built-in, try form, MCP server management, "used by" | `design-system`, `dive-runtime` | [SPEC-tools.md](SPEC-tools.md) | v1 done |
| `packs` | desktop | Install and update from the loon-rocks/packs registry (gix), official badge, pack contents, setting a missing secret | `design-system`, `secret-resolver` | [SPEC-packs.md](SPEC-packs.md) | v1 done |
| `settings` | desktop | Settings, including Secrets (environment overriding the credential store), Storage (data folder, conversation and file backends, S3 with Keychain or AWS credentials, disk usage), built-in and custom themes | `app-shell`, `secret-resolver` | [SPEC-settings.md](SPEC-settings.md) | v1 done, incl. Secrets and Storage |
| `agents` | desktop | Agents list, network view, agent detail, network drafting (outline, adjust, draft, test, save) | `chats`, `drafting-engine` | [SPEC-agents.md](SPEC-agents.md) | v1 browse done; network drafting in the Chats draft pane |
| `plans` | desktop | Plans list, YAML view, plans in the network | `agents` | [SPEC-plans.md](SPEC-plans.md) | v1 done |
| `image-generation` | graph, desktop | Image models as a role type, the Gemini provider, file storage (file, memory, S3), images from MCP tools, the `generate_image` tool, images in chats, image cost in usage | `dive-runtime`, `chats`, `settings` | [Image generation spec](https://claude.ai/artifact/4ac92YXdkK3SyrrbGmduUM) | shipped: all four slices on main (2026-10-23); open items in the spec |
| `files-downstream` | graph, desktop | Every model that reads a file ref sees the image (agents, `infer`, `decide` via TypeSafe assets, solver), `images = false` on roles and fallbacks, plan checks for files sent to text-only roles or non-blob exec inputs, builder prompts on `$DIVE_OUT` | `image-generation` | [Images downstream spec](https://claude.ai/artifact/PRx7bXjXgtJ9ryFnRkhKrY) | engine shipped (dive #258, #259); desktop slice 3 waits on the [mocks](https://claude.ai/artifact/8LjvVxDp5S85aLMfyx9pUg) |

Build order: `dive-runtime`, `secret-resolver` → `app-shell` → `design-system` → `chats`, `tools`, `packs`, `settings` → `drafting-engine` → `agents` → `plans`

The 8-day spike from the DACI is the first slice of `dive-runtime` (days 1–3) and `app-shell` (days 4–7). Day 8 (signing, updater, AppImage) is dropped: v1 is built and run locally.

## Out of v1

Plan graph rendering and debugger, workflow daemon, eval agents, web deployment, CLI/TUI as daemon clients, override/extend of pack tools, per-tool MCP disable, per-tool usage and cost, Windows builds, code signing and notarization, the in-app updater, published releases.

## Where specs live

From 2026-10-22, new specs are claude.ai artifacts, and this map links to each one. Specs written before then stay in this repo as `SPEC-<module id>.md`, including the three modules implemented in the graph repo. graph's `docs/` is the public documentation site, so specs stay out of it; graph-side behavior changes still update graph's docs in the PR that implements them.
