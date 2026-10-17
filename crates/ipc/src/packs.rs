use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Requirements {
    pub graph: Option<String>,
    pub os: Vec<String>,
    pub binaries: Vec<String>,
    pub env: Vec<String>,
    pub mcp: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackInfo {
    pub name: String,
    pub description: String,
    pub layer: String,
    pub tag: Option<String>,
    pub git: String,
    pub official: bool,
    pub modified: bool,
    pub license: Option<String>,
    pub homepage: Option<String>,
    pub dir: String,
    pub requires: Requirements,
    pub unmet: Vec<String>,
    pub tools: Vec<String>,
    pub plans: Vec<String>,
    pub agents: Vec<String>,
    #[serde(default)]
    pub items: Vec<PackItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
pub enum PackFact {
    Text(String),
    Code(String),
    Tool(String),
    Agent(String),
    Step(String),
    Sep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackItem {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub facts: Vec<PackFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailablePack {
    pub name: String,
    pub newest: String,
    pub installed: bool,
    #[serde(default)]
    pub info: Option<PackInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Registry {
    pub packs: Vec<AvailablePack>,
    pub error: Option<String>,
    pub project_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackChange {
    pub name: String,
    pub summary: String,
    pub unmet: Vec<String>,
    pub warnings: Vec<String>,
    pub snippets: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_info_round_trips() {
        let info = PackInfo {
            name: "github".to_string(),
            description: "Pull requests, releases and history.".to_string(),
            layer: "global".to_string(),
            tag: Some("v1.0.0".to_string()),
            git: "github.com/tylerdavis/graph-packs".to_string(),
            official: true,
            modified: false,
            license: Some("MIT".to_string()),
            homepage: None,
            dir: "~/.config/graph/packs/github".to_string(),
            requires: Requirements {
                binaries: vec!["gh".to_string()],
                ..Default::default()
            },
            unmet: Vec::new(),
            tools: vec!["git_log".to_string()],
            plans: Vec::new(),
            agents: Vec::new(),
            items: vec![PackItem {
                kind: "tool".to_string(),
                name: "github__tool__git_log".to_string(),
                description: "Shows history.".to_string(),
                facts: vec![
                    PackFact::Text("runs".to_string()),
                    PackFact::Code("git".to_string()),
                    PackFact::Sep,
                ],
            }],
        };
        let text = serde_json::to_string(&info).unwrap();
        assert_eq!(serde_json::from_str::<PackInfo>(&text).unwrap(), info);
    }
}
