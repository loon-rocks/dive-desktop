# Spec: settings

Module `settings` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Canvas: "Settings · Secrets".

## v1 part 1 (shipped)

Tabs:
- **General:** theme.
- **Models:** each role's provider, model and fallbacks.
- **Providers:** kind and base URL, and either "configured" or which secrets are not set. A count shows on the tab.
- **Config layers:** global and project paths, whether each is present and its version, migrate notices, and the data directory.

A note points to Tools for MCP servers.

## Next

- **Secrets tab:**
  - environment versus Keychain per referenced name;
  - set and replace;
  - remove from Keychain;
  - no OS-auth gate on reveal, and no "save environment value to Keychain" in v1 (secret-resolver decisions).
  - Waits on the secret resolver in graph (in progress).

## Verified

- The missing-secret count is unit-tested.
- A live probe matched the real config.
