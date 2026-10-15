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
    Saved {
        ok: bool,
        message: String,
    },
    Ask {
        id: u64,
        tool: String,
        schema: Value,
        default: Option<Value>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftOpened {
    pub active: String,
    pub item: Option<DraftItem>,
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
}
