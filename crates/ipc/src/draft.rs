use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftKind {
    Agent,
    Plan,
    Tool,
}

impl DraftKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Plan => "plan",
            Self::Tool => "tool",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DraftStart {
    pub kind: Option<DraftKind>,
    pub name: Option<String>,
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub items: Vec<EditItem>,
    #[serde(default)]
    pub evidence: Option<EvidenceSource>,
}

impl DraftStart {
    pub fn edit(items: Vec<EditItem>, evidence: Option<EvidenceSource>) -> Self {
        Self {
            items,
            evidence,
            ..Self::default()
        }
    }

    pub fn is_edit(&self) -> bool {
        !self.items.is_empty() || self.evidence.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EditItem {
    pub kind: DraftKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceSource {
    pub session: String,
    pub call: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceView {
    pub session: String,
    #[serde(default)]
    pub call: Option<String>,
    pub item: EditItem,
    #[serde(default)]
    pub input: Value,
    #[serde(default)]
    pub output: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub input_fields: Vec<crate::chat::ValueField>,
    #[serde(default)]
    pub output_fields: Vec<crate::chat::ValueField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedFile {
    pub kind: DraftKind,
    pub name: String,
    pub path: String,
    pub destination: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SaveResult {
    pub saved: String,
    #[serde(default)]
    pub files: Vec<SavedFile>,
    #[serde(default)]
    pub untested: bool,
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
    #[serde(default)]
    pub problem: String,
    #[serde(default)]
    pub change: String,
    pub success: String,
    pub constraint: String,
    pub out_of_scope: Vec<String>,
}

impl DraftRestate {
    pub fn is_edit(&self) -> bool {
        !self.problem.is_empty() || !self.change.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditRole {
    Edit,
    #[default]
    New,
    AsIs,
}

impl EditRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::New => "new",
            Self::AsIs => "as is",
        }
    }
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
    #[serde(default)]
    pub change: String,
    #[serde(default)]
    pub role: EditRole,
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
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub pack: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSecret {
    pub name: String,
    pub set: bool,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSecret {
    pub name: String,
    pub tools: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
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
    #[serde(default)]
    pub reason: Option<String>,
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
    #[serde(default)]
    pub test_secrets: Vec<TestSecret>,
    #[serde(default)]
    pub waiting_on_secrets: bool,
}

impl DraftNode {
    pub fn edit_pending(&self) -> bool {
        self.sketched && self.role == EditRole::Edit && !self.changed
    }
}

impl DraftNetwork {
    pub fn is_empty(&self) -> bool {
        self.restate.is_none()
            && self.nodes.is_empty()
            && self.interview.is_none()
            && self.designs.is_none()
    }

    pub fn is_edit(&self) -> bool {
        self.nodes.iter().any(|node| node.base.is_some())
    }

    pub fn changed(&self) -> usize {
        self.nodes.iter().filter(|node| node.changed).count()
    }

    pub fn drafted(&self) -> usize {
        self.nodes.iter().filter(|node| node.yaml.is_some()).count()
    }

    pub fn missing(&self) -> usize {
        self.nodes
            .iter()
            .filter(|node| node.sketched && (node.yaml.is_none() || node.edit_pending()))
            .count()
    }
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
    fn attachment_views_round_trip() {
        let view = AttachmentView::Network(NetworkAttachmentView {
            state: AttachmentState::Saved,
            saved: Some("saved 2 files".to_string()),
            network: DraftNetwork::default(),
            item: Some(DraftItem {
                kind: DraftKind::Tool,
                yaml: "name: greet\n".to_string(),
                problems: Vec::new(),
                tested: true,
                last_run: Some(serde_json::json!({"said": "hello"})),
                dirty: true,
            }),
        });
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.starts_with(r#"{"kind":"network""#), "{text}");
        assert_eq!(serde_json::from_str::<AttachmentView>(&text).unwrap(), view);
    }

    #[test]
    fn an_edit_start_and_its_evidence_round_trip() {
        let old: DraftStart =
            serde_json::from_str(r#"{"kind":"tool","name":"greet","session":null}"#).unwrap();
        assert!(!old.is_edit());
        let start = DraftStart::edit(
            vec![EditItem {
                kind: DraftKind::Plan,
                name: "scored_search".into(),
            }],
            Some(EvidenceSource {
                session: "t1".into(),
                call: "c1".into(),
            }),
        );
        assert!(start.is_edit());
        let text = serde_json::to_string(&start).unwrap();
        assert_eq!(serde_json::from_str::<DraftStart>(&text).unwrap(), start);
        let view = AttachmentView::Evidence(EvidenceView {
            session: "t1".into(),
            call: Some("c1".into()),
            item: EditItem {
                kind: DraftKind::Plan,
                name: "scored_search".into(),
            },
            input: serde_json::json!({"query": "ghostty"}),
            output: None,
            error: Some("400".into()),
            input_fields: Vec::new(),
            output_fields: Vec::new(),
        });
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.starts_with(r#"{"kind":"evidence""#), "{text}");
        assert_eq!(serde_json::from_str::<AttachmentView>(&text).unwrap(), view);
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
            change: String::new(),
            role: EditRole::New,
            sketched: true,
            status: NodeStatus::Sketched,
            yaml: yaml.map(str::to_string),
            problems: Vec::new(),
            last_run: None,
            builder: None,
            note: None,
            secrets: Vec::new(),
            origin: String::new(),
            pack: None,
            path: None,
            base: None,
            changed: false,
        };
        let network = DraftNetwork {
            restate: Some(DraftRestate::default()),
            nodes: vec![node("a", Some("name: a")), node("b", None)],
            ..DraftNetwork::default()
        };
        assert!(!network.is_empty());
        assert_eq!((network.drafted(), network.missing()), (1, 1));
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
#[allow(clippy::large_enum_variant)]
pub enum AttachmentView {
    Network(NetworkAttachmentView),
    Evidence(EvidenceView),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActResult {
    pub message: Option<String>,
    pub attachments: Vec<AttachmentView>,
    #[serde(default)]
    pub saved: Option<SaveResult>,
}
