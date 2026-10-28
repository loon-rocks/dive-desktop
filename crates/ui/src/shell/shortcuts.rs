use crate::section::Section;
use crate::settings::Tab;
use crate::shell::keys::{hints, Command, Hint};
use crate::shell::palette::Keys;
use crate::shell::panes::Pane;
use leptos::prelude::*;

pub struct Shortcut {
    pub label: &'static str,
    pub hints: &'static [Hint],
    pub note: &'static str,
}

const fn plain(keys: &'static [&'static str]) -> Hint {
    Hint {
        keys,
        sequence: false,
    }
}

const SEND: &[Hint] = &[plain(&["\u{21b5}"])];
const NEW_LINE: &[Hint] = &[plain(&["\u{21e7}", "\u{21b5}"])];
const QUICK_START: &[Hint] = &[plain(&["\u{2318}", "1\u{2013}9"])];
const MOVE: &[Hint] = &[plain(&["\u{2191}"]), plain(&["\u{2193}"])];
const RUN: &[Hint] = &[plain(&["\u{21b5}"])];
const SECOND: &[Hint] = &[plain(&["\u{2318}", "\u{21b5}"])];
const BACK: &[Hint] = &[plain(&["\u{232b}"])];
const CLOSE: &[Hint] = &[plain(&["esc"])];

fn row(label: &'static str, command: Command, note: &'static str) -> Shortcut {
    Shortcut {
        label,
        hints: hints(command),
        note,
    }
}

fn fixed(label: &'static str, hints: &'static [Hint], note: &'static str) -> Shortcut {
    Shortcut { label, hints, note }
}

pub fn sections() -> Vec<(&'static str, Vec<Shortcut>)> {
    vec![
        (
            "General",
            vec![
                row("Open the command palette", Command::Palette, ""),
                row("New chat", Command::NewChat, ""),
                row("Create a network", Command::NewNetwork, ""),
                row("Switch project", Command::SwitchProject, ""),
                row(
                    "Keyboard shortcuts",
                    Command::Shortcuts,
                    "Outside text fields",
                ),
            ],
        ),
        (
            "Go to",
            vec![
                row("Chats", Command::Go(Section::Chats), ""),
                row("Agents", Command::Go(Section::Agents), ""),
                row("Plans", Command::Go(Section::Plans), ""),
                row("Tools", Command::Go(Section::Tools), ""),
                row("Packs", Command::Go(Section::Packs), ""),
                row("Settings", Command::Settings, ""),
                row("Settings: Models", Command::SettingsTab(Tab::Models), ""),
                row("Settings: Secrets", Command::SettingsTab(Tab::Secrets), ""),
                row("Settings: Storage", Command::SettingsTab(Tab::Storage), ""),
            ],
        ),
        (
            "View",
            vec![
                row("Toggle sidebar", Command::Toggle(Pane::Left), ""),
                row("Toggle detail panel", Command::Toggle(Pane::Right), ""),
            ],
        ),
        (
            "Lists",
            vec![
                row("Next", Command::ListNext, ""),
                row("Previous", Command::ListPrevious, ""),
                row("Filter the list", Command::FocusFilter, ""),
            ],
        ),
        (
            "Selected agent, plan or tool",
            vec![
                row("Start a chat, run or try it", Command::Secondary, ""),
                row("Improve in a new chat", Command::Improve, ""),
                row("Copy name", Command::CopyName, ""),
                row("Delete", Command::Remove, "Asks to confirm"),
            ],
        ),
        (
            "Chat",
            vec![
                fixed("Send", SEND, ""),
                fixed("New line", NEW_LINE, ""),
                row("Stop the running turn", Command::Stop, ""),
                row("Improve this turn", Command::Improve, ""),
                row("Add image", Command::AddImage, ""),
                fixed("Pick a quick-start card", QUICK_START, "New chat screen"),
            ],
        ),
        (
            "Command palette",
            vec![
                fixed("Move", MOVE, ""),
                fixed("Run", RUN, ""),
                fixed(
                    "Second action",
                    SECOND,
                    "Start a chat with an agent, run a plan",
                ),
                fixed("Run a numbered row", QUICK_START, "Suggestions and pages"),
                fixed("Back out of a page", BACK, "With an empty search"),
                fixed("Close", CLOSE, ""),
            ],
        ),
    ]
}

fn alias(key: &str) -> &'static str {
    match key {
        "\u{2318}" => "cmd command",
        "\u{21e7}" => "shift",
        "\u{21b5}" => "enter return",
        "\u{232b}" => "backspace delete",
        "\u{2191}" => "up arrow",
        "\u{2193}" => "down arrow",
        "esc" => "escape",
        _ => "",
    }
}

fn symbol(word: &str) -> Option<&'static str> {
    match word {
        "cmd" | "command" => Some("\u{2318}"),
        "shift" => Some("\u{21e7}"),
        "enter" | "return" => Some("\u{21b5}"),
        "backspace" | "delete" => Some("\u{232b}"),
        "escape" => Some("esc"),
        "comma" => Some(","),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub section: usize,
    pub row: usize,
    pub by_keys: bool,
}

pub fn search(query: &str, sections: &[(&'static str, Vec<Shortcut>)]) -> Vec<Found> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let typed: String = words
        .iter()
        .map(|word| symbol(word).unwrap_or(word))
        .collect::<Vec<_>>()
        .concat();
    let text = words.iter().all(|word| word.chars().count() > 1);
    sections
        .iter()
        .enumerate()
        .flat_map(|(section, (title, rows))| {
            let words = &words;
            let typed = &typed;
            rows.iter().enumerate().filter_map(move |(row, shortcut)| {
                if words.is_empty() {
                    return Some(Found {
                        section,
                        row,
                        by_keys: false,
                    });
                }
                let by_keys = shortcut.hints.iter().any(|hint| {
                    let keys = hint.keys.concat().to_lowercase();
                    keys == *typed
                        || (typed.chars().count() > 1 && keys.starts_with(typed.as_str()))
                });
                let hay = std::iter::once(shortcut.label.to_string())
                    .chain([title.to_string(), shortcut.note.to_string()])
                    .chain(shortcut.hints.iter().flat_map(|hint| {
                        hint.keys.iter().map(|key| format!("{} {key}", alias(key)))
                    }))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                let by_text = text && words.iter().all(|word| hay.contains(word));
                (by_keys || by_text).then_some(Found {
                    section,
                    row,
                    by_keys,
                })
            })
        })
        .collect()
}

fn marked(text: &str, words: &[String]) -> AnyView {
    let lower = text.to_lowercase();
    let Some((at, len)) = words
        .iter()
        .filter(|word| word.chars().count() > 1)
        .find_map(|word| lower.find(word.as_str()).map(|at| (at, word.len())))
    else {
        return text.to_string().into_any();
    };
    if !text.is_char_boundary(at) || !text.is_char_boundary(at + len) {
        return text.to_string().into_any();
    }
    view! {
        {text[..at].to_string()}
        <mark>{text[at..at + len].to_string()}</mark>
        {text[at + len..].to_string()}
    }
    .into_any()
}

#[component]
pub fn ShortcutsSheet(open: RwSignal<bool>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let all = StoredValue::new(sections());
    let total =
        all.with_value(|sections| sections.iter().map(|(_, rows)| rows.len()).sum::<usize>());
    Effect::new(move |_| {
        if open.get() {
            query.set(String::new());
            request_animation_frame(move || {
                if let Some(input) = input_ref.get_untracked() {
                    let _ = input.focus();
                }
            });
        }
    });
    let found = Memo::new(move |_| all.with_value(|sections| search(&query.get(), sections)));
    let count = move || {
        let shown = found.with(Vec::len);
        if query.with(|q| q.trim().is_empty()) {
            total.to_string()
        } else {
            format!("{shown} of {total}")
        }
    };
    let body = move || {
        let found = found.get();
        let words: Vec<String> = query
            .get()
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if found.is_empty() {
            return view! {
                <p class="shortcuts-empty">
                    {format!("No shortcut matches \u{201c}{}\u{201d}. Try a name like \u{201c}stop\u{201d} or keys like \u{201c}cmd k\u{201d}.", query.get().trim())}
                </p>
            }
            .into_any();
        }
        let mut groups: Vec<(usize, Vec<Found>)> = Vec::new();
        for hit in found {
            match groups.last_mut() {
                Some((section, hits)) if *section == hit.section => hits.push(hit),
                _ => groups.push((hit.section, vec![hit])),
            }
        }
        all.with_value(|sections| {
            groups
                .into_iter()
                .map(|(section, hits)| {
                    let (title, rows) = &sections[section];
                    view! {
                        <div class="shortcuts-group">
                            <h3>{marked(title, &words)}</h3>
                            {hits
                                .into_iter()
                                .map(|hit| {
                                    let shortcut = &rows[hit.row];
                                    view! {
                                        <div class="shortcuts-row">
                                            <span class="shortcuts-label">
                                                {marked(shortcut.label, &words)}
                                                {(!shortcut.note.is_empty()).then(|| view! { <span class="shortcuts-note">{marked(shortcut.note, &words)}</span> })}
                                            </span>
                                            <span class="shortcuts-keys" class:hit=hit.by_keys><Keys hints=shortcut.hints /></span>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                })
                .collect_view()
                .into_any()
        })
    };
    view! {
        <Show when=move || open.get()>
            <div class="palette-scrim" on:click=move |_| open.set(false)></div>
            <div class="shortcuts" role="dialog" aria-label="Keyboard shortcuts">
                <div class="shortcuts-head">
                    <h2>"Keyboard shortcuts"</h2>
                    <button type="button" class="shortcuts-close" aria-label="Close" on:click=move |_| open.set(false)><kbd>"esc"</kbd></button>
                </div>
                <label class="shortcuts-search">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"></circle><path d="M20 20l-4-4"></path></svg>
                    <input
                        node_ref=input_ref
                        type="text"
                        placeholder="Search shortcuts"
                        aria-label="Search shortcuts"
                        prop:value=move || query.get()
                        on:input=move |event| query.set(event_target_value(&event))
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if event.key() != "Escape" {
                                return;
                            }
                            event.stop_propagation();
                            if query.with_untracked(|q| q.is_empty()) {
                                open.set(false);
                            } else {
                                query.set(String::new());
                            }
                        }
                    />
                    <span class="shortcuts-count">{count}</span>
                </label>
                <div class="shortcuts-body">{body}</div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(query: &str) -> Vec<&'static str> {
        let all = sections();
        search(query, &all)
            .into_iter()
            .map(|found| all[found.section].1[found.row].label)
            .collect()
    }

    #[test]
    fn an_empty_search_lists_every_shortcut() {
        let all = sections();
        let total: usize = all.iter().map(|(_, rows)| rows.len()).sum();
        assert_eq!(search("  ", &all).len(), total);
    }

    #[test]
    fn words_match_names_sections_and_notes() {
        assert_eq!(labels("delete"), vec!["Delete", "Back out of a page"]);
        assert!(labels("settings").contains(&"Settings: Secrets"));
        assert_eq!(labels("quick-start"), vec!["Pick a quick-start card"]);
    }

    #[test]
    fn keys_match_whether_typed_as_words_or_symbols() {
        assert_eq!(
            labels("cmd e"),
            vec!["Improve in a new chat", "Improve this turn"]
        );
        assert_eq!(labels("\u{2318}k"), vec!["Open the command palette"]);
        assert_eq!(labels("gsp"), vec!["Settings: Models"]);
    }

    #[test]
    fn single_letters_alone_only_match_keys() {
        assert!(labels("g").is_empty());
        assert_eq!(labels("/"), vec!["Filter the list"]);
    }
}
