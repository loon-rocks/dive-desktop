use leptos::prelude::*;

#[derive(Clone)]
pub struct PaletteEntry {
    pub label: String,
    pub detail: String,
    pub action: Callback<()>,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub open: RwSignal<bool>,
    pub entries: RwSignal<Vec<PaletteEntry>>,
}

impl Palette {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            entries: RwSignal::new(Vec::new()),
        }
    }

    pub fn register(&self, entries: impl IntoIterator<Item = PaletteEntry>) {
        self.entries.update(|current| current.extend(entries));
    }
}

pub fn is_shortcut(meta: bool, alt: bool, shift: bool, ctrl: bool, code: &str) -> bool {
    meta && !alt && !shift && !ctrl && code == "KeyK"
}

pub fn matches(query: &str, items: &[(&str, &str)]) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    let mut ranked: Vec<(usize, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, (label, detail))| {
            let label = label.to_lowercase();
            if label.starts_with(&query) {
                Some((0, index))
            } else if label.contains(&query) {
                Some((1, index))
            } else if detail.to_lowercase().contains(&query) {
                Some((2, index))
            } else {
                None
            }
        })
        .collect();
    ranked.sort();
    ranked.into_iter().map(|(_, index)| index).collect()
}

pub fn step(selected: usize, count: usize, down: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if down {
        (selected + 1) % count
    } else {
        (selected + count - 1) % count
    }
}

#[component]
pub fn PaletteOverlay(palette: Palette) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);
    let visible = move || {
        let entries = palette.entries.get();
        let items: Vec<(&str, &str)> = entries
            .iter()
            .map(|entry| (entry.label.as_str(), entry.detail.as_str()))
            .collect();
        matches(&query.get(), &items)
            .into_iter()
            .map(|index| entries[index].clone())
            .collect::<Vec<_>>()
    };
    let close = move || {
        palette.open.set(false);
        query.set(String::new());
        selected.set(0);
    };
    let run = move |entry: PaletteEntry| {
        close();
        entry.action.run(());
    };
    let input_ref = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if palette.open.get() {
            if let Some(input) = input_ref.get() {
                let _ = input.focus();
            }
        }
    });
    view! {
        <Show when=move || palette.open.get()>
            <div class="palette-scrim" on:click=move |_| close()></div>
            <div class="palette" role="dialog" aria-label="Command palette">
                <input
                    node_ref=input_ref
                    class="palette-input"
                    placeholder="Jump to…"
                    aria-label="Jump to"
                    prop:value=move || query.get()
                    on:input=move |event| {
                        query.set(event_target_value(&event));
                        selected.set(0);
                    }
                    on:keydown=move |event| match event.key().as_str() {
                        "Escape" => close(),
                        "ArrowDown" | "ArrowUp" => {
                            event.prevent_default();
                            let count = visible().len();
                            selected.update(|s| *s = step(*s, count, event.key() == "ArrowDown"));
                        }
                        "Enter" => {
                            if let Some(entry) = visible().into_iter().nth(selected.get_untracked()) {
                                run(entry);
                            }
                        }
                        _ => {}
                    }
                />
                <ul class="palette-list" role="listbox">
                    {move || {
                        let entries = visible();
                        if entries.is_empty() {
                            return view! { <li class="palette-empty">"Nothing matches."</li> }.into_any();
                        }
                        entries
                            .into_iter()
                            .enumerate()
                            .map(|(index, entry)| {
                                let label = entry.label.clone();
                                let detail = entry.detail.clone();
                                view! {
                                    <li
                                        role="option"
                                        class="palette-item"
                                        aria-selected=move || (selected.get() == index).to_string()
                                        on:mouseenter=move |_| selected.set(index)
                                        on:click=move |_| run(entry.clone())
                                    >
                                        <span class="palette-label">{label}</span>
                                        <span class="palette-detail">{detail}</span>
                                    </li>
                                }
                            })
                            .collect_view()
                            .into_any()
                    }}
                </ul>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: &[(&str, &str)] = &[
        ("Chats", "Section"),
        ("Agents", "Section"),
        ("Plans", "Section"),
        ("Packs", "Section"),
        ("triage", "Agent · project"),
    ];

    #[test]
    fn command_k_opens_the_palette_and_nothing_else_does() {
        assert!(is_shortcut(true, false, false, false, "KeyK"));
        assert!(!is_shortcut(true, true, false, false, "KeyK"));
        assert!(!is_shortcut(false, false, false, false, "KeyK"));
        assert!(!is_shortcut(true, false, false, false, "KeyB"));
    }

    #[test]
    fn an_empty_query_lists_everything_in_order() {
        assert_eq!(matches("  ", ITEMS), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn prefix_matches_rank_before_substring_and_detail_matches() {
        assert_eq!(matches("pa", ITEMS), vec![3]);
        assert_eq!(matches("a", ITEMS), vec![1, 0, 2, 3, 4]);
        assert_eq!(matches("agent", ITEMS), vec![1, 4]);
        assert!(matches("zzz", ITEMS).is_empty());
    }

    #[test]
    fn selection_wraps_in_both_directions() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }
}
