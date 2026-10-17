# Spec: one transcript for chats and drafts

Part of `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Replaces the draft page's own transcript.

## Objective

Chats and drafts show a conversation the same way. Today they have two renderers built on two data paths:

- **Chats** render persisted thread entries (`EntryView` → `Block`/`Part`) plus a live `Transcript` of `RunEvent`s.
- **Drafts** render `DraftLine`s, which come from `DraftEvent`s live and from `DraftHistory` on reopen.

Every transcript feature landed on the chat page first. Drafts are missing Sent/Done stamps, the waterfall, model rows and costs. Their interview and restate cards are guessed at reply time from the network signal, so they fail to appear live and never appear on reopen.

A draft session is a thread with the same entry kinds as a chat. Drafts should therefore render through the chat transcript. The only things that belong to drafting are the network pane, the approval queue, and richer rendering for a few workbench tool calls.

## Behavior

1. **One transcript component**, `chats::thread::ThreadEntries`. It renders a thread's persisted entries, the pending user message and the live turn. Both `ChatPage` and `DraftPage` use it.
2. **Drafts load their thread like a chat.** After each turn, and on reopen, the draft page fetches the persisted thread (`thread` command) and replaces the live turn with it. Until the first turn persists, the page shows only the pending message and the live turn.
3. **The live turn is the same `Transcript`.** The draft session forwards its conversation events as `RunEvent`s:
   - text deltas;
   - tool start and finish, with duration;
   - top-level model calls, with tokens and cost;
   - handoffs;
   - subagent runs;
   - finish.

   The draft page therefore shows the waterfall, the working label and the collapsed call groups exactly as a chat does.
4. **Tool cards.** A tool call can carry a card, which the core derives from the call's arguments and result. The transcript renders the card after the call row:
   - **`workbench__set_interview` with a question** shows its reply's lead-in, the confidence meter with what's missing, and the question with its guess.
   - **`workbench__set_interview` whose reply asks "Yes, no, or refine?"** shows the restate: the lead-in, the facts and the question.
   - **Any other `set_interview` or `propose_designs` call** shows its `reply` as the agent's text. Stop tools put the reply in the arguments, not in the message content.
   - **The first successful `workbench__set_sketch` after an interview** shows a divider: "You confirmed the restate · N% confident".
   - **`workbench__test_network`** shows the test answer card: the entry, passed or failed, and the answer.
5. **Subagent runs** render as the subagent block in both pages: agent, node, the tools it called with their status, its status, summary and time. This is live from events and persisted from the `subagent_run` entry.
6. **Draft-only overlays** stay on the draft page:
   - the approval queue, under the transcript;
   - Save and Discard notes, shown after the transcript for the session;
   - the network pane;
   - the "Wait for the test to finish" composer state.
7. **Sent and Done stamps, the waterfall and costs** appear in drafts because they come from the shared component.
8. **Every model call at any depth counts.** A turn's totals and the per-agent usage include model calls made inside tools: a subagent's own calls, a plan's steps, and prompt tools. These come from the `calls` graph saves on each tool result (store version 4, graph #205) and, live, from model call events flagged `nested`. They add to tokens, cost and the role legend, but not to the waterfall's segments, which show the turn's own time. In the call group they keep their structure: a tool that made calls is a collapsible row, collapsed by default, listing its own tool and model calls in order, and any of those that made calls nest the same way. A nested tool row shows how many calls it holds and, beside its time, the known cost of everything under it. Live, nested calls aren't shown as rows until the turn is saved, since their events don't say which tool made them. A builder's `agent__…` call is hidden as a row, but its time still counts toward the tools segment.
9. **The turn overview is for finding cost-sinks.** Under the turn's author: the waterfall bar, then one line of totals (turn time, cost, tokens). The bar is a button; clicking it shows the legend, one entry per model role with its time, calls and cost, then one per kind of call (plans, agents, tools, each in its type colour) with its time and calls. A batch of concurrent calls takes the colour of its longest call. The legend's open state is kept per turn.
10. **Tool rows don't inline their input.** Each top-level tool, plan or agent call row has an open-in-pane button, the same icon as the pane toggle. It shows on hover for calls that succeeded and always, in red, for calls that failed; failed rows have the failed surface. Clicking it opens the call in the right pane, revealing the pane if it's hidden: its name and status, who called it and how long it took, its input as YAML without line numbers, then its output (calls that succeeded) or its error (calls that failed). The output is an outline of its top-level keys, all closed to start, each with a one-line preview (the value, a count of items or keys, or a text's lines and size); opening a key shows its value, as YAML when it's structured. Output that isn't an object is one key, `result`. A back link returns to the thread's usage. The input and error come from the saved thread, so live rows and nested rows have no button.
11. **The thread's right pane is a slow-query log.** Below the agents and the usage totals (model calls, tokens, time, cost): **Model calls**, grouped by call site, role and model and ranked by cost, each with its calls, tokens, time, known cost and a bar for its share of the thread's cost. A call site is the agent's own turn or the step path inside a plan or subagent, with map indexes folded together. Then **Tools and plans**, grouped by name at any depth (built-in plan machinery and handoffs left out) and ranked by calls, each with its failures, total time and the cost of the model calls made inside it. Both are scoped to the open thread.

## Design

- **graph (`dev/desktop`, #204):** `WorkbenchEvent::AgentModelCall` carries the conversation's model calls, and `AgentToolFinished` carries `elapsed`.
- **ipc:**
  - `EntryView::Tool` gains `card: Option<ToolCard>` (`Interview`, `Restate`, `Reply`, `Confirmed`, `Test`).
  - `EntryView::Subagent` gains `node`, `tools`, `status`, `summary`, `is_error` and `seconds`.
  - `RunEvent` gains `SubagentStarted`, `SubagentTool` and `SubagentFinished`.
  - `DraftEvent` gains `Run { event }`, which replaces `Delta`, `ToolStarted`, `ToolFinished`, `TurnFinished` and the subagent variants.
  - `DraftOpened` drops `history` and carries `thread: Option<String>`.
  - `draft_send` returns `SendResult`.
  - `DraftHistory` is removed.
- **app:**
  - `chat::entries` derives cards and subagent detail for every thread, so a draft thread opened as a chat renders the same way.
  - `draft::translate` maps workbench events to `RunEvent`s, keeping only top-level agent model calls, as the chat sink does.
  - The chat sink forwards subagent events too.
- **ui:**
  - `blocks::group` adds `Part::Card` and `Part::Subagent`.
  - `ThreadEntries` holds the render code from `page.rs`.
  - `DraftState` keeps `view: Option<ThreadView>`, `live: Option<Transcript>`, `pending` and `notes` instead of `lines`.
  - `DraftLine`, `classify`, `replay` and `milestones` go away.

## Success criteria

1. A new draft's interview reply shows the confidence meter and the question with its guess while the session is open, and again after reopening the thread.
2. Draft turns show Sent and Done stamps, the waterfall with model and tool time, and model rows with costs, both live and persisted.
3. Builder runs show as subagent blocks live and after reopening, in drafts and in chats.
4. Chats look and behave as before, apart from subagent blocks.
5. Lint and tests pass, and `mise run shots` renders the chat and draft screens.

## Verified

- Unit tests cover the derivation of the interview, restate, confirmed and test cards, the hiding of context notes, subagent detail, event translation, and the live subagent lines.
- The card derivation ran over a real draft thread (a research-agent network). It produced the interview card, two restates, the confirmed divider, the test answer and four builder runs, and no context notes showed.
- `mise run shots` rendered the interview, restate, build and save boards and a chat thread in light and dark.
