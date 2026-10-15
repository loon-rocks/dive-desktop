# Spec: chats

Module `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Depends on `design-system` and `graph-runtime`. Written and built while Tyler was away overnight under his standing go-ahead; review items are listed at the end.

## Objective

Chat with any agent in the open workspace the way `graph chat` does, in the app. Threads are the same files the CLI reads. Canvas reference: "Chats · thread with your agent".

## Scope (v1)

- **Thread list** in the nav when Chats is selected: title, active agent and age. Also a new-chat button.
- **Thread view:**
  - user messages;
  - agent messages, with avatar and author in agent ink;
  - tool calls, as a tool chip with done, failed or no-result status;
  - handoffs, shown as dividers with agent chips;
  - subagent runs, shown as dashed orange blocks.
- **Streaming:** a sent turn streams into the view live, with text, tool status and a "working" label. When it finishes, the persisted thread replaces the live view.
- **Stop:** stops the turn. It finishes the tool call in flight, then stops, and nothing is persisted.
- **Questions:** a question from a plan's `ask` step shows inline as a form.
- **Composer:**
  - Enter sends; Shift+Enter adds a line.
  - New chats pick their agent from the workspace's agents (default `chat`).
- **Delete:** removes a thread.
- **Workspace switch:** the thread list and agents reload when the workspace changes.

Out of v1 here:
- **Drafting inside chat**, such as front_desk, agent_drafter and the draft pane. That needs the workbench engine in graph-runtime (graph-runtime tasks 8–9) and `drafting-engine`.
- **Thread search and filter.**
- **Markdown rendering:** text renders as plain pre-wrapped text.

## Design

- **Core:**
  - `threads`, `thread`, `delete_thread`, `agents` and `send_message` commands.
  - `send_message` resolves or starts the thread through `ChatStart`, opens a `ChatSession` with the `UiInterlocutor` and a run-scoped `CancelHandle`, and streams over the bridge channel.
  - Persisted `ThreadEntry`s become display `EntryView`s in `crates/app/src/chat.rs`. Tool results resolve their calls by id; blank assistant text is dropped.
- **UI:** `crates/ui/src/chats/` holds `ChatState` (signals plus send, stop, open and reload), `ThreadList` and `ChatPage`.

## Success criteria

1. Sending in a new chat creates a thread, which appears in the list and opens. Sending again continues it, and `graph thread list` shows the same thread.
2. Tool calls, handoffs and subagent runs from CLI-created threads render as described.
3. Stop ends a running turn, and the thread keeps only what was persisted before.
4. Lint, tests and the release launch probe pass.

## Verified

- The core conversion is unit-tested.
- A live probe ran the real send path twice against a scratch workspace: a new thread, then a continued one with 4 messages, with the view converting correctly.
- Not verified on screen, since there is no screen capture. Tyler to check the layout in the morning.
