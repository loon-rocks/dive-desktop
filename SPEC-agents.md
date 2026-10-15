# Spec: agents

Module `agents` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Built overnight under Tyler's standing go-ahead. Canvas: "Agents · network view".

## v1 (shipped)

- **Agent list:** in the nav, grouped User / Packs / Built-in, with the official badge on registry packs.
- **Agent page:**
  - detail header with description;
  - "New thread with <agent>", which opens Chats with that agent picked;
  - a network view laid out by depth from the selected agent, up to three columns. It draws handoff and subagent edges, and shows agents that are referenced but missing as "not found".
- **Detail pane:** model, tools (chips typed by the `plan__` / `agent__` / tool prefix), subagents, handoffs, source, and the agent's YAML.

## Not yet

- **Network drafting:** the outline, adjust, draft, test and save flow from the NetDraft boards. It needs the workbench engine in graph-runtime (tasks 8–9, in progress) and the `drafting-engine` module (outline tools, several drafts at once, test runs of unsaved networks).
- **Plans and tools in the network:** "uses" edges to plans and tools aren't drawn yet.
- **Editing an agent** in a form.

## Verified

- Layout, depth cap, missing agents and edge paths are unit-tested.
- A live probe listed the workspace's agents with their YAML.
- Not checked on screen yet.
