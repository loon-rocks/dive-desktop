use super::Kind;
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct Opener(pub Callback<(Kind, String)>);

pub fn target(kind: Kind, name: &str) -> Option<(Kind, String)> {
    let name = name.trim();
    if name.is_empty() || name.contains('*') {
        return None;
    }
    if let Some(plan) = name.strip_prefix("plan__") {
        return Some((Kind::Plan, plan.to_string()));
    }
    if let Some(agent) = name.strip_prefix("agent__") {
        return Some((Kind::Agent, agent.to_string()));
    }
    Some((kind, name.to_string()))
}

pub fn opener() -> Option<Opener> {
    use_context::<Opener>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_point_at_the_item_their_name_names() {
        assert_eq!(
            target(Kind::Agent, "triage"),
            Some((Kind::Agent, "triage".into()))
        );
        assert_eq!(
            target(Kind::Tool, "plan__release"),
            Some((Kind::Plan, "release".into()))
        );
        assert_eq!(
            target(Kind::Tool, "agent__reviewer"),
            Some((Kind::Agent, "reviewer".into()))
        );
        assert_eq!(
            target(Kind::Tool, "github__tool__git_log"),
            Some((Kind::Tool, "github__tool__git_log".into()))
        );
    }

    #[test]
    fn wildcards_and_blanks_point_nowhere() {
        assert_eq!(target(Kind::Tool, "*"), None);
        assert_eq!(target(Kind::Tool, "linear__*"), None);
        assert_eq!(target(Kind::Agent, " "), None);
    }
}
