use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretState {
    Env,
    Store,
    EnvShadowsStore,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretLayer {
    Env,
    Project,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretScope {
    Project,
    #[default]
    Shared,
}

impl SecretScope {
    pub fn layer(self) -> SecretLayer {
        match self {
            SecretScope::Project => SecretLayer::Project,
            SecretScope::Shared => SecretLayer::Shared,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SecretUse {
    pub owner: String,
    pub pack: bool,
    pub field: String,
    pub scope: String,
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretItem {
    pub name: String,
    pub state: SecretState,
    pub used_by: Vec<SecretUse>,
    pub in_use: Option<SecretLayer>,
    #[serde(default)]
    pub read_error: Option<String>,
    pub env_value: Option<String>,
    pub project_value: Option<String>,
    pub shared_value: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

impl SecretItem {
    pub fn value(&self, layer: SecretLayer) -> Option<&String> {
        match layer {
            SecretLayer::Env => self.env_value.as_ref(),
            SecretLayer::Project => self.project_value.as_ref(),
            SecretLayer::Shared => self.shared_value.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SecretsView {
    pub secrets: Vec<SecretItem>,
    pub store_available: bool,
    pub store_reason: Option<String>,
    pub problems: Vec<String>,
    pub project: Option<String>,
    pub root: String,
    #[serde(default)]
    pub global: bool,
    #[serde(default)]
    pub isolated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_view_round_trips_without_values_in_the_clear() {
        let view = SecretsView {
            secrets: vec![SecretItem {
                name: "LINEAR_API_KEY".to_string(),
                state: SecretState::EnvShadowsStore,
                used_by: vec![SecretUse {
                    owner: "mcp.linear".to_string(),
                    field: "headers.Authorization".to_string(),
                    scope: "project".to_string(),
                    ..Default::default()
                }],
                in_use: Some(SecretLayer::Env),
                read_error: None,
                env_value: Some("••••3f9a".to_string()),
                project_value: None,
                shared_value: Some("••••Q2wA".to_string()),
                description: Some(
                    "A Linear API key from [Settings › API](https://linear.app/settings/api)."
                        .to_string(),
                ),
            }],
            store_available: true,
            store_reason: None,
            problems: Vec::new(),
            project: Some("p1".to_string()),
            root: "~/work".to_string(),
            global: false,
            isolated: false,
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""state":"envShadowsStore""#), "{text}");
        assert_eq!(serde_json::from_str::<SecretsView>(&text).unwrap(), view);
    }
}
