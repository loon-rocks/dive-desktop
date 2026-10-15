# Spec: drafting-engine

Module `drafting-engine` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Implemented in the graph repo against `dev/desktop`, on top of the workbench engine in graph-runtime (graph-runtime tasks 8–9). Written overnight; the design questions marked **Decide** are for Tyler.

## Objective

Draft a whole agent network in one conversation, as the canvas NetDraft boards show:
1. propose an outline;
2. let the user adjust it;
3. draft each agent (and any missing plan or tool);
4. test the unsaved network;
5. save it all at once.

Today the workbench drafts one artifact at a time, and its drafters can't reach each other the way a network needs.

## Engine gaps (from the DACI)

1. **agent_drafter can only hand off to tool_drafter.**
   - It gains `plan_drafter`, so an agent that needs a plan gets one drafted.
   - `plan_drafter` returns with `transfer_back` when it was handed the conversation by another drafter. Today it always goes on to `plan_editor`.
2. **The draft pane holds one item.**
   - `DraftState.artifact` becomes an ordered list of artifacts, each with a kind (agent, plan, tool), a draft status (queued, drafted, testing, ready, failed) and its file.
   - `handoff_guard`'s park and restore becomes "the list persists across handoffs". Nothing is lost when a drafter hands the conversation over.
   - Saving saves every drafted item in dependency order: tools, then plans, then agents.
3. **No network outline.**
   - New native tools for the conversation agents:
     - `workbench__outline_network` sets the proposed agents, with name, one-line role, handoffs, subagents and needed plans and tools. The outline appears as queued items.
     - `workbench__update_outline` changes it.
   - A `network_drafter` agent (or an extended `agent_drafter`; **Decide**) runs the flow: outline, confirm, draft each queued agent through `workbench__set_artifact`, test, save.
4. **No test run of an unsaved network.**
   - `workbench__test_network` runs one conversation turn over the drafted, unsaved agents with a message the drafter or user chooses. It uses a temporary `AgentSet` layered over the real one, and the same `Drafted` overlay that saved items use.
   - It reports which agents ran and the handoffs taken. A failure marks the agent `failed`, and the drafter revises it ("test failed · revising").
5. **References to agents not yet drafted are unresolved.**
   - While an outline exists, agent validation accepts handoffs and subagents that name queued items. The draft pane shows them as stubs.
   - Saving refuses while any reference is still a stub.

## Desktop side

The `agents` module adds network drafting on top. Chats gains drafting mode:
- front_desk and the drafters;
- the draft pane in the right pane, rendered with ds `DraftRow`s, the YAML of the selected item, and Save N / Discard;
- the network view drawing the outline with draft-state nodes, using the node states already in the design system.

## Tasks (one PR each against `dev/desktop`)

1. Draft list in `DraftState`, with handoffs keeping the list. The TUI shows the list; existing screenshot tests are updated deliberately.
2. agent_drafter → plan_drafter handoff, and plan_drafter's `transfer_back` when it was handed the conversation.
3. Outline tools, plus forward-reference tolerance while an outline exists.
4. `workbench__test_network`.
5. `network_drafter` agent and prompt, plus the docs pages (the workbench guide and reference) in the same PR.

## Success criteria

- In the desktop app, "a triage agent that hands release questions to release_notes, which asks a reviewer before writing" produces an outline of three agents. It drafts them, a test turn passes, and one click saves all three files. `graph agent list` then shows them.
- The workbench TUI keeps working, with screenshot tests updated where the pane now lists several drafts.
- Docs describe outlines, the draft list and test runs.

Test runs use each agent's own `model` role, never a cheaper one: a test on another model says nothing about how the agent behaves.

## Decide

1. **Agent:** a new `network_drafter`, or extend `agent_drafter` to handle networks?
2. **Save:** should saving drafted plans and tools go with the network all at once, or be saved first as each one is drafted? This spec assumes all at once.
