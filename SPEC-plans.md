# Spec: plans

Module `plans` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). The plan view starts as YAML (DACI). Canvas: "Plans · YAML view".

## v1 (shipped)

- **Plan list:** in the nav, grouped User / Packs / Built-in. A "Not loaded" group lists files that failed to parse and plans hidden for missing MCP servers, with the reason.
- **Plan page:**
  - header with a valid / not valid label, from `ops::plan::validate`;
  - problems and notes;
  - step outline (tool chips; control steps such as `route` and `map` shown as keywords);
  - YAML.
- **Detail pane:** step count, "used by" (agents whose tools name `plan__<id>`), and source.

## Not yet

- The graph view, and run and debug, are out of v1 per the DACI.
- Plans in the agent network (canvas "Plans in the network").
- Drafting plans in chat, which waits on the workbench engine move.

## Verified

- "Used by" and control-step detection are unit-tested.
- A live probe validated the built-in `compose_plan` (13 steps).
