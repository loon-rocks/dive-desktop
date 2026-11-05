use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Project,
    #[default]
    Global,
    Pack,
    Builtin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogRef {
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingReason {
    NotInCatalog,
    ServerNotConfigured,
    PatternMatchesNothing,
}

impl MissingReason {
    pub fn short(self) -> &'static str {
        match self {
            MissingReason::NotInCatalog => "not found",
            MissingReason::ServerNotConfigured => "not configured",
            MissingReason::PatternMatchesNothing => "matches nothing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hop {
    pub item: CatalogRef,
    pub via: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
}

impl Hop {
    pub fn via_label(&self) -> String {
        match (self.via.as_str(), &self.step) {
            ("step", Some(step)) => format!("step {}", step.replace('/', " › ")),
            ("requires_servers", _) => "requires server".to_string(),
            (via, _) => via.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingItem {
    pub item: CatalogRef,
    pub reason: MissingReason,
    pub path: Vec<Hop>,
}

impl MissingItem {
    pub fn next_hop(&self) -> &str {
        self.path
            .first()
            .map_or(self.item.name.as_str(), |hop| hop.item.name.as_str())
    }

    pub fn chain(&self) -> String {
        self.path
            .iter()
            .map(|hop| hop.item.name.as_str())
            .collect::<Vec<_>>()
            .join(" → ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MissingItem {
        serde_json::from_value(serde_json::json!({
            "item": {"kind": "tool", "name": "user__crawl4ai_markdown"},
            "reason": "not_in_catalog",
            "path": [
                {"item": {"kind": "agent", "name": "researcher"}, "via": "subagent"},
                {"item": {"kind": "plan", "name": "read_sources"}, "via": "tool"},
                {"item": {"kind": "tool", "name": "user__crawl4ai_markdown"}, "via": "step", "step": "sources/page"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn dives_missing_json_reads_into_the_ipc_type() {
        assert_eq!(sample().reason, MissingReason::NotInCatalog);
    }

    #[test]
    fn the_chain_joins_every_hop() {
        assert_eq!(
            sample().chain(),
            "researcher → read_sources → user__crawl4ai_markdown"
        );
    }

    #[test]
    fn the_next_hop_is_the_first_item_on_the_path() {
        assert_eq!(sample().next_hop(), "researcher");
    }

    #[test]
    fn a_step_hop_names_the_step_with_nested_bodies() {
        assert_eq!(sample().path[2].via_label(), "step sources › page");
    }

    #[test]
    fn scope_reads_dives_snake_case() {
        let scope: Scope = serde_json::from_value(serde_json::json!("builtin")).unwrap();
        assert_eq!(scope, Scope::Builtin);
    }
}
