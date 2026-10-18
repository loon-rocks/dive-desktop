# Spec: editing agents, plans and tools in a chat

Part of `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Builds on [SPEC-chat-attachments.md](SPEC-chat-attachments.md) and [SPEC-drafting-engine.md](SPEC-drafting-engine.md). Canvas: "Editing in chat".

## Intent

Confirmed with Tyler on 2026-10-18.

- **Outcome:** an edit session is a chat thread with the items at fault attached. A lead editing agent reads the items and the evidence and proposes a fix. You refine it or say go, the items' builders make the edits (several at once when more than one item changes), and then you choose Test or Skip & Save.
- **Entry points:** each opens a new thread that links back to where it came from:
  1. a run's detail pane, opened by the row's existing details button: Improve, or Fix when the run errored;
  2. an item's detail view (Agents, Plans, Tools): Edit in chat.
- **Evidence:** from a run's detail pane, the call in question comes along: its input, its output or error, and its slice of the run. Test reruns that case against the edits. With no evidence, you or the agent supply an input.
- **Several items:** when the fix belongs elsewhere (a plan did poorly because of a tool it calls), the agent attaches the other item to the same thread after you approve, and Test runs them together.
- **Built-ins and packs** can be edited. Saving a built-in writes a project override; saving a pack item edits its installed copy. The save gate says which.
- **Constraint:** lightweight. The lead agent diagnoses, proposes and runs the gate; the builders write the files. No interview, no sketch.
- **Out of scope:** editing inside the original thread; creating new items from scratch (the drafter's job), though an edit may add one when it splits a plan or agent that does two jobs; evals beyond rerunning the one case; plain `chat` attaching items mid-conversation.

This replaces how the edit buttons work today, which open the item in `network_drafter` and run the full build (interview, sketch, builders, network test). It also overrides [SPEC-packs.md](SPEC-packs.md)'s "pack tools are read-only" for edit sessions.

## Behavior

1. **Starting.** Edit (from an item's detail view), Improve (from a run's detail pane) or Fix (the same, when the run errored). It opens a new chat with `network_editor` and the item attached, plus the evidence when there is some. The new thread's header links back to the thread the evidence came from.
2. **Proposing.** `network_editor` starts on its own, without waiting for a message: it reads the item and the evidence and replies with what it thinks went wrong and the change it proposes. You reply with feedback, which revises the proposal, or with go.
3. **Another item.** When the diagnosis points at a different item, `network_editor` asks to attach it (an approval naming the item and why). Approved, it joins the thread's items; declined, the agent works with what it has.
4. **Editing.** On go, `network_editor` runs each changed item's builder (`tool_drafter`, `plan_drafter`, `agent_drafter`) in one response, in parallel, with the agreed change as notes. Builders never talk to you. Each edit shows as a diff of the item against its saved file.
5. **The gate.** Once every builder has returned, the composer offers two actions:
   - **Test** counts as your approval: Dive sends the request to test and answers the test's own approval itself, so you confirm once. It reruns the evidence (or an input you give) against the edited items: an agent's turn for an agent, a plan run for a plan, a tool call for a tool. The result shows next to the original, before and after. A failed test goes back to `network_editor`, which proposes again.
   - **Skip & Save** saves without testing, marked untested.
   A test that passes enables Save. Any further change voids the test, as in drafting.
6. **Saving** reuses drafting's Save view (`network.rs::SaveView`) in the right pane, not a modal. Once the test passes (or on Skip & Save), the pane heads "Save edits" with a "test passed" badge, keeps the items' diagram, then lists **Writes, in order** (tools, plans, agents), one checkbox row per file with its type icon, path and a tag: overwrite, pack copy ("graph pack update would replace it") or override for a built-in. **Save to** (This project or Everywhere) shows only when a write is a built-in's override; files that already exist are written in place. Then Save edits · N files and Discard. One save writes every checked item.
7. **After saving** the thread stays a chat. Another message opens a new round of edits on the same items.
8. **Reopening** an edit thread restores its items, their edits and its evidence.

## Design

### graph (a PR against `dev/desktop`)

- **Several attachments per thread.** Lift the one-attachment cap: `ChatStart` holds a list of kinds, `thread_kinds` keeps every kind a host serves, `attachment::record` accepts several (one per kind), and `AttachmentHost::wire` adds to the conversation's `stop_tools`, `progress_tools` and handoff guards instead of replacing them.
- **An `evidence` attachment kind.** Read-only: the source thread and call, the item it concerns (kind and name), the input, and the output or error, copied into the thread's attachment record so the evidence survives deleting the source thread. Its context section shows them to agents that read `evidence`.
- **Items are network nodes.** The edited items live in the network attachment as nodes opened from their existing files, so the overlay, builders, test and save are the ones drafting uses. An edit thread is a network without a sketch.
- **`network_editor`**, a workbench agent reading `network` and `evidence`: proposes, asks to attach (`workbench__load_artifact` behind an approval), runs builders as subagents, and tests with `workbench__test_network` against the evidence input. It never writes files.
- **`Start::Edit { items, evidence }`** opens the thread with `network_editor` active, the items opened as nodes and the evidence attached, and runs the first turn without a user message.
- **Opening is recorded.** Items opened at the start are written to the thread so replay restores them; today a reopened edit thread loses the item it was opened on.
- **Built-ins and packs open.** `artifact::existing` opens built-in and pack tools (today it refuses them), and saving a built-in writes the override file (`tools/builtin/<name>.yaml`, an agent or plan of the same name), a pack item its installed copy. The save result names the destination per item.

### ipc / app

- `DraftStart` gains `evidence` (source thread, call id) and `items`. The app builds the evidence from the source thread's entries.
- `AttachmentView` gains `Evidence`.

### ui

- **Entry points:** nothing new on the transcript's rows.
  - The run detail pane, opened by a row's existing details button, gets Improve for an agent or plan whose item resolves to a file Dive can open (user, project, pack or built-in); not for MCP tools, control steps or runs still going.
  - When the run errored (`is_error`), the same button reads Fix, and the failed call is the evidence.
  - Edit in chat is on each item's detail view, replacing today's drafter path.
- **Right pane:** an Items view (one card per item: kind, name, state, diff) and an Evidence view (the source link, input, output or error); after a test, Evidence shows before and after.
- **Transcript:** the proposal as an agent message; the attach request as an approval card; builder runs as the existing subagent cards.
- **Composer:** the gate strip, Test and Skip & Save, once the edits are in; after a passing test, Save.

## Validation: which agent edits

The builders were written for drafting from a sketch, so nothing assumes they are the right editors. A round of evals picks the editing agent before the editing work is called done; PR #212's builder edit mode is provisional until then.

- **Harness:** an `edit_eval` example next to `crates/graph-runtime/examples/network_eval.rs`, with cases in `.graph/evals/edits/`. Each case opens real files with `Start::Edit` and gives the agreed change.
- **Cases:** 14 per editor kind (plan, tool, agent), 42 in all, shared by every candidate: mostly small targeted changes (one parameter, one step, one prompt line), two reworks, one two-item edit, two **restructure** and two **optimization** cases per kind, drawn from real files of every origin (user, project, built-in, pack). A restructure case's symptom invites a wrong patch; it records that patch trap and the design network_editor should propose instead (four of the six are decision-model fixes). An optimization case treats context as scarce memory and tokens as clock cycles (writing costs several times what reading does, and reading is not cheap): its symptom invites a smaller budget or a faster model, and its expected design applies a constrained-systems pattern instead — index then seek, deltas since a watermark, a comparison-then-decision-model cascade, no data copied through a model, isolated workers that return pointers, or lazy loading. A change inside a large plan first extracts the stage it touches into its own composable plan, so the piece can be tested and improved alone (plan-14 does both). Each case is the source file, the change as you'd ask for it, and a **gold edit** written by hand: the change applied, every other line untouched.
- **You review the data set first.** The cases live in their own artifact ([Edit eval cases](https://claude.ai/artifact/NZqSdqPkRArbh8atcQkfjf)), where you comment on individual cases; no eval runs until you've signed off on it.
- **Scored against the gold edit, with absolute bars:**
  - lines outside the change byte-identical in at least 95% of cases;
  - the change fully made;
  - the name kept;
  - the file valid on the first `set_artifact`, or within two fix rounds.
- **Candidates, none presumed:**
  1. the builders as in #212, with the one-paragraph edit mode;
  2. the builders with a dedicated edit section in their prompts;
  3. a purpose-built editor (an agent per kind, or one editing agent) sharing the builders' kind rules and validation but with its own prompt;
  each on the `drafter` role and on one stronger model.
- **Decision rule:** the cheapest candidate that clears every bar. If no builder variant clears it, edits move to the purpose-built editor.

## Success criteria

1. Each of the three entry points opens a new thread with the item, and the first two with the evidence; the first reply is a proposal.
2. Go makes the edits through the builders, in parallel for several items.
3. Test reruns the evidence against the edits and shows before and after; Skip & Save saves marked untested.
4. A plan's edit thread can attach the tool it calls, after approval, and test both together.
5. A built-in saves as a project override and a pack item as its installed copy, each named in the save confirmation.
6. Reopening an edit thread restores its items, edits and evidence.
7. Each repo's tests and lint pass.
