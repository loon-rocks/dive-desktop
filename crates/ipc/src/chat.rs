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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EntryView {
    User {
        text: String,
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
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadView {
    pub summary: ThreadSummary,
    pub entries: Vec<EntryView>,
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
                },
                EntryView::Tool {
                    id: "c1".to_string(),
                    author: "chat".to_string(),
                    name: "github__tool__git_log".to_string(),
                    state: ToolCallState::Done,
                },
            ],
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""kind":"tool""#), "{text}");
        assert_eq!(serde_json::from_str::<ThreadView>(&text).unwrap(), view);
    }
}
