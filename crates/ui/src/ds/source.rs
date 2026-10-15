#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    User { location: String },
    Pack { name: String, official: bool },
    NotSaved,
    Label { text: String },
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Source::User { location } => format!("User · {location}"),
            Source::Pack { name, .. } => format!("{name} pack"),
            Source::NotSaved => "Not saved".to_string(),
            Source::Label { text } => text.clone(),
        }
    }

    pub fn official(&self) -> bool {
        matches!(self, Source::Pack { official: true, .. })
    }

    pub fn read_only(&self) -> bool {
        matches!(self, Source::Pack { .. })
    }

    pub fn is_draft(&self) -> bool {
        matches!(self, Source::NotSaved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_are_read_only_and_only_registry_packs_are_official() {
        let official = Source::Pack {
            name: "github".to_string(),
            official: true,
        };
        let community = Source::Pack {
            name: "acme".to_string(),
            official: false,
        };
        let user = Source::User {
            location: "./.graph/tools/".to_string(),
        };
        assert!(official.official() && official.read_only());
        assert!(!community.official() && community.read_only());
        assert!(!user.official() && !user.read_only() && !user.is_draft());
        assert!(Source::NotSaved.is_draft() && !Source::NotSaved.read_only());
        assert_eq!(official.label(), "github pack");
        assert_eq!(user.label(), "User · ./.graph/tools/");
        let builtin = Source::Label {
            text: "Built-in".to_string(),
        };
        assert_eq!(builtin.label(), "Built-in");
        assert!(!builtin.read_only() && !builtin.official() && !builtin.is_draft());
    }
}
