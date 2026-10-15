# Plan: design-system

Implements [SPEC-design-system.md](../../SPEC-design-system.md). PRs go to main, each from its own worktree.

## Approach

**Port from the generator, not from screenshots.** `gen_types.py`, the script behind the canvas "every treatment" boards, defines each treatment exactly: sizes, padding, border widths and per-state colours (`frame`, `state_trail`, `chip`, `row`, `card`, `header`, `node`, `draftrow`, `pill`, `tag`). Each component ports one of these functions. Its inline styles become `ds.css` rules keyed by class, and its hex values become tokens.

**Tokens first, with Dimmed values computed the same way as the canvas mirror.**
- New tokens for the status families, each with background, foreground and border:
  - testing/running: `#E6EBFA`, `#1E3A94`, `#8EA2E0`;
  - ready/done: `#E3F1E6`, `#1F5129`, `#9CC7A5`;
  - failed: `#FBEAE6`, `#A3341F`, `#D98C7C`;
  - missing: `#FBF0D9`, `#7A4E00`, `#C99A3C`;
  - neutral.
- Also the queued grey (`#C9C6BE`), the subagent orange (`#A85410`) and the edge greys.
- Their Dimmed values come from the same `dark()` mapping `sync_dark.py` uses, so the gallery's dark half matches the canvas dark mirror.

**One state type.** `ItemState` covers every state the boards draw:
- `Default`, `Hover`, `Selected`, `Focus`, `Draft`;
- `Queued`, `Stub`;
- `Testing`, `Running`, `Ready`, `Done`, `Failed`, `Missing`;
- `Disabled`.

Each component accepts the states it supports. Hover and focus come from CSS (`:hover`, `:focus-visible`), not props; the gallery forces them with `state-hover` and `state-focus` classes so every state can be seen at once.

**Gallery built alongside.**
- Each task adds its components' sections to the gallery.
- The gallery lays out a board per type, like the canvas.
- Each board is rendered twice, inside `data-theme="light"` and `data-theme="dark"` containers, so both themes are visible together.

## Tasks and order

```
1 foundations ──> 2 items ──> 3 node + edges ──> [gallery approval] ──> 4 adopt in the shell
```

The sequence is strictly linear: each task builds on the previous one's tokens and gallery.

## Checkpoint

After task 3 you review the gallery against the canvas boards in both themes. Task 4 and every later section wait for that approval.

## Risks

| Risk | Mitigation |
|---|---|
| Hover and focus states can't be shown statically | Gallery-only `state-hover` and `state-focus` classes mirror the `:hover` and `:focus-visible` rules |
| Dimmed values for the new tokens drift from the canvas mirror | They are computed with the mirror's own `dark()` function in a one-off script, and the values are listed in the task 1 PR |
| The hex lint flags SVG icons with literal colours (the rosette's `#2B4FC4`) | Icons use `currentColor` or `var(--…)` fills; the rosette takes `--accent` and `--on-accent` |
| The gallery leaks into release builds | It sits behind `cfg!(debug_assertions)` for both its ⌘K entry and its route, and the release launch check confirms the entry is absent |
