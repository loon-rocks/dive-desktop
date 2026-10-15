use crate::Origin;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanItem {
    pub identifier: String,
    pub name: String,
    pub description: String,
    pub steps: usize,
    pub origin: Origin,
    pub source: String,
    pub official: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokenPlan {
    pub label: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlanBrowse {
    pub plans: Vec<PlanItem>,
    pub broken: Vec<BrokenPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepItem {
    pub id: String,
    pub tool: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanView {
    pub item: PlanItem,
    pub path: Option<String>,
    pub yaml: String,
    pub steps: Vec<StepItem>,
    pub ok: bool,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_views_round_trip() {
        let view = PlanView {
            item: PlanItem {
                identifier: "unreleased_changes".to_string(),
                name: "Unreleased changes".to_string(),
                description: "Commits since the latest release.".to_string(),
                steps: 1,
                origin: Origin::Pack,
                source: "github pack".to_string(),
                official: true,
            },
            path: None,
            yaml: "identifier: unreleased_changes\n".to_string(),
            steps: vec![StepItem {
                id: "release".to_string(),
                tool: "github__tool__gh_release".to_string(),
            }],
            ok: false,
            problems: vec!["unknown tool".to_string()],
            notes: Vec::new(),
        };
        let text = serde_json::to_string(&view).unwrap();
        assert_eq!(serde_json::from_str::<PlanView>(&text).unwrap(), view);
    }
}
