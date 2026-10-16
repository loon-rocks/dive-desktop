use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftKind {
    Agent,
    Plan,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftStart {
    pub kind: Option<DraftKind>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftItem {
    pub kind: DraftKind,
    pub yaml: String,
    pub problems: Vec<String>,
    pub tested: bool,
    pub last_run: Option<Value>,
    pub dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeStatus {
    Sketched,
    Drafted,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DraftRestate {
    pub outcome: String,
    pub success: String,
    pub constraint: String,
    pub out_of_scope: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftNode {
    pub name: String,
    pub kind: DraftKind,
    pub job: String,
    pub model: Option<String>,
    pub principles: Vec<String>,
    pub sketched: bool,
    pub status: NodeStatus,
    pub yaml: Option<String>,
    pub problems: Vec<String>,
    pub last_run: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTest {
    pub entry: String,
    pub message: String,
    pub passed: bool,
    pub ran: Vec<String>,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DraftNetwork {
    pub restate: Option<DraftRestate>,
    pub nodes: Vec<DraftNode>,
    pub edges: Vec<DraftEdge>,
    pub tests: Vec<DraftTest>,
    pub tested: bool,
}

impl DraftNetwork {
    pub fn is_empty(&self) -> bool {
        self.restate.is_none() && self.nodes.is_empty()
    }

    pub fn drafted(&self) -> usize {
        self.nodes.iter().filter(|node| node.yaml.is_some()).count()
    }

    pub fn missing(&self) -> usize {
        self.nodes
            .iter()
            .filter(|node| node.sketched && node.yaml.is_none())
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DraftEvent {
    Delta {
        text: String,
    },
    ToolStarted {
        name: String,
    },
    ToolFinished {
        name: String,
        is_error: bool,
    },
    TurnFinished {
        error: Option<String>,
    },
    ActiveAgent {
        name: String,
        note: Option<String>,
    },
    Notice {
        text: String,
    },
    Item {
        item: Option<DraftItem>,
    },
    Network {
        network: DraftNetwork,
    },
    Saved {
        ok: bool,
        message: String,
    },
    Ask {
        id: u64,
        tool: String,
        #[serde(default)]
        prompt: Option<String>,
        schema: Value,
        default: Option<Value>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftOpened {
    pub active: String,
    pub item: Option<DraftItem>,
    pub network: DraftNetwork,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_events_round_trip() {
        let event = DraftEvent::Item {
            item: Some(DraftItem {
                kind: DraftKind::Tool,
                yaml: "name: greet\n".to_string(),
                problems: Vec::new(),
                tested: true,
                last_run: Some(serde_json::json!({"said": "hello"})),
                dirty: true,
            }),
        };
        let text = serde_json::to_string(&event).unwrap();
        assert!(text.starts_with(r#"{"kind":"item""#), "{text}");
        assert_eq!(serde_json::from_str::<DraftEvent>(&text).unwrap(), event);
    }

    #[test]
    fn a_network_counts_its_drafts_and_the_nodes_still_missing() {
        let node = |name: &str, yaml: Option<&str>| DraftNode {
            name: name.into(),
            kind: DraftKind::Tool,
            job: String::new(),
            model: None,
            principles: Vec::new(),
            sketched: true,
            status: NodeStatus::Sketched,
            yaml: yaml.map(str::to_string),
            problems: Vec::new(),
            last_run: None,
        };
        let network = DraftNetwork {
            restate: Some(DraftRestate::default()),
            nodes: vec![node("a", Some("name: a")), node("b", None)],
            ..DraftNetwork::default()
        };
        assert!(!network.is_empty());
        assert_eq!((network.drafted(), network.missing()), (1, 1));
        let event = DraftEvent::Network { network };
        let text = serde_json::to_string(&event).unwrap();
        assert!(text.starts_with(r#"{"kind":"network""#), "{text}");
        assert_eq!(serde_json::from_str::<DraftEvent>(&text).unwrap(), event);
    }
}
