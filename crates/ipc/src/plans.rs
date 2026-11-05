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
    #[serde(default)]
    pub overrides: bool,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub agent_steps: Vec<StepItem>,
    #[serde(default)]
    pub output_schema: Option<serde_json::Value>,
    #[serde(default)]
    pub step_items: Vec<StepItem>,
    #[serde(default)]
    pub output: serde_json::Value,
    #[serde(default)]
    pub calls: Vec<crate::PlanCall>,
    #[serde(default)]
    pub scope: crate::Scope,
    #[serde(default)]
    pub missing: Vec<crate::MissingItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRunResult {
    pub result: serde_json::Value,
    pub is_error: bool,
    pub aborted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedShape {
    pub tool: String,
    pub schema: serde_json::Value,
    pub example: serde_json::Value,
    pub seen_count: i64,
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
    #[serde(default)]
    pub reasoning: String,
    #[serde(default)]
    pub input: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanView {
    pub item: PlanItem,
    pub path: Option<String>,
    pub yaml: String,
    pub steps: Vec<StepItem>,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default)]
    pub input_schema: Option<serde_json::Value>,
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
                scope: Default::default(),
                missing: Vec::new(),
                identifier: "unreleased_changes".to_string(),
                name: "Unreleased changes".to_string(),
                description: "Commits since the latest release.".to_string(),
                steps: 1,
                origin: Origin::Pack,
                source: "github pack".to_string(),
                official: true,
                overrides: false,
                mode: String::new(),
                agent_steps: Vec::new(),
                output_schema: None,
                step_items: Vec::new(),
                output: serde_json::Value::Null,
                calls: Vec::new(),
            },
            path: None,
            yaml: "identifier: unreleased_changes\n".to_string(),
            steps: vec![StepItem {
                id: "release".to_string(),
                tool: "github__tool__gh_release".to_string(),
                reasoning: "Find the latest release.".to_string(),
                input: serde_json::json!({ "repo": "{{input.repo}}" }),
            }],
            inputs: vec!["repo".to_string()],
            outputs: Vec::new(),
            input_schema: None,
            ok: false,
            problems: vec!["unknown tool".to_string()],
            notes: Vec::new(),
        };
        let text = serde_json::to_string(&view).unwrap();
        assert_eq!(serde_json::from_str::<PlanView>(&text).unwrap(), view);
    }
}
