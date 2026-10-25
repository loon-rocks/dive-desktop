use loon_dive_ipc::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Left,
    Right,
}

pub fn toggle(settings: &Settings, pane: Pane) -> Settings {
    let mut next = settings.clone();
    match pane {
        Pane::Left => next.left_pane = !next.left_pane,
        Pane::Right => next.right_pane = !next.right_pane,
    }
    next
}

pub const RIGHT_MIN: u32 = 280;
pub const RIGHT_MAX: u32 = 640;
pub const MAIN_MIN: f64 = 480.0;

pub fn right_width(window: f64, left: f64, pointer: f64) -> u32 {
    let room = (window - left - MAIN_MIN).max(RIGHT_MIN as f64);
    (window - pointer)
        .min(room)
        .clamp(RIGHT_MIN as f64, RIGHT_MAX as f64)
        .round() as u32
}

pub type Detail = (crate::section::Section, Option<String>);

pub fn reveals(before: Option<&Detail>, now: &Detail, from_nothing: bool) -> bool {
    let Some((section, key)) = before else {
        return false;
    };
    *section == now.0 && now.1.is_some() && *key != now.1 && (key.is_some() || from_nothing)
}

pub fn shortcut(meta: bool, alt: bool, shift: bool, ctrl: bool, code: &str) -> Option<Pane> {
    if !meta || alt || shift || ctrl {
        return None;
    }
    match code {
        "BracketLeft" => Some(Pane::Left),
        "BracketRight" => Some(Pane::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_brackets_toggle_the_left_and_right_panes() {
        assert_eq!(
            shortcut(true, false, false, false, "BracketLeft"),
            Some(Pane::Left)
        );
        assert_eq!(
            shortcut(true, false, false, false, "BracketRight"),
            Some(Pane::Right)
        );
        assert_eq!(shortcut(false, false, false, false, "BracketLeft"), None);
        assert_eq!(shortcut(true, true, false, false, "BracketLeft"), None);
        assert_eq!(shortcut(true, false, false, false, "KeyB"), None);
    }

    #[test]
    fn a_new_selection_in_the_same_section_reveals_the_detail_pane() {
        use crate::section::Section;
        let step = |key: Option<&str>| (Section::Plans, key.map(str::to_string));
        assert!(reveals(Some(&step(Some("E1"))), &step(Some("E2")), false));
        assert!(reveals(Some(&step(None)), &step(Some("E2")), true));
        assert!(!reveals(Some(&step(None)), &step(Some("E2")), false));
        assert!(!reveals(Some(&step(Some("E2"))), &step(Some("E2")), true));
        assert!(!reveals(Some(&step(Some("E2"))), &step(None), true));
        assert!(!reveals(None, &step(Some("E2")), true));
        assert!(!reveals(
            Some(&(Section::Agents, Some("chat".into()))),
            &step(Some("E2")),
            true
        ));
    }

    #[test]
    fn the_right_pane_stays_between_its_limits_and_leaves_the_main_column_room() {
        assert_eq!(right_width(1280.0, 232.0, 880.0), 400);
        assert_eq!(right_width(1280.0, 232.0, 1200.0), RIGHT_MIN);
        assert_eq!(right_width(1280.0, 232.0, 100.0), 568);
        assert_eq!(right_width(1800.0, 0.0, 100.0), RIGHT_MAX);
        assert_eq!(right_width(900.0, 232.0, 100.0), RIGHT_MIN);
    }

    #[test]
    fn toggling_flips_only_the_named_pane() {
        let settings = Settings::default();
        let left = toggle(&settings, Pane::Left);
        assert!(!left.left_pane && left.right_pane);
        let both = toggle(&left, Pane::Right);
        assert!(!both.left_pane && !both.right_pane);
        assert!(toggle(&both, Pane::Left).left_pane);
    }
}
