use crate::section::Section;
use crate::settings::Tab;
use crate::shell::panes::Pane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Palette,
    NewChat,
    NewNetwork,
    Settings,
    SwitchProject,
    Shortcuts,
    Go(Section),
    SettingsTab(Tab),
    Toggle(Pane),
    Stop,
    AddImage,
    Improve,
    Remove,
    CopyName,
    Secondary,
    ListNext,
    ListPrevious,
    FocusFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press<'a> {
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub code: &'a str,
    pub key: &'a str,
    pub typing: bool,
}

pub fn chord(press: Press) -> Option<Command> {
    if press.alt || press.ctrl {
        return None;
    }
    if press.meta {
        return match (press.shift, press.code) {
            (false, "KeyK") => Some(Command::Palette),
            (false, "KeyN") => Some(Command::NewChat),
            (true, "KeyN") => Some(Command::NewNetwork),
            (false, "Comma") => Some(Command::Settings),
            (false, "KeyP") => Some(Command::SwitchProject),
            (false, "BracketLeft") => Some(Command::Toggle(Pane::Left)),
            (false, "BracketRight") => Some(Command::Toggle(Pane::Right)),
            (false, "Period") => Some(Command::Stop),
            (false, "KeyU") => Some(Command::AddImage),
            (false, "KeyE") => Some(Command::Improve),
            (true, "KeyC") => Some(Command::CopyName),
            (false, "Backspace") if !press.typing => Some(Command::Remove),
            (false, "Enter") if !press.typing => Some(Command::Secondary),
            _ => None,
        };
    }
    if press.typing {
        return None;
    }
    match (press.key, press.code) {
        ("?", _) => Some(Command::Shortcuts),
        ("/", _) => Some(Command::FocusFilter),
        (_, "ArrowDown" | "KeyJ") if !press.shift => Some(Command::ListNext),
        (_, "ArrowUp" | "KeyK") if !press.shift => Some(Command::ListPrevious),
        _ => None,
    }
}

pub const SEQUENCE_MS: f64 = 1200.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sequence {
    keys: Vec<char>,
    at: f64,
}

impl Sequence {
    pub fn press(&mut self, letter: char, now: f64) -> Option<Command> {
        if now - self.at > SEQUENCE_MS {
            self.keys.clear();
        }
        self.at = now;
        let held = std::mem::take(&mut self.keys);
        match (held.as_slice(), letter) {
            (['g'], 's') => {
                self.keys = vec!['g', 's'];
                Some(Command::Settings)
            }
            (['g'], letter) => go(letter),
            (['g', 's'], letter) if settings_tab(letter).is_some() => settings_tab(letter),
            (_, 'g') => {
                self.keys = vec!['g'];
                None
            }
            _ => None,
        }
    }

    pub fn pending(&self) -> bool {
        !self.keys.is_empty()
    }
}

fn go(letter: char) -> Option<Command> {
    match letter {
        'c' => Some(Command::Go(Section::Chats)),
        'a' => Some(Command::Go(Section::Agents)),
        'p' => Some(Command::Go(Section::Plans)),
        't' => Some(Command::Go(Section::Tools)),
        'k' => Some(Command::Go(Section::Packs)),
        'o' => Some(Command::SwitchProject),
        _ => None,
    }
}

fn settings_tab(letter: char) -> Option<Command> {
    match letter {
        'p' => Some(Command::SettingsTab(Tab::Models)),
        'e' => Some(Command::SettingsTab(Tab::Secrets)),
        'd' => Some(Command::SettingsTab(Tab::Storage)),
        _ => None,
    }
}

pub fn letter(code: &str) -> Option<char> {
    let rest = code.strip_prefix("Key")?;
    let mut chars = rest.chars();
    let letter = chars.next()?;
    chars.next().is_none().then(|| letter.to_ascii_lowercase())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub keys: &'static [&'static str],
    pub sequence: bool,
}

const fn keys(keys: &'static [&'static str]) -> Hint {
    Hint {
        keys,
        sequence: false,
    }
}

const fn then(keys: &'static [&'static str]) -> Hint {
    Hint {
        keys,
        sequence: true,
    }
}

pub fn hints(command: Command) -> &'static [Hint] {
    match command {
        Command::Palette => const { &[keys(&["\u{2318}", "K"])] },
        Command::NewChat => const { &[keys(&["\u{2318}", "N"])] },
        Command::NewNetwork => const { &[keys(&["\u{2318}", "\u{21e7}", "N"])] },
        Command::Settings => const { &[keys(&["\u{2318}", ","]), then(&["G", "S"])] },
        Command::SwitchProject => const { &[keys(&["\u{2318}", "P"]), then(&["G", "O"])] },
        Command::Shortcuts => const { &[keys(&["?"])] },
        Command::Go(Section::Chats) => const { &[then(&["G", "C"])] },
        Command::Go(Section::Agents) => const { &[then(&["G", "A"])] },
        Command::Go(Section::Plans) => const { &[then(&["G", "P"])] },
        Command::Go(Section::Tools) => const { &[then(&["G", "T"])] },
        Command::Go(Section::Packs) => const { &[then(&["G", "K"])] },
        Command::Go(Section::Settings) => const { &[keys(&["\u{2318}", ","]), then(&["G", "S"])] },
        Command::Go(Section::DesignSystem) => &[],
        Command::SettingsTab(Tab::Models) => const { &[then(&["G", "S", "P"])] },
        Command::SettingsTab(Tab::Secrets) => const { &[then(&["G", "S", "E"])] },
        Command::SettingsTab(Tab::Storage) => const { &[then(&["G", "S", "D"])] },
        Command::SettingsTab(_) => &[],
        Command::Toggle(Pane::Left) => const { &[keys(&["\u{2318}", "["])] },
        Command::Toggle(Pane::Right) => const { &[keys(&["\u{2318}", "]"])] },
        Command::Stop => const { &[keys(&["\u{2318}", "."])] },
        Command::AddImage => const { &[keys(&["\u{2318}", "U"])] },
        Command::Improve => const { &[keys(&["\u{2318}", "E"])] },
        Command::Remove => const { &[keys(&["\u{2318}", "\u{232b}"])] },
        Command::CopyName => const { &[keys(&["\u{2318}", "\u{21e7}", "C"])] },
        Command::Secondary => const { &[keys(&["\u{2318}", "\u{21b5}"])] },
        Command::ListNext => const { &[keys(&["\u{2193}"]), keys(&["J"])] },
        Command::ListPrevious => const { &[keys(&["\u{2191}"]), keys(&["K"])] },
        Command::FocusFilter => const { &[keys(&["/"])] },
    }
}

pub fn title(label: &str, command: Command) -> String {
    match hints(command).first() {
        Some(hint) if !hint.sequence => format!("{label} ({})", hint.keys.concat()),
        _ => label.to_string(),
    }
}

pub fn typing(target: Option<web_sys::EventTarget>) -> bool {
    use wasm_bindgen::JsCast;
    let Some(element) = target.and_then(|target| target.dyn_into::<web_sys::Element>().ok()) else {
        return false;
    };
    matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
        || element
            .closest("[contenteditable='true']")
            .ok()
            .flatten()
            .is_some()
}

pub fn unfocus() {
    use wasm_bindgen::JsCast;
    if let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element())
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = element.blur();
    }
}

const LIST_ROWS: &str = ".pane-slot.left:not(.collapsed) :is(.side-row, .session-row)";

pub fn step_list(down: bool) -> bool {
    use wasm_bindgen::JsCast;
    let Ok(rows) = document().query_selector_all(LIST_ROWS) else {
        return false;
    };
    let rows: Vec<web_sys::HtmlElement> = (0..rows.length())
        .filter_map(|index| rows.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        .collect();
    if rows.is_empty() {
        return false;
    }
    let at = rows
        .iter()
        .position(|row| row.class_list().contains("selected"));
    let next = match (at, down) {
        (None, true) => 0,
        (None, false) => rows.len() - 1,
        (Some(at), true) => (at + 1).min(rows.len() - 1),
        (Some(at), false) => at.saturating_sub(1),
    };
    if Some(next) == at {
        return true;
    }
    rows[next].click();
    rows[next].scroll_into_view_with_bool(false);
    true
}

pub fn focus(selector: &str) -> bool {
    use wasm_bindgen::JsCast;
    document()
        .query_selector(selector)
        .ok()
        .flatten()
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .is_some_and(|element| element.focus().is_ok())
}

pub fn click_last(selector: &str) -> bool {
    use wasm_bindgen::JsCast;
    let Ok(found) = document().query_selector_all(selector) else {
        return false;
    };
    let Some(last) = found
        .length()
        .checked_sub(1)
        .and_then(|index| found.item(index))
    else {
        return false;
    };
    match last.dyn_into::<web_sys::HtmlElement>() {
        Ok(element) => {
            element.click();
            true
        }
        Err(_) => false,
    }
}

pub fn exists(selector: &str) -> bool {
    document().query_selector(selector).ok().flatten().is_some()
}

fn document() -> web_sys::Document {
    leptos::prelude::document()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(meta: bool, shift: bool, code: &'static str, key: &'static str) -> Press<'static> {
        Press {
            meta,
            alt: false,
            shift,
            ctrl: false,
            code,
            key,
            typing: false,
        }
    }

    #[test]
    fn command_chords_map_to_their_commands() {
        assert_eq!(
            chord(press(true, false, "KeyK", "k")),
            Some(Command::Palette)
        );
        assert_eq!(
            chord(press(true, true, "KeyN", "N")),
            Some(Command::NewNetwork)
        );
        assert_eq!(
            chord(press(true, false, "KeyN", "n")),
            Some(Command::NewChat)
        );
        assert_eq!(
            chord(press(true, false, "Comma", ",")),
            Some(Command::Settings)
        );
        assert_eq!(
            chord(press(true, false, "Period", ".")),
            Some(Command::Stop)
        );
        assert_eq!(
            chord(press(true, true, "KeyC", "C")),
            Some(Command::CopyName)
        );
        assert_eq!(chord(press(true, false, "KeyB", "b")), None);
    }

    #[test]
    fn option_or_control_cancels_a_chord() {
        let mut held = press(true, false, "KeyK", "k");
        held.alt = true;
        assert_eq!(chord(held), None);
        held.alt = false;
        held.ctrl = true;
        assert_eq!(chord(held), None);
    }

    #[test]
    fn text_fields_keep_their_own_keys() {
        let mut held = press(true, false, "Backspace", "Backspace");
        assert_eq!(chord(held), Some(Command::Remove));
        held.typing = true;
        assert_eq!(chord(held), None);
        let mut slash = press(false, false, "Slash", "/");
        assert_eq!(chord(slash), Some(Command::FocusFilter));
        slash.typing = true;
        assert_eq!(chord(slash), None);
        let mut palette = press(true, false, "KeyK", "k");
        palette.typing = true;
        assert_eq!(chord(palette), Some(Command::Palette));
    }

    #[test]
    fn question_mark_opens_the_shortcuts_and_j_k_move_the_list() {
        assert_eq!(
            chord(press(false, true, "Slash", "?")),
            Some(Command::Shortcuts)
        );
        assert_eq!(
            chord(press(false, false, "KeyJ", "j")),
            Some(Command::ListNext)
        );
        assert_eq!(
            chord(press(false, false, "ArrowUp", "ArrowUp")),
            Some(Command::ListPrevious)
        );
    }

    #[test]
    fn g_then_a_letter_goes_to_a_section() {
        let mut sequence = Sequence::default();
        assert_eq!(sequence.press('g', 0.0), None);
        assert!(sequence.pending());
        assert_eq!(
            sequence.press('p', 100.0),
            Some(Command::Go(Section::Plans))
        );
        assert!(!sequence.pending());
        assert_eq!(sequence.press('g', 200.0), None);
        assert_eq!(sequence.press('o', 300.0), Some(Command::SwitchProject));
    }

    #[test]
    fn g_s_opens_settings_and_a_third_key_picks_the_tab() {
        let mut sequence = Sequence::default();
        sequence.press('g', 0.0);
        assert_eq!(sequence.press('s', 100.0), Some(Command::Settings));
        assert_eq!(
            sequence.press('e', 200.0),
            Some(Command::SettingsTab(Tab::Secrets))
        );
        sequence.press('g', 300.0);
        sequence.press('s', 400.0);
        assert_eq!(
            sequence.press('p', 500.0),
            Some(Command::SettingsTab(Tab::Models))
        );
        sequence.press('g', 600.0);
        sequence.press('s', 700.0);
        assert_eq!(
            sequence.press('d', 800.0),
            Some(Command::SettingsTab(Tab::Storage))
        );
    }

    #[test]
    fn a_slow_second_key_starts_over() {
        let mut sequence = Sequence::default();
        sequence.press('g', 0.0);
        assert_eq!(sequence.press('c', SEQUENCE_MS + 1.0), None);
        sequence.press('g', 5000.0);
        sequence.press('s', 5100.0);
        assert_eq!(sequence.press('p', 5100.0 + SEQUENCE_MS + 1.0), None);
    }

    #[test]
    fn g_s_then_g_starts_a_new_sequence() {
        let mut sequence = Sequence::default();
        sequence.press('g', 0.0);
        sequence.press('s', 100.0);
        assert_eq!(sequence.press('g', 200.0), None);
        assert_eq!(
            sequence.press('a', 300.0),
            Some(Command::Go(Section::Agents))
        );
    }

    #[test]
    fn only_single_letter_key_codes_count_as_letters() {
        assert_eq!(letter("KeyG"), Some('g'));
        assert_eq!(letter("Digit1"), None);
        assert_eq!(letter("Keyboard"), None);
    }

    #[test]
    fn titles_carry_the_first_chord() {
        assert_eq!(title("New chat", Command::NewChat), "New chat (\u{2318}N)");
        assert_eq!(
            title("Go to Plans", Command::Go(Section::Plans)),
            "Go to Plans"
        );
    }
}
