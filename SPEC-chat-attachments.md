# Spec: one chat for every conversation, with attachments

Part of `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Follows [SPEC-transcript.md](SPEC-transcript.md), which gave chats and drafts one transcript; this gives them one page, one state and one backend path.

## Objective

A draft is a chat thread with a network attached. Today it is a separate page (`DraftPage`), a separate state (`DraftState`, with its own copy of the thread, live turn, pending message, composer text and error), a separate right pane (`DraftPane`) and separate commands (`draft_open`, `draft_send`, `draft_close`). Every chat feature has to be built twice or is missing from drafts: the open-in-pane button, the call detail and the usage logs exist only on chats.

Graph has the same split: a plain chat is a `Conversation`, a draft is a `Workbench`, and nothing on the thread says which it is, so clients guess from the agent.

The fix is one general idea, **attachments**: a thread can carry things it works on. The draft network is the first kind. A plan being edited, an eval run or a pack being authored would be later kinds, each added without touching the chat page.

## Behavior

1. **One chat page.** Every thread opens in `ChatPage` with one `ChatState`, one composer, one transcript and one right pane. The page knows nothing about drafts.
2. **Attachments.** A thread records its attachments as a list, e.g. `[{kind: "network"}]`. One attachment per thread for now; the list leaves room for more without a migration. When a second kind needs to share a thread, its rules get decided then: tool names, the default view, how composer locks combine, overlay order.
3. **Where an attachment plugs in.** The chat page has four fixed points and asks the thread's attachments what to put in each:
   - **Right-pane views.** An attachment's views come before the base views; the first is the default.
   - **Transcript overlays** under the transcript, such as the network's approval queue and its Save and Discard notes.
   - **Composer state**: a lock with a reason ("Wait for the test to finish") or a placeholder.
   - **Header actions** beside Delete.
4. **Usage is a base view.** Every thread has the usage view: the totals, the model-call log and the tools-and-plans log, and the call detail opened from a row's open-in-pane button. Call detail opens over the current view and its back link returns to it. A thread without attachments shows the usage view alone, with no view switcher.
5. **Drafts.** The network attachment's view (outline, graph, save state) is a draft's default right-pane view.
6. **The view rail is the standard for the right pane.** It is a 52px column of 36px icon buttons, the same size as the left rail's, on the pane's right edge, one per view in order (an attachment's views first, then the base views), each with a tooltip and an accessible name. The pane's show/hide button sits at the foot of the rail, replacing the separate right-pane button. The rail is always present, with the pane open or closed:
   - **Open:** the current view's button is pressed.
   - **Closed:** only the rail shows and no view is pressed; clicking a view opens the pane on it.
   - **Nothing to show:** a view with nothing in it has no button. The rail itself stays on every page, even an empty state with no views. When a pane has nothing to show it can't open, and its show/hide button is faded and disabled. On the left that's Packs, Settings and the design system, whose pages need no list; on the right it's any page without a view, such as a blank new chat or Settings › General.
   - **Clicking the current section** in the left rail toggles the left pane: it opens a closed pane and closes an open one. Clicking another section only switches section.

   It is a design-system component (`ds::ViewRail`), so any section's right pane can use it, not only chats.

   The left side gets the same treatment: the nav becomes a 52px icon rail on the window's left edge. From the top: the project picker (an icon button that opens the project menu beside the rail), then Chats, Agents, Plans, Tools and Packs, and at the foot Settings and the left pane's show/hide button. The left pane holds only the current section's content: its heading with the project's name under it, its actions and its list. With the pane closed, the rail stays.
7. **Starting a draft is starting a chat** with `network_drafter`: from "Build something new", from an item's edit entry point (with its `DraftStart` context, as today) or by picking the agent in a new chat. The backend attaches the network on the first send, because the agent reads networks.
8. **Lifecycle.**
   - **Save** marks the attachment saved; its view shows what was saved and where. The thread stays in Threads as a chat, and another message reopens the draft.
   - **Discard** throws away the unsaved network and marks the attachment discarded. The transcript stays.
   - **Delete**, in the header of every thread, asks for confirmation in a modal, then removes the thread and its attachments.
9. **What the model sees.** Each attachment adds sections to the agent's context, but only for agents that declare they read that kind (`attachments: [network]` in the agent's YAML). The sections from all attachments become one context note before an agent runs: at the start of a turn and after each handoff, written only when it differs from that agent's last note. Subagents get the sections in their system prompt for each run. Changes made during a run reach the agent through its tools' results.
10. **Old drafts.** Draft threads from before this change reopen under the new model if that takes no extra work; otherwise they are deleted, after asking.

## Design

- **graph** (a PR against `dev/desktop`, merged before the Dive work):
  - `graph-core`: `ThreadMeta.attachments: Vec<Attachment>` (`kind`, plus kind-specific fields), defaulting to empty for existing threads.
  - `graph-core`: an agent's YAML gains `attachments: [<kind>]`. It replaces the agent-name list in `workbench/agents/mod.rs::sections`.
  - `graph-runtime`: an attachment host interface. Each kind supplies its tools, `context(agent) -> Vec<String>`, its replay from the thread's entries, a view of its state, and its actions (the network's save and discard). The workbench's network becomes the first implementation.
  - `graph-runtime`: `Runtime::open_thread(id)` returns one session type (send, cancel, one event stream) and wires in the thread's attachments. Plain chats and drafts both open this way, in Dive and in `graph chat --thread`.
- **ipc:** `ThreadView` gains `attachments`, each with its kind and view. Network changes arrive as run events on the existing channel.
- **app:** `send_message` sends through the thread's session. `thread(id)` opens the session, restoring an attachment from its replay. `draft_open`, `draft_send` and `draft_close` go away. Answering approvals, save and discard stay as commands, called from the attachment's overlays and header actions.
- **ui:**
  - `ChatState` gains the thread's attachments. The page renders the four plug-in points from them.
  - The network's view, overlays, composer lock and header actions move from `DraftPage` and `DraftPane` into the network attachment's hooks.
  - `DraftPage`, `DraftPane`, `DraftState`'s thread state and the draft send path are removed.
  - `ds::ViewRail` renders a pane's views on its right edge, with the show/hide button at its foot, always present unless the pane has nothing to show.
  - A confirmation modal guards Delete.

## Rollout

1. This spec, and the right-pane options on the Chat board (the view rail, option E, on the right).
2. The graph PR.
3. Dive backend.
4. Dive UI, with the delete modal.
5. Removal of the draft-only code.

Each step is a commit on main.

## Success criteria

1. A draft and a chat open in the same page; a draft's rows have the open-in-pane button, and its call detail and usage logs work as on any chat.
2. Starting a draft from "Build something new", from an edit entry point and from the agent menu all produce a thread with a network attachment, and reopening it restores the network.
3. `graph chat --thread <draft>` reopens the draft with its network.
4. Save, Discard and Delete behave as above; Delete asks first.
5. No draft-only page, state or send command remains.
6. Lint and tests pass.
