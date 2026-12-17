use crate::draft::DraftFact;
use serde::{Deserialize, Serialize};

pub const TURN_IN_PROGRESS: &str =
    "turn_in_progress: another turn is running in this session. You can reply once it ends.";

pub const LOST_NOT_EXPIRED: &str = "The lost turn hasn't expired yet; try again in a few seconds.";

pub const PAGE_SIZE: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub message_count: i64,
    pub updated_at: i64,
    pub owner: String,
    pub active: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub deployment: String,
    #[serde(default)]
    pub environment: String,
    #[serde(default)]
    pub running: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunIdentity {
    pub user: String,
    pub tenant: String,
    pub deployment: String,
    pub environment: String,
}

impl RunIdentity {
    pub fn origin(&self) -> String {
        origin_label(&self.deployment, &self.environment)
    }
}

pub fn origin_label(deployment: &str, environment: &str) -> String {
    [deployment, environment]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

impl SessionSummary {
    pub fn other_user(&self, me: &RunIdentity) -> Option<&str> {
        (!self.user.is_empty() && self.user != me.user).then_some(self.user.as_str())
    }

    pub fn other_origin(&self, me: &RunIdentity) -> Option<String> {
        let elsewhere = !self.deployment.is_empty()
            && (self.deployment != me.deployment || self.environment != me.environment);
        elsewhere.then(|| origin_label(&self.deployment, &self.environment))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SessionOrigin {
    pub deployment: String,
    pub environment: String,
}

impl SessionOrigin {
    pub fn label(&self) -> String {
        origin_label(&self.deployment, &self.environment)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionQuery {
    pub everyone: bool,
    pub origin: Option<SessionOrigin>,
    pub offset: usize,
    pub limit: usize,
}

impl SessionQuery {
    pub fn filters_on(&self) -> usize {
        usize::from(self.everyone) + usize::from(self.origin.is_some())
    }

    pub fn describe(&self) -> Option<String> {
        if self.filters_on() == 0 {
            return None;
        }
        let who = if self.everyone { "Everyone" } else { "Mine" };
        Some(match &self.origin {
            Some(origin) => format!("{who} \u{b7} {}", origin.label()),
            None => who.to_string(),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionPage {
    pub sessions: Vec<SessionSummary>,
    pub more: bool,
    pub shared: bool,
    pub me: RunIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSummary {
    pub name: String,
    pub description: String,
    pub source: String,
    #[serde(default)]
    pub scope: crate::Scope,
    #[serde(default)]
    pub missing: Vec<crate::MissingItem>,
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
        #[serde(default)]
        span: Option<String>,
    },
    Agent {
        author: String,
        text: String,
    },
    Failed {
        author: String,
        error: String,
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
        span: Option<String>,
        #[serde(default)]
        input: Vec<ValueField>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        needs_sign_in: Option<String>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named: Vec<FileView>,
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
pub struct SessionView {
    pub summary: SessionSummary,
    pub entries: Vec<EntryView>,
    #[serde(default)]
    pub usage: Vec<AgentUsage>,
    #[serde(default)]
    pub attachments: Vec<crate::draft::AttachmentView>,
    #[serde(default)]
    pub editable: std::collections::BTreeMap<String, crate::draft::EditItem>,
    #[serde(default)]
    pub spans: Vec<crate::SpanView>,
    #[serde(default)]
    pub live: Option<RunIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendResult {
    pub session_id: Option<String>,
    pub active: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_views_round_trip() {
        let view = SessionView {
            summary: SessionSummary {
                id: "t1".to_string(),
                title: "Release notes".to_string(),
                message_count: 2,
                updated_at: 1,
                owner: "chat".to_string(),
                active: "chat".to_string(),
                ..SessionSummary::default()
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
                    span: Some("53995c3f42cd8ad8".to_string()),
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
                    needs_sign_in: Some("linear".to_string()),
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
            spans: Vec::new(),
            live: None,
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""kind":"tool""#), "{text}");
        assert_eq!(serde_json::from_str::<SessionView>(&text).unwrap(), view);
    }

    fn me() -> RunIdentity {
        RunIdentity {
            user: "ada@example.com".into(),
            tenant: "acme".into(),
            deployment: "desktop".into(),
            environment: "local".into(),
        }
    }

    #[test]
    fn a_row_names_another_person_and_a_session_from_elsewhere() {
        let mine = SessionSummary {
            user: "ada@example.com".into(),
            deployment: "desktop".into(),
            environment: "local".into(),
            ..SessionSummary::default()
        };
        assert_eq!(mine.other_user(&me()), None);
        assert_eq!(mine.other_origin(&me()), None);
        let theirs = SessionSummary {
            user: "bo@example.com".into(),
            deployment: "api".into(),
            environment: "production".into(),
            ..SessionSummary::default()
        };
        assert_eq!(theirs.other_user(&me()), Some("bo@example.com"));
        assert_eq!(
            theirs.other_origin(&me()).as_deref(),
            Some("api \u{b7} production")
        );
        assert_eq!(SessionSummary::default().other_origin(&me()), None);
    }

    #[test]
    fn the_filter_counts_and_names_what_differs_from_mine() {
        let mine = SessionQuery::default();
        assert_eq!(mine.filters_on(), 0);
        assert_eq!(mine.describe(), None);
        let production = SessionQuery {
            everyone: true,
            origin: Some(SessionOrigin {
                deployment: "api".into(),
                environment: "production".into(),
            }),
            ..SessionQuery::default()
        };
        assert_eq!(production.filters_on(), 2);
        assert_eq!(
            production.describe().as_deref(),
            Some("Everyone \u{b7} api \u{b7} production")
        );
    }
}
