use crate::ds::icons::OfficialBadge;
use crate::ds::identity::TypeTile;
use crate::ds::Kind;
use crate::shell::keys::{self, Command, Hint};
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Commands,
    Agents,
    Plans,
    Tools,
    Chats,
    Packs,
}

impl Group {
    const ITEMS: [Group; 5] = [
        Group::Agents,
        Group::Plans,
        Group::Tools,
        Group::Chats,
        Group::Packs,
    ];

    fn label(self) -> &'static str {
        match self {
            Group::Commands => "Commands",
            Group::Agents => "Agents",
            Group::Plans => "Plans",
            Group::Tools => "Tools",
            Group::Chats => "Chats",
            Group::Packs => "Packs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Network,
    Chat,
    Play,
    Wrench,
    Arrow,
    Panel,
    Gear,
    Keyboard,
    Camera,
    Stop,
    Pencil,
    Trash,
    Copy,
    Image,
    Folder,
    Lock,
    Server,
    Package,
    Sparkle,
    Eye,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Glyph(Glyph),
    Item(Kind),
    Chat,
    Pack,
    Project,
}

#[derive(Clone)]
pub struct Page {
    pub title: String,
    pub entries: Vec<PaletteEntry>,
}

#[derive(Clone)]
pub enum Act {
    Run(Callback<()>),
    Open(Page),
}

#[derive(Clone)]
pub struct PaletteEntry {
    pub label: String,
    pub detail: String,
    pub group: Group,
    pub icon: Icon,
    pub name: bool,
    pub official: bool,
    pub hints: &'static [Hint],
    pub act: Act,
    pub alt: Option<(String, Callback<()>)>,
    pub suggest: Option<u8>,
    pub recent: Option<u8>,
}

impl PaletteEntry {
    pub fn command(label: impl Into<String>, glyph: Glyph, act: Act) -> Self {
        Self {
            label: label.into(),
            detail: String::new(),
            group: Group::Commands,
            icon: Icon::Glyph(glyph),
            name: false,
            official: false,
            hints: &[],
            act,
            alt: None,
            suggest: None,
            recent: None,
        }
    }

    pub fn item(group: Group, icon: Icon, label: impl Into<String>, run: Callback<()>) -> Self {
        Self {
            group,
            icon,
            ..Self::command(label, Glyph::Arrow, Act::Run(run))
        }
    }

    pub fn keys(mut self, command: Command) -> Self {
        self.hints = keys::hints(command);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn named(mut self, official: bool) -> Self {
        self.name = true;
        self.official = official;
        self
    }

    pub fn alt(mut self, label: impl Into<String>, run: Callback<()>) -> Self {
        self.alt = Some((label.into(), run));
        self
    }

    pub fn suggest(mut self, order: u8) -> Self {
        self.suggest = Some(order);
        self
    }

    pub fn recent(mut self, order: u8) -> Self {
        self.recent = Some(order);
        self
    }

    fn opens_page(&self) -> bool {
        matches!(self.act, Act::Open(_))
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub open: RwSignal<bool>,
    pub entries: RwSignal<Vec<PaletteEntry>>,
    pub page: RwSignal<Option<Page>>,
}

impl Palette {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            entries: RwSignal::new(Vec::new()),
            page: RwSignal::new(None),
        }
    }

    pub fn show(self, page: Option<Page>) {
        self.page.set(page);
        self.open.set(true);
    }

    pub fn close(self) {
        self.open.set(false);
        self.page.set(None);
    }
}

pub struct Meta<'a> {
    pub label: &'a str,
    pub detail: &'a str,
    pub group: Group,
    pub suggest: Option<u8>,
    pub recent: Option<u8>,
}

impl<'a> From<&'a PaletteEntry> for Meta<'a> {
    fn from(entry: &'a PaletteEntry) -> Self {
        Self {
            label: &entry.label,
            detail: &entry.detail,
            group: entry.group,
            suggest: entry.suggest,
            recent: entry.recent,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub index: usize,
    pub heading: Option<&'static str>,
    pub number: Option<usize>,
}

const MOST_COMMANDS: usize = 6;
const MOST_PER_GROUP: usize = 5;
const MOST_NUMBERED: usize = 9;

fn score(query: &str, label: &str, detail: &str) -> Option<usize> {
    let label = label.to_lowercase();
    let detail = detail.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if !words
        .iter()
        .all(|word| label.contains(word) || detail.contains(word))
    {
        return None;
    }
    let first = words.first()?;
    Some(if label.starts_with(first) {
        0
    } else if label.contains(first) {
        1
    } else {
        2
    })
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
            score(&query, label, detail).map(|rank| (rank, index))
        })
        .collect();
    ranked.sort();
    ranked.into_iter().map(|(_, index)| index).collect()
}

fn headed(indices: Vec<usize>, heading: &'static str, numbered: bool) -> Vec<Row> {
    indices
        .into_iter()
        .enumerate()
        .map(|(at, index)| Row {
            index,
            heading: (at == 0).then_some(heading),
            number: (numbered && at < MOST_NUMBERED).then_some(at + 1),
        })
        .collect()
}

pub fn arrange(query: &str, metas: &[Meta], paged: bool) -> Vec<Row> {
    let pairs: Vec<(&str, &str)> = metas.iter().map(|meta| (meta.label, meta.detail)).collect();
    if paged {
        return matches(query, &pairs)
            .into_iter()
            .enumerate()
            .map(|(at, index)| Row {
                index,
                heading: None,
                number: (query.trim().is_empty() && at < MOST_NUMBERED).then_some(at + 1),
            })
            .collect();
    }
    if query.trim().is_empty() {
        let ordered = |key: fn(&Meta) -> Option<u8>| {
            let mut found: Vec<(u8, usize)> = metas
                .iter()
                .enumerate()
                .filter_map(|(index, meta)| key(meta).map(|order| (order, index)))
                .collect();
            found.sort();
            found
                .into_iter()
                .map(|(_, index)| index)
                .collect::<Vec<_>>()
        };
        let mut rows = headed(ordered(|meta| meta.suggest), "Suggestions", true);
        rows.extend(headed(ordered(|meta| meta.recent), "Recent", false));
        return rows;
    }
    let ranked = matches(query, &pairs);
    let of = |group: Group, most: usize| {
        ranked
            .iter()
            .copied()
            .filter(|index| metas[*index].group == group)
            .take(most)
            .collect::<Vec<_>>()
    };
    let mut rows = headed(
        of(Group::Commands, MOST_COMMANDS),
        Group::Commands.label(),
        false,
    );
    for group in Group::ITEMS {
        rows.extend(headed(of(group, MOST_PER_GROUP), group.label(), false));
    }
    rows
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

fn digit(code: &str) -> Option<usize> {
    let digit = code.strip_prefix("Digit")?.parse::<usize>().ok()?;
    (1..=MOST_NUMBERED).contains(&digit).then_some(digit)
}

#[component]
pub fn Keys(hints: &'static [Hint]) -> impl IntoView {
    hints
        .iter()
        .enumerate()
        .map(|(at, hint)| {
            view! {
                {(at > 0).then(|| view! { <span class="keys-or">"or"</span> })}
                <span class="keys">
                    {hint
                        .keys
                        .iter()
                        .enumerate()
                        .map(|(step, key)| view! {
                            {(hint.sequence && step > 0).then(|| view! { <span class="keys-then">"then"</span> })}
                            <kbd>{*key}</kbd>
                        })
                        .collect_view()}
                </span>
            }
        })
        .collect_view()
}

#[component]
fn EntryIcon(icon: Icon) -> impl IntoView {
    match icon {
        Icon::Item(kind) => view! { <TypeTile kind size=22 /> }.into_any(),
        Icon::Chat => view! {
            <span class="palette-tile">
                <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v11H9l-5 4z" fill="currentColor" /></svg>
            </span>
        }
        .into_any(),
        Icon::Pack => view! {
            <span class="palette-tile">
                <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7l9-4 9 4v10l-9 4-9-4z" fill="currentColor" /></svg>
            </span>
        }
        .into_any(),
        Icon::Project => view! {
            <span class="palette-tile">
                <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l9 5-9 5-9-5z" fill="currentColor" /><path d="M3 13l9 5 9-5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg>
            </span>
        }
        .into_any(),
        Icon::Glyph(glyph) => view! { <span class="palette-glyph"><GlyphSvg glyph /></span> }.into_any(),
    }
}

#[component]
fn GlyphSvg(glyph: Glyph) -> impl IntoView {
    let shape = match glyph {
        Glyph::Network => view! {
            <circle cx="6" cy="6" r="2.5" />
            <circle cx="18" cy="6" r="2.5" />
            <circle cx="12" cy="18" r="2.5" />
            <path d="M8 7.5l3 8M16 7.5l-3 8M8.5 6h7" />
        }
        .into_any(),
        Glyph::Chat => view! { <path d="M4 5h16v11H9l-5 4z" /> }.into_any(),
        Glyph::Play => view! { <path d="M7 5l12 7-12 7z" /> }.into_any(),
        Glyph::Wrench => view! { <path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3.5 17.5a1.8 1.8 0 0 0 2.5 2.5l5.8-5.8a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.3-.6-.6-2.3z" /> }.into_any(),
        Glyph::Arrow => view! { <path d="M5 12h14M13 6l6 6-6 6" /> }.into_any(),
        Glyph::Panel => view! { <rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16" /> }.into_any(),
        Glyph::Gear => view! {
            <circle cx="12" cy="12" r="3" />
            <path d="M12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1" />
        }
        .into_any(),
        Glyph::Keyboard => view! { <rect x="2" y="6" width="20" height="12" rx="2" /><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10" /> }.into_any(),
        Glyph::Camera => view! { <path d="M4 8h3l2-3h6l2 3h3v11H4z" /><circle cx="12" cy="13" r="3.5" /> }.into_any(),
        Glyph::Stop => view! { <rect x="6" y="6" width="12" height="12" rx="1" /> }.into_any(),
        Glyph::Pencil => view! { <path d="M4 20l4-1 11-11-3-3L5 16z" /> }.into_any(),
        Glyph::Trash => view! { <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /> }.into_any(),
        Glyph::Copy => view! { <rect x="8" y="8" width="12" height="12" rx="2" /><path d="M4 16V4h12" /> }.into_any(),
        Glyph::Image => view! { <rect x="3" y="4" width="18" height="16" rx="2" /><circle cx="9" cy="10" r="2" /><path d="M21 16l-5-5-9 9" /> }.into_any(),
        Glyph::Folder => view! { <path d="M3 6h7l2 2h9v11H3z" /> }.into_any(),
        Glyph::Lock => view! { <rect x="5" y="11" width="14" height="9" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /> }.into_any(),
        Glyph::Server => view! { <rect x="3" y="4" width="18" height="7" rx="1.5" /><rect x="3" y="13" width="18" height="7" rx="1.5" /><path d="M7 7.5h.01M7 16.5h.01" /> }.into_any(),
        Glyph::Package => view! { <path d="M3 7l9-4 9 4v10l-9 4-9-4zM3 7l9 4 9-4M12 11v10" /> }.into_any(),
        Glyph::Sparkle => view! { <path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5L18 18M6 18l2.5-2.5M15.5 8.5L18 6" /> }.into_any(),
        Glyph::Eye => view! { <path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" /> }.into_any(),
    };
    view! {
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {shape}
        </svg>
    }
}

#[component]
pub fn PaletteOverlay(palette: Palette) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);
    let shown = move || match palette.page.get() {
        Some(page) => page.entries,
        None => palette.entries.get(),
    };
    let rows = Memo::new(move |_| {
        let entries = shown();
        let metas: Vec<Meta> = entries.iter().map(Meta::from).collect();
        arrange(&query.get(), &metas, palette.page.with(Option::is_some))
    });
    let reset = move || {
        query.set(String::new());
        selected.set(0);
    };
    let close = move || {
        palette.close();
        reset();
    };
    let back = move || {
        palette.page.set(None);
        reset();
    };
    let activate = move |entry: PaletteEntry, second: bool| match (entry.act, entry.alt, second) {
        (_, Some((_, alt)), true) => {
            close();
            alt.run(());
        }
        (Act::Open(page), _, _) => {
            palette.page.set(Some(page));
            reset();
        }
        (Act::Run(run), _, _) => {
            close();
            run.run(());
        }
    };
    let entry_at = move |at: usize| {
        let row = rows.with_untracked(|rows| rows.get(at).cloned())?;
        shown().get(row.index).cloned()
    };
    let input_ref = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if palette.open.get() {
            palette.page.track();
            reset();
            if let Some(input) = input_ref.get() {
                let _ = input.focus();
            }
        }
    });
    let footer = move || {
        let entry = rows
            .with(|rows| rows.get(selected.get()).cloned())
            .and_then(|row| shown().get(row.index).cloned());
        let paged = palette.page.with(Option::is_some);
        let mut hints: Vec<(&'static str, String, bool)> =
            vec![("\u{2191}\u{2193}", "Navigate".to_string(), false)];
        if let Some(entry) = entry {
            let verb = match (&entry.act, entry.group) {
                (Act::Open(_), _) => "Choose",
                (_, Group::Commands) => "Run",
                _ if paged => "Choose",
                _ => "Open",
            };
            hints.push(("\u{21b5}", verb.to_string(), false));
            if let Some((label, _)) = entry.alt {
                hints.push(("\u{2318}\u{21b5}", label, true));
            }
        }
        if paged {
            hints.push(("\u{232b}", "Back".to_string(), false));
        }
        hints.push((
            "esc",
            if paged { "Back" } else { "Close" }.to_string(),
            false,
        ));
        hints
            .into_iter()
            .map(|(key, label, second)| view! { <span class="palette-hint" class:second=second><kbd>{key}</kbd>{label}</span> })
            .collect_view()
    };
    view! {
        <Show when=move || palette.open.get()>
            <div class="palette-scrim" on:click=move |_| close()></div>
            <div class="palette" role="dialog" aria-label="Command palette">
                <div class="palette-top">
                    {move || palette.page.get().map(|page| view! { <span class="palette-crumb">{page.title}</span> })}
                    <input
                        node_ref=input_ref
                        class="palette-input"
                        placeholder=move || if palette.page.with(Option::is_some) { "Search\u{2026}" } else { "Type a command or search\u{2026}" }
                        aria-label="Type a command or search"
                        prop:value=move || query.get()
                        on:input=move |event| {
                            query.set(event_target_value(&event));
                            selected.set(0);
                        }
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            let command = event.meta_key() && !event.alt_key() && !event.ctrl_key() && !event.shift_key();
                            if command {
                                if let Some(number) = digit(&event.code()) {
                                    event.prevent_default();
                                    event.stop_propagation();
                                    let at = rows.with_untracked(|rows| rows.iter().position(|row| row.number == Some(number)));
                                    if let Some(entry) = at.and_then(entry_at) {
                                        activate(entry, false);
                                    }
                                    return;
                                }
                            }
                            match event.key().as_str() {
                                "Escape" => {
                                    event.stop_propagation();
                                    if palette.page.with_untracked(Option::is_some) { back() } else { close() }
                                }
                                "ArrowDown" | "ArrowUp" => {
                                    event.prevent_default();
                                    event.stop_propagation();
                                    let count = rows.with_untracked(Vec::len);
                                    selected.update(|s| *s = step(*s, count, event.key() == "ArrowDown"));
                                }
                                "Enter" => {
                                    event.prevent_default();
                                    event.stop_propagation();
                                    if let Some(entry) = entry_at(selected.get_untracked()) {
                                        activate(entry, event.meta_key());
                                    }
                                }
                                "Backspace" if query.with_untracked(String::is_empty) && palette.page.with_untracked(Option::is_some) => {
                                    event.prevent_default();
                                    back();
                                }
                                _ => {}
                            }
                        }
                    />
                </div>
                <ul class="palette-list" role="listbox">
                    {move || {
                        let entries = shown();
                        let rows = rows.get();
                        if rows.is_empty() {
                            return view! { <li class="palette-empty">{format!("Nothing matches \u{201c}{}\u{201d}.", query.get().trim())}</li> }.into_any();
                        }
                        rows.into_iter()
                            .enumerate()
                            .map(|(at, row)| {
                                let entry = entries[row.index].clone();
                                let item = entry.group != Group::Commands;
                                let opens = entry.opens_page();
                                let clicked = entry.clone();
                                view! {
                                    {row.heading.map(|heading| view! { <li class="palette-group" role="presentation">{heading}</li> })}
                                    <li
                                        role="option"
                                        class="palette-item"
                                        aria-selected=move || (selected.get() == at).to_string()
                                        on:mousemove=move |_| if selected.get_untracked() != at { selected.set(at) }
                                        on:click=move |event| activate(clicked.clone(), event.meta_key())
                                    >
                                        <EntryIcon icon=entry.icon />
                                        <span class="palette-label" class:name=entry.name>
                                            <span class="palette-label-text">{entry.label.clone()}</span>
                                            {entry.official.then(|| view! { <OfficialBadge /> })}
                                        </span>
                                        {(item && !entry.detail.is_empty()).then(|| view! { <span class="palette-detail">{entry.detail.clone()}</span> })}
                                        <Keys hints=entry.hints />
                                        {opens.then(|| view! { <span class="palette-more" aria-hidden="true">"\u{203a}"</span> })}
                                        {row.number.map(|number| view! { <span class="palette-number"><kbd>"\u{2318}"</kbd><kbd>{number}</kbd></span> })}
                                    </li>
                                }
                            })
                            .collect_view()
                            .into_any()
                    }}
                </ul>
                <div class="palette-foot">{footer}</div>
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

    fn meta(
        label: &'static str,
        group: Group,
        suggest: Option<u8>,
        recent: Option<u8>,
    ) -> Meta<'static> {
        Meta {
            label,
            detail: "",
            group,
            suggest,
            recent,
        }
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
    fn every_word_has_to_match() {
        assert_eq!(matches("tri project", ITEMS), vec![4]);
        assert!(matches("tri plans", ITEMS).is_empty());
    }

    #[test]
    fn selection_wraps_in_both_directions() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn an_empty_query_shows_numbered_suggestions_then_recent_items() {
        let metas = [
            meta("New chat", Group::Commands, None, None),
            meta("Run a plan…", Group::Commands, Some(1), None),
            meta("Start a chat with…", Group::Commands, Some(0), None),
            meta("Why is triage slow", Group::Chats, None, Some(0)),
        ];
        let rows = arrange("", &metas, false);
        assert_eq!(
            rows,
            vec![
                Row {
                    index: 2,
                    heading: Some("Suggestions"),
                    number: Some(1)
                },
                Row {
                    index: 1,
                    heading: None,
                    number: Some(2)
                },
                Row {
                    index: 3,
                    heading: Some("Recent"),
                    number: None
                },
            ]
        );
    }

    #[test]
    fn a_query_groups_commands_first_then_each_kind_unnumbered() {
        let metas = [
            meta("triage", Group::Agents, None, None),
            meta("Start a chat with triage", Group::Commands, None, None),
            meta("Why is triage slow", Group::Chats, None, None),
            meta("trim", Group::Tools, None, None),
        ];
        let rows = arrange("tri", &metas, false);
        let order: Vec<(usize, Option<&str>)> =
            rows.iter().map(|row| (row.index, row.heading)).collect();
        assert_eq!(
            order,
            vec![
                (1, Some("Commands")),
                (0, Some("Agents")),
                (3, Some("Tools")),
                (2, Some("Chats"))
            ]
        );
        assert!(rows.iter().all(|row| row.number.is_none()));
    }

    #[test]
    fn each_kind_shows_at_most_five_results() {
        let names = ["a1", "a2", "a3", "a4", "a5", "a6"];
        let metas: Vec<Meta> = names
            .iter()
            .map(|name| meta(name, Group::Agents, None, None))
            .collect();
        assert_eq!(arrange("a", &metas, false).len(), 5);
    }

    #[test]
    fn a_page_numbers_its_options_until_you_type() {
        let metas = [
            meta("chat", Group::Agents, None, None),
            meta("triage", Group::Agents, None, None),
        ];
        let rows = arrange("", &metas, true);
        assert_eq!(
            rows[1],
            Row {
                index: 1,
                heading: None,
                number: Some(2)
            }
        );
        assert!(arrange("tri", &metas, true)
            .iter()
            .all(|row| row.number.is_none()));
    }

    #[test]
    fn only_digits_one_to_nine_pick_a_row() {
        assert_eq!(digit("Digit1"), Some(1));
        assert_eq!(digit("Digit9"), Some(9));
        assert_eq!(digit("Digit0"), None);
        assert_eq!(digit("KeyA"), None);
    }
}
