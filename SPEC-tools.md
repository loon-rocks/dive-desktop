# Spec: tools

Module `tools` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Tools is a top-level section grouped User / Packs / MCP / Built-in, and MCP servers are managed here (DACI). Canvas: Tools boards.

## v1 (shipped)

- **Catalog without connecting MCP servers:** listing never connects them, to avoid the eager-connect rate-limit problem. Each server connects only when opened, and its tools then appear nested under it.
- **Tool page:**
  - inputs table from `input_schema`;
  - a Try form built from the same schema, running the tool through the agent toolbox and showing the JSON result and duration;
  - a warning when the tool isn't marked read-only.
- **MCP server page:** transport, target, missing secrets, connect / reconnect, its tools, and remove.
- **Connect MCP server:** adds a stdio command or HTTP URL as an `[mcp.<name>]` entry. It goes into the project config if the workspace has one, otherwise the global config, using `toml_edit`, so the rest of the file is preserved.
- **Remove:** deletes the entry from whichever layer defines it. Both add and remove reopen the workspace.
- **Detail pane:** "used by" (agents listing the tool) and the output schema.

## Not yet

- Editing user tools through `tool_drafter`, which waits on the workbench move.
- Per-tool MCP disable and pack-tool overrides are out of v1 (DACI).
- Switching to graph-runtime's typed `ops::tool` once it merges (the current code reads the same runtime data).

## Verified

- Server-name rules and the add/remove round trip are unit-tested.
- A live probe against the MCP reference server listed 15 tools, connected (13 tools), ran `everything__echo`, and an add/remove round trip left the config intact.
