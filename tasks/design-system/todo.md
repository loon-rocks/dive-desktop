# Tasks: design-system

One PR per task, to main, each from its own worktree. "Verify" always includes `mise run lint`, `mise run test` and the release launch check.

- [x] **1. Foundations**
  - Acceptance:
    - `ds::Kind` and `ItemState`, with the state → class mapping.
    - The status, queued, edge and node tokens, each with a Dimmed value.
    - `ds.css` base rules.
    - The basic components: `TypeIcon`, `TypeTile` (solid and dashed variants), `TypeLabel`, `Avatar`, `Tag`, `StatusLabel` (spinner, check, cross and warning glyphs), `OfficialBadge` and `LockIcon`.
    - The gallery page with ⌘K "Design system", in dev builds only, showing the identity section per type and the status labels in both themes.
    - The hex-colour lint check added to `mise run lint`.
  - Verify:
    - Unit tests for the class mapping and status glyph and label selection.
    - The lint check fails on a planted hex value and passes after removing it.
  - Files: `crates/ui/src/ds/{mod,state,icons,identity,status,tag,gallery}.rs`, `crates/ui/styles/{tokens,ds}.css`, `crates/ui/index.html`, `crates/ui/src/app.rs`, `mise.toml`

- [x] **2. Items: chip, row, card, detail header, draft row, buttons**
  - Acceptance:
    - Each component matches its generator function in every state the spec lists, including:
      - the chip's missing state (struck through, amber, warning glyph);
      - the selected row's inset left rule;
      - the card's 3px top border and footer;
      - the header's user, pack and draft variants;
      - the draft row's five states.
    - `Button` comes in primary, secondary and ghost.
    - Each has a gallery section per type.
  - Verify:
    - Unit tests for which states get a trail.
    - Unit tests for the official badge and lock rules per source (User, a pack, Not saved).
  - Files: `crates/ui/src/ds/{chip,row,card,header,draft_row,button}.rs`, `crates/ui/styles/ds.css`, `crates/ui/src/ds/gallery.rs`

- [x] **3. Network node and edges**
  - Acceptance:
    - `Node` with the overlapping 26px badge and every state the spec lists for nodes.
    - `EdgeLegend` with the five edge styles.
    - Gallery sections matching "network node options" option 6 and the edges section of each type board.
  - Verify:
    - Unit tests for the node badge colour per state: type colour normally, grey for queued and stub, amber for missing.
    - Then **you review the gallery against the canvas in both themes.**
  - Files: `crates/ui/src/ds/{node,edges}.rs`, `crates/ui/styles/ds.css`, `crates/ui/src/ds/gallery.rs`

- [x] **4. Adopt in the shell**
  - Acceptance:
    - The nav section icons use `TypeIcon`.
    - The activity panel's tool lines and question buttons use the ds components.
    - The shell's own type and status styles are removed from `shell.css`.
    - Nothing outside `ds/` draws a type treatment.
  - Verify:
    - `rg` finds no `kind-`, `icon-agent`, `icon-plan` or `icon-tool` styling outside `ds.css`.
    - Visual check of the nav and activity panel in both themes.
  - Files: `crates/ui/src/shell/{icons,nav,activity}.rs`, `crates/ui/styles/shell.css`, `crates/ui/src/app.rs`
