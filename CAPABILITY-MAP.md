# Capability map: Loon Dive v1

Loon Dive, the desktop app for [graph](https://github.com/tylerdavis/graph): everything the workbench does, a chat experience, pack installs and tool management, running the graph engine in-process over the same files the CLI reads.

Decisions this map rests on are recorded in the stack DACI (closed 2026-10-14). The UI reference is the "graph desktop v1" design canvas. Each module spec links the boards it implements.

| Module id | Repo | Responsibility | Depends on | Spec |
|---|---|---|---|---|
| `graph-runtime` | graph | Library crate extracted from graph-cli: runtime wiring, conversations, workbench agents and drafting, plans, catalog, packs, config, events, as an API an embedding app calls | — | [SPEC-graph-runtime.md](SPEC-graph-runtime.md) |
| `secret-resolver` | graph | Resolve `${VAR}` from the environment, then the OS credential store; `graph secret` commands; pack env checks use the resolver | — | [SPEC-secret-resolver.md](SPEC-secret-resolver.md) |
| `drafting-engine` | graph | Network outline tools, agent_drafter → plan_drafter handoff, a draft pane holding several items, test runs of unsaved networks, forward references | `graph-runtime` | [SPEC-drafting-engine.md](SPEC-drafting-engine.md) |
| `app-shell` | desktop | Tauri 2 + Leptos app: window, nav, panes, keyboard shortcuts, theme switching, local builds | `graph-runtime` | [SPEC-app-shell.md](SPEC-app-shell.md) |
| `design-system` | desktop | Leptos components for agent/plan/tool: chip, row, card, node, header, status labels, light and Dimmed dark tokens | `app-shell` | [SPEC-design-system.md](SPEC-design-system.md) |
| `chats` | desktop | Threads, handoffs, subagent runs, tool-call and plan-run blocks, drafting inside chat | `design-system`, `graph-runtime` | — |
| `tools` | desktop | Catalog grouped User / Packs / MCP / Built-in, try form, MCP server management, "used by" | `design-system`, `graph-runtime` | [SPEC-tools.md](SPEC-tools.md) |
| `packs` | desktop | Install and update from the graph-packs registry (gix), official badge, pack contents, setting a missing secret | `design-system`, `secret-resolver` | [SPEC-packs.md](SPEC-packs.md) |
| `settings` | desktop | Settings, including Secrets (environment overriding the credential store) and theme | `app-shell`, `secret-resolver` | [SPEC-settings.md](SPEC-settings.md) |
| `agents` | desktop | Agents list, network view, agent detail, network drafting (outline, adjust, draft, test, save) | `chats`, `drafting-engine` | [SPEC-agents.md](SPEC-agents.md) |
| `plans` | desktop | Plans list, YAML view, plans in the network | `agents` | [SPEC-plans.md](SPEC-plans.md) |

Build order: `graph-runtime`, `secret-resolver` → `app-shell` → `design-system` → `chats`, `tools`, `packs`, `settings` → `drafting-engine` → `agents` → `plans`

The 8-day spike from the DACI is the first slice of `graph-runtime` (days 1–3) and `app-shell` (days 4–7). Day 8 (signing, updater, AppImage) is dropped: v1 is built and run locally.

## Out of v1

Plan graph rendering and debugger, workflow daemon, eval agents, web deployment, CLI/TUI as daemon clients, override/extend of pack tools, per-tool MCP disable, per-tool usage and cost, Windows builds, code signing and notarization, the in-app updater, published releases.

## Where specs live

Every module spec lives in this repo, named `SPEC-<module id>.md`, including the three modules implemented in the graph repo. graph's `docs/` is the public documentation site, so specs stay out of it; graph-side behavior changes still update graph's docs in the PR that implements them.
