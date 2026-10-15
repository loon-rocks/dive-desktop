#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Section {
    #[default]
    Chats,
    Agents,
    Plans,
    Tools,
    Packs,
    Settings,
    DesignSystem,
}

impl Section {
    pub const PRIMARY: [Section; 5] = [
        Section::Chats,
        Section::Agents,
        Section::Plans,
        Section::Tools,
        Section::Packs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Chats => "Chats",
            Section::Agents => "Agents",
            Section::Plans => "Plans",
            Section::Tools => "Tools",
            Section::Packs => "Packs",
            Section::Settings => "Settings",
            Section::DesignSystem => "Design system",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chats_is_the_first_section_and_settings_sits_outside_the_primary_list() {
        assert_eq!(Section::default(), Section::Chats);
        assert_eq!(Section::PRIMARY[0], Section::Chats);
        assert!(!Section::PRIMARY.contains(&Section::Settings));
    }

    #[test]
    fn every_section_has_a_label() {
        for section in Section::PRIMARY.into_iter().chain([Section::Settings]) {
            assert!(!section.label().is_empty());
        }
    }
}
