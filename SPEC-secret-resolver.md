# Spec: secret-resolver

Module `secret-resolver` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). It is implemented in the graph repo and has no dependencies.

## Objective

A `${NAME}` reference resolves from the process environment first, then from the OS credential store, so API keys and tokens don't have to live in shell profiles or files. This applies everywhere graph expands env today. Config files keep `${NAME}`, and values are never written into config, project or data files.

The CLI and the desktop app share one resolver. That way `graph chat` in a terminal and the desktop app agree on what is set, which matters most for a desktop app launched from the Dock, where shell exports don't reach it.

Decided in the DACI (decision 6):
- Resolve from env, then the credential store.
- `graph secret set <NAME>` writes to the store.
- No dotenv support in v1.
- The desktop manages secrets in Settings › Secrets.

Where the resolver applies:

- **Config expansion** (`graph-config/src/load.rs`, `expand_env` :223). A name missing from both sources keeps today's behavior: it is recorded in `missing_env` on that provider or MCP server, loads, and errors when used. Elsewhere it fails the load.
- **User and pack tool env** (`graph-core/src/user_tools.rs`, `expand_env` :1093, including `${NAME:-default}`). The default applies only when both sources miss.
- **Pack requirements** (`graph-core/src/packs/requirements.rs`, `Machine::current` :20). A required env name counts as met when the store has it.
- **The drafter's one-off secrets for try runs** (`pipeline/drafter.rs` :378). The drafter asks only for names neither source has.

CLI surface (positional operands, per graph's CLI conventions):

| Command | Behavior |
|---|---|
| `graph secret set <NAME>` | Reads the value with hidden input on a TTY, or from stdin when piped; stores it under service `graph`, account `<NAME>` |
| `graph secret rm <NAME>` | Removes the stored value; not-found is a domain rejection, not an error |
| `graph secret list` | Every name referenced by the loaded config layers, user tools, pack tools and pack `requires.env`, with its source (`env`, `store`, `env (shadows store)`, `missing`) and where it is referenced; never prints values |
| `graph secret show <NAME>` | Source and references for one name; values are masked to the last 4 characters |

Every command returns an `Outcome`, so the commands are reachable through `--json` and the MCP server. `graph config check` reports a missing name from the resolver's view, so a name stored in the credential store is no longer reported unmet.

The listing has no index of stored names. The OS stores offer no portable enumeration, so the list is derived from references, matching the Settings › Secrets board ("Listed from ./.graph/config.toml, ~/.config/graph/config.toml and installed packs' requirements").

The desktop's Settings › Secrets and the Packs "set a missing secret" sheet call the same functions through `graph-runtime`. Their UI is specified in `settings` and `packs`, not here.

Out of scope:
- dotenv files.
- Per-project overrides of a stored value (open question in the DACI).
- Windows Credential Manager testing. The keyring crate supports it, but Windows is out of the first cut.

## Tech stack

`keyring` 4.2 over `keyring-core` 1.0, with the macOS Keychain and Linux Secret Service backends. The resolver lives in graph-core as a `SecretSource` trait with three implementations:
- `EnvSource`;
- `CredentialStore`, backed by keyring;
- `ChainedSource`, for env then store.

Tests and memory mode use an in-memory source. The `graph` container image and headless Linux without a Secret Service daemon get an unavailable store. That counts as a miss rather than an error, so CI keeps working on env alone.

## Commands

```bash
mise run test
mise run lint
graph secret set ANTHROPIC_API_KEY
printf %s "$TOKEN" | graph secret set GITHUB_TOKEN
graph secret list --json
```

## Project structure

```
crates/graph-core/src/secrets/
  mod.rs            SecretSource, Resolved { value, source }, ChainedSource
  env.rs            EnvSource
  store.rs          CredentialStore over keyring, service "graph"
  references.rs     collect ${NAME} references from config layers, tools and pack requirements
crates/graph-config/src/load.rs     expand_env takes a &dyn SecretSource
crates/graph-cli/src/commands/secret_cmd.rs
docs/reference/cli/secret.mdx, docs/reference/configuration.mdx, docs/reference/environment-variables.mdx
```

graph-config can't depend on graph-core. The `SecretSource` trait either lives in graph-config, or load takes a closure `Fn(&str) -> Option<String>`. The choice is settled in the Plan phase; either way the keyring backend sits in one crate only.

## Code style

graph's `CLAUDE.md` conventions apply. Secret-specific rules:
- Never log, trace, print, emit as an event, or record in telemetry a resolved value. Telemetry content capture never sees values, since redaction happens before the event.
- Masking shows at most the last 4 characters.
- Resolution is lazy and per lookup. No cache outlives one config load or one tool call, so a `graph secret set` takes effect on the next run without a restart.

## Testing strategy

**Unit tests:**
- `ChainedSource` precedence: env wins, the store fills a miss, and both missing gives `missing`.
- `${NAME:-default}` falls back only when both sources miss.
- An unavailable store counts as a miss.
- Masking.

**Integration tests:**
- Over an in-memory store:
  - config load fills a provider key from the store;
  - an MCP header comes from the store;
  - a pack's `requires.env` is met by the store;
  - `config check` no longer reports a stored name.
- Listing over temp-dir config layers and an installed fixture pack covers references, sources and shadowing.

**Live verification:**
- On macOS, set `ANTHROPIC_API_KEY` with `graph secret set` and run `graph ask` from a shell with the variable unset.
- On Linux, do the same in a container with a Secret Service daemon.
- Then confirm a container without one still runs on env alone.

**Docs:** a `graph secret` CLI reference page, plus configuration and environment-variable updates in the same PR, which the drift gate enforces.

## Boundaries

- **Always:**
  - Work in a worktree.
  - Run `graph_review_core` before finalizing.
  - Update the docs in the same PR.
  - Keep `missing_env` semantics for providers and MCP servers.
- **Ask first:**
  - Any change to config file format. None is expected, since `${NAME}` syntax is unchanged; if one becomes necessary it needs a version bump.
  - Reading from any store other than the OS credential store.
- **Never:**
  - Write a secret value to disk.
  - Accept a value as a command-line argument, where it would land in shell history.
  - Print or log a value.
  - Treat an unavailable store as an error.

## Success criteria

1. With `ANTHROPIC_API_KEY` unset in the shell and stored via `graph secret set ANTHROPIC_API_KEY`, `graph ask "hi"` succeeds on macOS and on Linux with Secret Service.
2. With both set, the environment's value is used, and `graph secret list` shows `env (shadows store)` for that name.
3. A pack whose `requires.env` names a stored secret loads with no unmet requirement, and `graph config check` agrees.
4. In the `graph` container image with no Secret Service, every existing CI flow passes unchanged on env alone.
5. `grep` over test output, logs and an OTLP capture from the integration tests finds no secret value.
6. `graph secret set NAME` with no TTY reads stdin, and `graph secret rm` on an unknown name exits 1 with a rejection, not a panic.
7. Docs pages exist for the new command, and the drift gate passes.

## Decisions

- Revealing a value in the desktop needs no OS authentication in v1. Adding a LocalAuthentication prompt later touches only the desktop's reveal action.
- "Save environment value to Keychain" is not in v1.

## Dev signing

Local builds are signed with an Apple Development certificate, so macOS's "Always allow" on a Keychain item survives rebuilds. Keychain keys an item's access to the signer's Team ID; a build signed without one (ad-hoc or self-signed) is keyed to its exact binary, so every rebuild prompts again.

- `GRAPH_DEV_SIGN_IDENTITY` in the gitignored `mise.local.toml` names the certificate, e.g. `Apple Development: name (ID)`.
- Signing happens only when it is set:
  - Loon Dive's `mise run dev` re-signs each rebuild through `scripts/cargo-signed.sh`, the runner `cargo tauri dev` builds with;
  - Loon Dive's `mise run build` re-signs the built app;
  - graph's `mise run install` re-signs the installed `graph` binary, so the CLI shares the Team ID and one "Always allow" covers both.
- Unset, builds stay ad-hoc signed and Keychain prompts after each rebuild.
- Nothing checked in depends on the identity; graph's CI and release workflows never reference it.
- Distributed builds use a Developer ID Application certificate from the same team, and are notarized.

## Open questions

None.
