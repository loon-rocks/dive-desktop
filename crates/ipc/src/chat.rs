use crate::draft::DraftFact;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadSummary {
    pub id: String,
    pub title: String,
    pub message_count: i64,
    pub updated_at: i64,
    pub owner: String,
    pub active: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSummary {
    pub name: String,
    pub description: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolCallState {
    Pending,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EntryView {
    User {
        text: String,
        #[serde(default)]
        at: Option<i64>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<String>,
    },
    Model {
        author: String,
        #[serde(default)]
        role: Option<String>,
        #[serde(default)]
        model_type: crate::ModelType,
        model: String,
        input_tokens: u64,
        output_tokens: u64,
        #[serde(default)]
        image_tokens: u64,
        #[serde(default)]
        ms: Option<u64>,
        #[serde(default)]
        cost_micros: Option<u64>,
        #[serde(default)]
        at: Option<i64>,
    },
    Agent {
        author: String,
        text: String,
    },
    Tool {
        id: String,
        author: String,
        name: String,
        state: ToolCallState,
        #[serde(default)]
        summary: String,
        #[serde(default)]
        ms: Option<u64>,
        #[serde(default)]
        card: Option<ToolCard>,
        #[serde(default)]
        nested: Vec<NestedCall>,
        #[serde(default)]
        input: Vec<ValueField>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        output: Vec<ValueField>,
    },
    Handoff {
        from: String,
        to: String,
        message: String,
        back: bool,
    },
    Subagent {
        caller: String,
        agent: String,
        finished: bool,
        steps: usize,
        #[serde(default)]
        node: Option<String>,
        #[serde(default)]
        tools: Vec<(String, Option<bool>)>,
        #[serde(default)]
        status: Option<String>,
        #[serde(default)]
        summary: Option<String>,
        #[serde(default)]
        is_error: bool,
        #[serde(default)]
        seconds: Option<f64>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueField {
    pub key: String,
    pub preview: String,
    pub text: String,
    #[serde(default)]
    pub structured: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ValueField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FileView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileView {
    pub blob: String,
    pub mime: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachedImage {
    pub blob: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

impl FileView {
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NestedCall {
    Model(NestedModel),
    Tool {
        name: String,
        ms: u64,
        #[serde(default)]
        failed: bool,
        #[serde(default)]
        calls: Vec<NestedCall>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NestedModel {
    pub agent: String,
    #[serde(default)]
    pub site: String,
    pub role: String,
    #[serde(default)]
    pub model_type: crate::ModelType,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub image_tokens: u64,
    pub ms: u64,
    #[serde(default)]
    pub cost_micros: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToolCard {
    Interview {
        intro: String,
        confidence: u8,
        missing: String,
        question: String,
        guess: String,
    },
    Restate {
        intro: String,
        facts: Vec<DraftFact>,
    },
    Reply {
        text: String,
    },
    Confirmed {
        confidence: Option<u8>,
    },
    Test {
        entry: String,
        passed: bool,
        answer: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentUsage {
    pub agent: String,
    pub calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub image_tokens: u64,
    #[serde(default)]
    pub images: u64,
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreadView {
    pub summary: ThreadSummary,
    pub entries: Vec<EntryView>,
    #[serde(default)]
    pub usage: Vec<AgentUsage>,
    #[serde(default)]
    pub attachments: Vec<crate::draft::AttachmentView>,
    #[serde(default)]
    pub editable: std::collections::BTreeMap<String, crate::draft::EditItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendResult {
    pub thread_id: Option<String>,
    pub active: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_views_round_trip() {
        let view = ThreadView {
            summary: ThreadSummary {
                id: "t1".to_string(),
                title: "Release notes".to_string(),
                message_count: 2,
                updated_at: 1,
                owner: "chat".to_string(),
                active: "chat".to_string(),
            },
            entries: vec![
                EntryView::User {
                    text: "hi".to_string(),
                    at: Some(1),
                    images: Vec::new(),
                },
                EntryView::Tool {
                    id: "c1".to_string(),
                    author: "chat".to_string(),
                    name: "github__tool__git_log".to_string(),
                    state: ToolCallState::Done,
                    summary: String::new(),
                    ms: None,
                    nested: vec![NestedCall::Model(NestedModel {
                        agent: "tool_drafter".to_string(),
                        site: "agent:chat/agent__tool_drafter".to_string(),
                        role: "drafter".to_string(),
                        model_type: crate::ModelType::Chat,
                        model: "claude-sonnet-5-5".to_string(),
                        input_tokens: 900,
                        output_tokens: 40,
                        image_tokens: 0,
                        ms: 1200,
                        cost_micros: Some(3000),
                    })],
                    card: Some(ToolCard::Interview {
                        intro: "My read.".to_string(),
                        confidence: 70,
                        missing: "auth".to_string(),
                        question: "Auth?".to_string(),
                        guess: "None".to_string(),
                    }),
                    input: vec![ValueField {
                        key: "base".to_string(),
                        preview: "v1".to_string(),
                        text: "v1".to_string(),
                        ..Default::default()
                    }],
                    error: None,
                    output: Vec::new(),
                },
            ],
            usage: vec![AgentUsage {
                agent: "chat".to_string(),
                calls: 2,
                input_tokens: 1200,
                output_tokens: 80,
                image_tokens: 0,
                images: 0,
                cost_usd: None,
            }],
            attachments: Vec::new(),
            editable: std::collections::BTreeMap::from([(
                "plan__release_digest".to_string(),
                crate::draft::EditItem {
                    kind: crate::draft::DraftKind::Plan,
                    name: "release_digest".to_string(),
                },
            )]),
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""kind":"tool""#), "{text}");
        assert_eq!(serde_json::from_str::<ThreadView>(&text).unwrap(), view);
    }
}
