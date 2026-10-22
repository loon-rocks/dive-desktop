# Spec: settings

Module `settings` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Canvas: "Settings · Secrets".

## v1 part 1 (shipped)

Tabs:
- **General:** appearance and themes (see Themes).
- **Models:** each role's provider, model and fallbacks.
- **Providers:** kind and base URL, and either "configured" or which secrets are not set. A count shows on the tab.
- **Config layers:** global and project paths, whether each is present and its version, migrate notices, and the data directory.

A note points to Tools for MCP servers.

## Themes

- **General** has Appearance (System, Light, Dark; System is the default) and two pickers, "Light theme" and "Dark theme". System switches between the two picks as macOS changes.
- **Built-ins:** seven per mode from the canvas boards "Light mode · scheme options" and "Dark mode · scheme options". Light: Paper (default), Chalk, Linen, Mist, Cloud, Frost, Dawn. Dark: Dimmed (default), Ink, Graphite, Stone, Slate, Midnight, Dusk.
- **A theme is seven colours:** ground, surface, raised, border, ink, muted and accent. Every other colour token is either a fixed hue set once per mode, or derived by one `color-mix` rule in `tokens.css` from the base colours and fixed hues, with per-mode percentages (`--mix-*`). Built-ins carry no overrides.
- **Custom themes:** "New theme…" copies the selected theme into a custom one and opens the editor in the right pane. It has the seven colours, an Advanced list that overrides any single token, Show in Finder and Delete. The app shows the theme being edited live, and every change saves.
- **Storage:** `themes/<id>.toml` in Dive's data directory (`name`, `mode`, `[colors]`, optional `[overrides]`), editable by hand. Dive reloads within a second of a file changing. `settings.json` holds only `light_theme` and `dark_theme`; an unknown id falls back to the mode's default.
- `check-colours.sh` rejects hex and colour functions (`rgb`, `hsl`, `color-mix`, …) outside `tokens.css`, so every page draws from tokens.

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
