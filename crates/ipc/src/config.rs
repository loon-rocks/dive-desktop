use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleInfo {
    pub role: String,
    pub provider: String,
    pub model: String,
    pub description: Option<String>,
    pub fallbacks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub name: String,
    pub kind: String,
    pub base_url: Option<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerInfo {
    pub path: String,
    pub exists: bool,
    pub version: Option<u32>,
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ConfigInfo {
    pub roles: Vec<RoleInfo>,
    pub providers: Vec<ProviderInfo>,
    pub layers: Vec<LayerInfo>,
    pub notices: Vec<String>,
    pub data_dir: String,
    #[serde(default)]
    pub isolated: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_info_round_trips() {
        let info = ConfigInfo {
            roles: vec![RoleInfo {
                role: "chat".to_string(),
                provider: "anthropic".to_string(),
                model: "claude".to_string(),
                description: None,
                fallbacks: vec!["openai/gpt".to_string()],
            }],
            providers: vec![ProviderInfo {
                name: "anthropic".to_string(),
                kind: "anthropic".to_string(),
                base_url: None,
                missing: vec!["ANTHROPIC_API_KEY".to_string()],
            }],
            layers: vec![LayerInfo {
                path: "~/.config/dive/config.toml".to_string(),
                exists: true,
                version: Some(4),
                ignored: true,
            }],
            notices: Vec::new(),
            data_dir: "~/.local/share/dive".to_string(),
            isolated: Some(true),
        };
        let text = serde_json::to_string(&info).unwrap();
        assert_eq!(serde_json::from_str::<ConfigInfo>(&text).unwrap(), info);
    }
}
