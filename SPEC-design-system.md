# Spec: design-system

Module `design-system` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). It depends on `app-shell`.

## Objective

A Leptos component library for everything that shows an agent, a plan or a tool, plus the shared controls around them. Every later section (`chats`, `agents`, `plans`, `tools`, `packs`, `settings`) builds from these components and never hand-rolls a treatment. A visual change then happens in one place and reaches every screen in both themes.

The source of truth is the design canvas:
- the "Agent · every treatment", "Plan · every treatment" and "Tool · every treatment" boards;
- "Type colors · network node options", where option 6, the overlapping badge, was chosen;
- the dark mirror, which uses the Dimmed palette.

The rules already decided:
- **Corners and borders:**
  - Corners are 4px on everything. The type icon badge or tile is the only fully round shape, with tiny dots and numbered step circles as the only exceptions. Nothing is pill-shaped.
  - Cards and run blocks carry a 3px top border in the type colour.
- **Type colours:**
  - agent `#6B46C1`, tint `#F0EBFA`, ink `#5A37A8`;
  - plan `#0E7C74`, tint `#E2F3F1`, ink `#0B6660`;
  - tool `#B0367C`, tint `#FAE9F2`, ink `#962C68`.
  - Each has a Dimmed equivalent, already in `tokens.css`.
- **Uniform types:** the three types get identical treatments. The filled icon (person, steps, wrench) and the colour carry the type; the shape never does.
- **Names:** long names ellipsize and show the full name as a title. They never wrap or spill.
- **Official packs:** marked with the blue rosette, titled "Official pack, from the loon-rocks/packs registry".
- **Wording:** "draft" for unsaved items, "testing" for an in-progress test, "User" for the user's own items.

### Components

All of them live in `crates/ui/src/ds/`. Each takes a `Kind` (`Agent`, `Plan`, `Tool`) wherever a type applies.

| Component | Treatment | States |
|---|---|---|
| `TypeIcon` | Filled icon at 12, 14, 15, 16, 17, 20 or 24 px, in the type ink unless told otherwise | — |
| `TypeTile` | Round tile in the type tint with the icon at 55% of its size. Solid variant: type colour with a white icon | dashed border when draft |
| `TypeLabel` | Uppercase 11px label in the type ink ("AGENT") | — |
| `Chip` | Inline reference in text, step lists and "used by": surface fill with a 1px border, 12px mono name, 12px icon in the type ink, 4px corners, max 220px (the "every treatment" boards' chip; the tint-filled chips on the restyled mock screens are superseded) | default, selected, draft (dashed + `draft` tag), queued (grey dashed), missing (struck through, amber, warning glyph), disabled |
| `Row` | List row: 15px icon, 13px mono full name, 11px source line, official badge and lock for pack items | default, hover (tint), selected (tint + inset 3px left rule in the type colour), focus, disabled, plus the status trail |
| `Card` | 240px card, 3px top border, 32px tile, type label, mono name, description, source footer | default, hover, selected, draft, plus the status trail |
| `DetailHeader` | 40px tile, 16px mono name, one-line "Type · source" that never wraps | user, pack (official + read-only), draft (dashed tile + `draft` tag) |
| `Node` | Network node: neutral body, 26px round badge in the type colour at left −10px with a 2px ground ring, mono name, sub line | default, hover, selected (type-colour ring), focus (accent outline), draft (dashed type border), queued and stub (grey badge, grey dashed border, `stub` tag), testing, ready, failed, missing, disabled |
| `DraftRow` | Draft-pane checklist row | queued, drafted, testing, ready, failed ("test failed · revising") |
| `StatusLabel` | 4px label with glyph | testing and running (spinner, blue), ready and done (check, green), failed (cross, red), not found (warning, amber), neutral |
| `Tag` | 11px label with a dashed border | — |
| `OfficialBadge`, `LockIcon` | The rosette with its title; the 12px lock for read-only | — |
| `Avatar` | 28px round tint with the icon, for agent message authors | — |
| `Button` | 4px button | primary (accent fill), secondary (bordered), ghost |

Edge styles for the network and plan views ship as tokens and an `EdgeLegend` component:
- handoff: accent, solid;
- subagent: orange `#A85410`, dashed 6 4;
- `transfer_back`: accent, dotted;
- uses: grey, dotted;
- step order: plan colour, solid.

Drawing the graph itself belongs to `agents` and `plans`.

### Gallery

A "Design system" page that exists only in dev builds, opened from ⌘K. It renders every component in every state, side by side in light and Dimmed, laid out like the canvas boards so the two can be compared. Once you approve it, the gallery replaces the canvas boards as the reference for these treatments.

Out of scope:
- tool-call and plan-run blocks, which belong to `chats`;
- graph layout, which belongs to `agents`;
- form controls beyond buttons, which come with `settings` and `tools` when they need them.

## Tech stack

Leptos 0.8.22 components in `crates/ui`, styled by plain CSS in `crates/ui/styles/ds.css` over the variables in `tokens.css`. No new dependencies.

## Commands

The existing `mise run dev | build | test | lint`. `lint` gains a check that no hex colour appears outside `styles/tokens.css`:

```bash
! rg -n '#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b' crates/ui/src crates/ui/styles --glob '!tokens.css'
```

## Project structure

```
crates/ui/src/ds/
  mod.rs          Kind, re-exports
  icons.rs        TypeIcon, status glyphs, OfficialBadge, LockIcon
  identity.rs     TypeTile, TypeLabel, Avatar
  chip.rs  row.rs  card.rs  header.rs  node.rs  draft_row.rs  status.rs  tag.rs  button.rs  edges.rs
  state.rs        state enums and the state → class mapping every component shares
  gallery.rs      the dev-only gallery page
crates/ui/styles/ds.css
crates/ui/styles/tokens.css     gains status, edge and node tokens with Dimmed values
```

## Code style

```rust
#[component]
pub fn Chip(kind: Kind, name: String, #[prop(default)] state: ItemState) -> impl IntoView {
    view! {
        <span class=chip_classes(kind, state) title=name.clone()>
            <TypeIcon kind size=12 />
            <span class="ds-name">{name}</span>
            {state.trail()}
        </span>
    }
}
```

- Components carry no inline colours. Each sets classes (`ds-chip`, `kind-agent`, `state-draft`), and `ds.css` maps classes to tokens.
- State is an enum, never a string. The same `ItemState` drives chips, rows, cards, nodes and their status trails, so a state looks the same everywhere.
- No comments in code. Conventional commits.

## Testing strategy

- Native unit tests for the pure parts:
  - the state → class mapping for every component;
  - status labels and glyphs per state;
  - which states get a trail (`draft`, `queued`, `stub`, the status labels);
  - the official and read-only rules per source.
- The lint check above guards against stray hex colours.
- Visual review is the gallery in both themes, approved by you before any section adopts the components. The release launch check runs as usual.

## Boundaries

- **Always:**
  - Match the canvas.
  - Give every new token a Dimmed value in the same PR.
  - Work in a worktree.
- **Ask first:**
  - Any treatment, colour or size the canvas doesn't show.
  - Changing a decided rule (corners, top borders, uniform types).
  - Adding a component no section has asked for yet.
- **Never:**
  - Pill shapes.
  - Per-type shapes.
  - Hex colours in components.
  - Wrapping names.

## Success criteria

1. Every component in the table renders in every listed state in the gallery, in light and Dimmed, matching the canvas boards. You approve it by eye.
2. `rg` finds no hex colour outside `tokens.css`, enforced by `mise run lint`.
3. Every token in `tokens.css` has a Dimmed value.
4. The shell's existing nav icons and activity panel tool blocks are rebuilt on `TypeIcon` and the shared status styles, so nothing outside `ds/` draws a type treatment.
5. `mise run lint` and `mise run test` pass, and the release build loads its UI.

## Decisions

- Chips use the "every treatment" boards' style: surface fill with a border, not the tint fill on the mock screens.
- The gallery exists only in dev builds and opens from ⌘K.

## Open questions

None.
