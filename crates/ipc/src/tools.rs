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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpConnection {
    pub server: String,
    pub error: Option<String>,
    pub tools: Vec<ToolInfo>,
    #[serde(default)]
    pub millis: u64,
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
                saved_in: Some("./.graph/config.toml".to_string()),
                everywhere: false,
            }],
            config_path: "~/.config/graph/config.toml".to_string(),
            project_config: "./.graph/config.toml".to_string(),
            global_config: "~/.config/graph/config.toml".to_string(),
        };
        let text = serde_json::to_string(&catalog).unwrap();
        assert_eq!(serde_json::from_str::<ToolCatalog>(&text).unwrap(), catalog);
    }
}
