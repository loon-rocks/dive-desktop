# Spec: packs

Module `packs` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Packs stays its own section, pack tools are read-only, and the graph-packs repo is the registry (DACI). Canvas: Packs boards.

## v1 part 1 (shipped)

- **Installed packs list:** official badge, plus a warning when a requirement is unmet.
- **Pack page:**
  - official or community, layer and locked tag;
  - local edits against `packs.lock`;
  - a requirement checklist (graph version, OS, binaries, secrets, MCP servers) and the problems found;
  - the agents, plans and tools the pack adds.
- **Detail pane:** source, folder, license, homepage.

## Next (part 2)

- **Available packs:** from the graph-packs registry.
- **Install:** to this project or everywhere.
- **Update, remove, and set a missing secret** (the SecretsPackSet board).

These need graph-runtime's typed pack ops (task 6, in progress) and, for secrets, the secret resolver.

## Verified

- Requirement lines are unit-tested.
- A live probe read the installed github pack: official, global, `github/v1.0.0`, 12 tools, nothing unmet.
