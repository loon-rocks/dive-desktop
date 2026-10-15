use loon_dive_ipc::ThemeChoice;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    Light,
    Dark,
}

impl Resolved {
    pub fn attribute(self) -> &'static str {
        match self {
            Resolved::Light => "light",
            Resolved::Dark => "dark",
        }
    }
}

pub fn resolve(choice: ThemeChoice, os_prefers_dark: bool) -> Resolved {
    match choice {
        ThemeChoice::Light => Resolved::Light,
        ThemeChoice::Dark => Resolved::Dark,
        ThemeChoice::System if os_prefers_dark => Resolved::Dark,
        ThemeChoice::System => Resolved::Light,
    }
}

pub const CHOICES: [(ThemeChoice, &str); 3] = [
    (ThemeChoice::System, "System"),
    (ThemeChoice::Light, "Light"),
    (ThemeChoice::Dark, "Dark"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_the_os_and_explicit_choices_ignore_it() {
        assert_eq!(resolve(ThemeChoice::System, true), Resolved::Dark);
        assert_eq!(resolve(ThemeChoice::System, false), Resolved::Light);
        assert_eq!(resolve(ThemeChoice::Light, true), Resolved::Light);
        assert_eq!(resolve(ThemeChoice::Dark, false), Resolved::Dark);
    }
}
