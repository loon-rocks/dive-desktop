use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolGroup {
    User,
    Pack,
    Mcp,
    Builtin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolInfo {
    pub name: String,
    pub short: String,
    pub description: String,
    pub group: ToolGroup,
    pub owner: String,
    pub official: bool,
    pub read_only: Option<bool>,
    pub input_schema: Value,
    pub output_schema: Option<Value>,
    pub path: Option<String>,
    #[serde(default)]
    pub runs: Option<ToolRuns>,
    #[serde(default)]
    pub yaml: Option<String>,
    #[serde(default)]
    pub secrets: Vec<ToolSecret>,
    #[serde(default)]
    pub scope: crate::Scope,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolSecret {
    pub name: String,
    pub field: String,
    pub default: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ToolRuns {
    pub kind: String,
    pub command: Option<String>,
    pub output: Option<String>,
    pub model: Option<String>,
    pub timeout_secs: Option<u64>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInScope {
    Project,
    Global,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpSignIn {
    pub scope: SignInScope,
    pub signed_in_at: u64,
    pub access: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInStart {
    Opened { address: String },
    NeedsApp { callback: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeedsSignIn {
    First,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerInfo {
    pub name: String,
    pub transport: String,
    pub target: String,
    pub description: Option<String>,
    pub missing: Vec<String>,
    pub filtered: bool,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub saved_in: Option<String>,
    #[serde(default)]
    pub everywhere: bool,
    #[serde(default)]
    pub sign_in: Option<McpSignIn>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ToolCatalog {
    pub tools: Vec<ToolInfo>,
    pub servers: Vec<McpServerInfo>,
    pub config_path: String,
    #[serde(default)]
    pub project_config: String,
    #[serde(default)]
    pub global_config: String,
    #[serde(default)]
    pub in_project: bool,
    #[serde(default)]
    pub isolated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpConnection {
    pub server: String,
    pub error: Option<String>,
    pub tools: Vec<ToolInfo>,
    #[serde(default)]
    pub millis: u64,
    #[serde(default)]
    pub needs_sign_in: Option<NeedsSignIn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryResult {
    pub output: String,
    pub is_error: bool,
    pub millis: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NewMcpServer {
    pub name: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub everywhere: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_round_trip() {
        let catalog = ToolCatalog {
            tools: vec![ToolInfo {
                scope: Default::default(),
                name: "github__tool__git_log".to_string(),
                short: "git_log".to_string(),
                description: "Commits between two refs.".to_string(),
                group: ToolGroup::Pack,
                owner: "github".to_string(),
                official: true,
                read_only: Some(true),
                input_schema: serde_json::json!({"type": "object"}),
                output_schema: None,
                path: None,
                runs: Some(ToolRuns {
                    kind: "exec".to_string(),
                    command: Some("git log".to_string()),
                    output: Some("json".to_string()),
                    model: None,
                    timeout_secs: Some(10),
                    env: Vec::new(),
                }),
                yaml: Some("name: git_log\n".to_string()),
                secrets: Vec::new(),
            }],
            servers: vec![McpServerInfo {
                name: "linear".to_string(),
                transport: "http".to_string(),
                target: "https://mcp.linear.app/mcp".to_string(),
                description: None,
                missing: Vec::new(),
                filtered: false,
                headers: vec![(
                    "Authorization".to_string(),
                    "Bearer ${LINEAR_API_KEY}".to_string(),
                )],
                env: Vec::new(),
                saved_in: Some("./.dive/config.toml".to_string()),
                everywhere: false,
                sign_in: Some(McpSignIn {
                    scope: SignInScope::Project,
                    signed_in_at: 1_793_150_000,
                    access: vec!["read".to_string()],
                }),
            }],
            config_path: "~/.config/dive/config.toml".to_string(),
            project_config: "./.dive/config.toml".to_string(),
            global_config: "~/.config/dive/config.toml".to_string(),
            in_project: true,
            isolated: false,
        };
        let text = serde_json::to_string(&catalog).unwrap();
        assert_eq!(serde_json::from_str::<ToolCatalog>(&text).unwrap(), catalog);
        assert!(text.contains(r#""scope":"project""#));
    }
}
