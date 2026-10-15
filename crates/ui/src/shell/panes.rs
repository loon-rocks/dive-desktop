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

pub fn shortcut(meta: bool, alt: bool, shift: bool, ctrl: bool, code: &str) -> Option<Pane> {
    if !meta || shift || ctrl || code != "KeyB" {
        return None;
    }
    Some(if alt { Pane::Right } else { Pane::Left })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_b_toggles_the_left_pane_and_option_command_b_the_right() {
        assert_eq!(
            shortcut(true, false, false, false, "KeyB"),
            Some(Pane::Left)
        );
        assert_eq!(
            shortcut(true, true, false, false, "KeyB"),
            Some(Pane::Right)
        );
        assert_eq!(shortcut(false, false, false, false, "KeyB"), None);
        assert_eq!(shortcut(true, false, true, false, "KeyB"), None);
        assert_eq!(shortcut(true, false, false, false, "KeyN"), None);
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
