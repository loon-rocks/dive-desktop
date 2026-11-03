# Spec: packs

Module `packs` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Packs stays its own section, pack tools are read-only, and the loon-rocks/packs repo is the registry (DACI). Canvas: Packs boards.

## v1 part 1 (shipped)

- **Installed packs list:** official badge, plus a warning when a requirement is unmet.
- **Pack page:**
  - official or community, layer and locked tag;
  - local edits against `packs.lock`;
  - a requirement checklist (graph version, OS, binaries, secrets, MCP servers) and the problems found;
  - the agents, plans and tools the pack adds.
- **Detail pane:** source, folder, license, homepage.

## v1 part 2 (shipped)

- **Available packs:** read from the loon-rocks/packs registry's tags, with the newest version of each.
- **Install:** from the registry or a git URL, to this project (when it has `./.graph`) or everywhere. Uses graph-runtime's `ops::pack::add`.
- **Update and remove:** from an installed pack's page.
- **After a change:** a report shows unmet requirements, warnings and MCP snippets. A missing secret links to Settings › Secrets.

## Verified (part 2)

- A live probe listed github and slack v1.0.0 from the registry, then installed, updated (up to date) and removed slack in a scratch project layer.

## Verified (part 1)

- Requirement lines are unit-tested.
- A live probe read the installed github pack: official, global, `github/v1.0.0`, 12 tools, nothing unmet.
