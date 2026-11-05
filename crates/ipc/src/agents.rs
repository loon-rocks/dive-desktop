use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    User,
    Pack,
    Builtin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentInfo {
    pub name: String,
    pub description: String,
    pub model: String,
    pub tools: Vec<String>,
    pub subagents: Vec<String>,
    pub handoffs: Vec<String>,
    pub origin: Origin,
    pub source: String,
    pub official: bool,
    #[serde(default)]
    pub overrides: bool,
    pub path: Option<String>,
    pub yaml: String,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub scope: crate::Scope,
    #[serde(default)]
    pub missing: Vec<crate::MissingItem>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_info_round_trips() {
        let info = AgentInfo {
            scope: Default::default(),
            missing: Vec::new(),
            name: "triage".to_string(),
            description: "Routes questions.".to_string(),
            model: "chat".to_string(),
            tools: vec!["plan__unreleased_changes".to_string()],
            subagents: Vec::new(),
            handoffs: vec!["release_notes".to_string()],
            origin: Origin::User,
            source: "~/.config/dive/agents/triage.yaml".to_string(),
            official: false,
            overrides: false,
            path: Some("/Users/me/.config/dive/agents/triage.yaml".to_string()),
            yaml: "name: triage\n".to_string(),
            system_prompt: "You route questions.".to_string(),
        };
        let text = serde_json::to_string(&info).unwrap();
        assert!(text.contains(r#""origin":"user""#), "{text}");
        assert_eq!(serde_json::from_str::<AgentInfo>(&text).unwrap(), info);
    }
}
