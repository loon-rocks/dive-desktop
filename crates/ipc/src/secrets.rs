use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SecretState {
    Env,
    Store,
    EnvShadowsStore,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretItem {
    pub name: String,
    pub state: SecretState,
    pub used_by: Vec<String>,
    pub env_value: Option<String>,
    pub store_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SecretsView {
    pub secrets: Vec<SecretItem>,
    pub store_available: bool,
    pub store_reason: Option<String>,
    pub problems: Vec<String>,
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
                used_by: vec!["mcp.linear headers.Authorization".to_string()],
                env_value: Some("••••3f9a".to_string()),
                store_value: Some("••••Q2wA".to_string()),
            }],
            store_available: true,
            store_reason: None,
            problems: Vec::new(),
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""state":"envShadowsStore""#), "{text}");
        assert_eq!(serde_json::from_str::<SecretsView>(&text).unwrap(), view);
    }
}
