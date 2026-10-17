use crate::run::RunEvent;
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
    #[serde(default)]
    pub thread: Option<String>,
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
    Proposed,
    Changed,
    Drafting,
    Question,
    Drafted,
    Ready,
    Failed,
}

impl NodeStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sketched => "sketched",
            Self::Proposed => "proposed",
            Self::Changed => "changed",
            Self::Drafting => "drafting",
            Self::Question => "question",
            Self::Drafted => "drafted",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FactState {
    Known,
    Guess,
    Asking,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftFact {
    pub label: String,
    pub text: String,
    pub state: FactState,
    pub previous: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DraftInterview {
    pub reply: String,
    pub confidence: u8,
    pub missing: String,
    pub question: Option<String>,
    pub guess: Option<String>,
    pub facts: Vec<DraftFact>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DraftDesign {
    pub title: String,
    pub model: Option<String>,
    pub nodes: Vec<(DraftKind, String)>,
    pub lines: Vec<String>,
    pub principles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DraftDesigns {
    pub yours: DraftDesign,
    pub suggested: DraftDesign,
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
    #[serde(default)]
    pub takes: String,
    #[serde(default)]
    pub returns: String,
    pub sketched: bool,
    pub status: NodeStatus,
    pub yaml: Option<String>,
    pub problems: Vec<String>,
    pub last_run: Option<Value>,
    #[serde(default)]
    pub builder: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub secrets: Vec<NodeSecret>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSecret {
    pub name: String,
    pub set: bool,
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
    #[serde(default)]
    pub interview: Option<DraftInterview>,
    #[serde(default)]
    pub designs: Option<DraftDesigns>,
    #[serde(default)]
    pub testing: Option<String>,
}

impl DraftNetwork {
    pub fn is_empty(&self) -> bool {
        self.restate.is_none()
            && self.nodes.is_empty()
            && self.interview.is_none()
            && self.designs.is_none()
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
    Run {
        event: RunEvent,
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
        network: Box<DraftNetwork>,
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
    #[serde(default)]
    pub thread: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveScope {
    Project,
    Everywhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SaveChoice {
    pub scope: Option<SaveScope>,
    pub skip: Vec<String>,
}

pub const WORKBENCH_AGENTS: &[&str] = &[
    "front_desk",
    "network_drafter",
    "plan_editor",
    "plan_loader",
    "plan_drafter",
    "tool_drafter",
    "agent_drafter",
];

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
            takes: String::new(),
            returns: String::new(),
            sketched: true,
            status: NodeStatus::Sketched,
            yaml: yaml.map(str::to_string),
            problems: Vec::new(),
            last_run: None,
            builder: None,
            note: None,
            secrets: Vec::new(),
        };
        let network = DraftNetwork {
            restate: Some(DraftRestate::default()),
            nodes: vec![node("a", Some("name: a")), node("b", None)],
            ..DraftNetwork::default()
        };
        assert!(!network.is_empty());
        assert_eq!((network.drafted(), network.missing()), (1, 1));
        let event = DraftEvent::Network {
            network: Box::new(network),
        };
        let text = serde_json::to_string(&event).unwrap();
        assert!(text.starts_with(r#"{"kind":"network""#), "{text}");
        assert_eq!(serde_json::from_str::<DraftEvent>(&text).unwrap(), event);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentState {
    #[default]
    Open,
    Saved,
    Discarded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetworkAttachmentView {
    pub state: AttachmentState,
    #[serde(default)]
    pub saved: Option<String>,
    pub network: DraftNetwork,
    #[serde(default)]
    pub item: Option<DraftItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AttachmentView {
    Network(NetworkAttachmentView),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActResult {
    pub message: Option<String>,
    pub attachments: Vec<AttachmentView>,
}
