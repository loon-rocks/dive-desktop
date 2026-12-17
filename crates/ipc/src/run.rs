use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AskDetail {
    TestRun(Box<TestRunDetail>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestRunDetail {
    pub tool: String,
    #[serde(default)]
    pub purpose: Option<String>,
    pub runs: TestRunKind,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub input: Value,
    #[serde(default)]
    pub effects: TestEffects,
    #[serde(default)]
    pub flagged: Vec<usize>,
    #[serde(default)]
    pub secrets: Vec<String>,
    #[serde(default)]
    pub unset: Vec<String>,
    #[serde(default)]
    pub read_only: Option<bool>,
    #[serde(default)]
    pub uses: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestApproval {
    Automatic,
    Remembered,
    AllInChat,
    Requested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestRunKind {
    Exec,
    Prompt,
    Reshape,
    Decision,
    Image,
    Agent,
    Plan,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestEffects {
    #[serde(default)]
    pub writes: Option<bool>,
    #[serde(default)]
    pub network: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RunEvent {
    Attachment {
        attachment: Box<crate::draft::AttachmentView>,
    },
    Accepted {
        run_id: u64,
    },
    Started {
        name: String,
        session_id: Option<String>,
    },
    TextDelta {
        text: String,
    },
    SolverDelta {
        text: String,
    },
    Handoff {
        from: String,
        to: String,
        back: bool,
    },
    ToolStarted {
        name: String,
        args: Value,
    },
    ToolFinished {
        name: String,
        millis: u64,
        is_error: bool,
    },
    StepStarted {
        call_stack: Vec<String>,
        path: String,
        tool: String,
        input: Value,
    },
    StepFinished {
        call_stack: Vec<String>,
        path: String,
        tool: String,
        result: Value,
        is_error: bool,
        millis: u64,
    },
    ModelCall {
        role: String,
        #[serde(default)]
        model_type: crate::ModelType,
        model: String,
        input_tokens: u64,
        output_tokens: u64,
        #[serde(default)]
        image_tokens: u64,
        millis: u64,
        cost_usd: Option<f64>,
        #[serde(default)]
        nested: bool,
    },
    Span {
        span: Box<crate::SpanView>,
    },
    SubagentStarted {
        run: u64,
        agent: String,
        node: Option<String>,
    },
    SubagentTool {
        run: u64,
        name: String,
        finished: Option<bool>,
    },
    SubagentFinished {
        run: u64,
        status: Option<String>,
        summary: Option<String>,
        is_error: bool,
        seconds: f64,
    },
    Planning,
    Synthesizing,
    Usage {
        summary: String,
    },
    Ask {
        id: u64,
        #[serde(default)]
        step: String,
        prompt: String,
        schema: Value,
        default: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<AskDetail>,
    },
    Tested {
        #[serde(default)]
        step: String,
        detail: Box<TestRunDetail>,
        approval: TestApproval,
    },
    Finished {
        output: Value,
        is_error: bool,
    },
    StoreLost {
        session_id: String,
        run_id: String,
        last_seq: u64,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RunState {
    Running,
    WaitingOnUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityItem {
    pub id: u64,
    pub label: String,
    pub state: RunState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_events_are_tagged_by_kind() {
        let event = RunEvent::Ask {
            id: 7,
            step: "E1".to_string(),
            prompt: "Which repo?".to_string(),
            schema: serde_json::json!({"type": "object"}),
            default: None,
            detail: None,
        };
        let text = serde_json::to_string(&event).unwrap();
        assert!(text.starts_with(r#"{"kind":"ask""#), "{text}");
        assert_eq!(serde_json::from_str::<RunEvent>(&text).unwrap(), event);
        let planning = serde_json::to_string(&RunEvent::Planning).unwrap();
        assert_eq!(planning, r#"{"kind":"planning"}"#);
    }

    #[test]
    fn activity_items_round_trip() {
        let item = ActivityItem {
            id: 1,
            label: "Smoke run".to_string(),
            state: RunState::WaitingOnUser,
        };
        let text = serde_json::to_string(&item).unwrap();
        assert_eq!(serde_json::from_str::<ActivityItem>(&text).unwrap(), item);
    }
}
