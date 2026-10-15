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

    pub fn summary(self) -> &'static str {
        match self {
            Section::Chats => "Threads with your agents, and drafting new ones.",
            Section::Agents => "Your agents and the networks they form.",
            Section::Plans => "Plans from this project, your global config and packs.",
            Section::Tools => "User tools, pack tools, MCP servers and built-ins.",
            Section::Packs => "Installed packs and the graph-packs registry.",
            Section::Settings => "Models, providers, secrets and config layers.",
            Section::DesignSystem => "Every component in every state, light and Dimmed.",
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
    fn every_section_has_a_label_and_a_summary() {
        for section in Section::PRIMARY.into_iter().chain([Section::Settings]) {
            assert!(!section.label().is_empty());
            assert!(section.summary().ends_with('.'));
        }
    }
}
