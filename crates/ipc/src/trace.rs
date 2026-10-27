use crate::{ModelType, ValueField};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpanKind {
    Turn,
    Run,
    Agent,
    Plan,
    Tool,
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanModel {
    pub role: String,
    pub model: String,
    #[serde(default)]
    pub model_type: ModelType,
    #[serde(default)]
    pub site: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub image_tokens: u64,
    #[serde(default)]
    pub cost_micros: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub withheld: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanView {
    pub id: String,
    pub trace: String,
    #[serde(default)]
    pub parent: Option<String>,
    pub name: String,
    pub kind: SpanKind,
    pub start_us: u64,
    #[serde(default)]
    pub end_us: Option<u64>,
    #[serde(default)]
    pub failed: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input: Vec<ValueField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<ValueField>,
    #[serde(default)]
    pub model: Option<SpanModel>,
    #[serde(default)]
    pub call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<(String, String)>,
}

impl SpanView {
    pub fn ms(&self) -> Option<u64> {
        self.end_us
            .map(|end| end.saturating_sub(self.start_us) / 1000)
    }

    pub fn finished(&self) -> bool {
        self.end_us.is_some()
    }

    pub fn is_root(&self) -> bool {
        self.parent.is_none() && matches!(self.kind, SpanKind::Turn | SpanKind::Run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_round_trip_and_time_in_milliseconds() {
        let span = SpanView {
            id: "00f067aa0ba902b7".to_string(),
            trace: "4bf92f3577b34da6a3ce929d0e0e4736".to_string(),
            parent: None,
            name: "front_desk".to_string(),
            kind: SpanKind::Turn,
            start_us: 1_767_225_600_000_000,
            end_us: Some(1_767_225_602_500_000),
            failed: false,
            error: None,
            input: Vec::new(),
            output: Vec::new(),
            model: Some(SpanModel {
                role: "chat".to_string(),
                model: "claude-haiku-4-5".to_string(),
                model_type: ModelType::Chat,
                site: "agent:front_desk".to_string(),
                input_tokens: 10,
                output_tokens: 2,
                image_tokens: 0,
                cost_micros: Some(30),
                withheld: Vec::new(),
            }),
            call_id: None,
            facts: vec![("path".to_string(), "E1".to_string())],
        };
        let text = serde_json::to_string(&span).unwrap();
        assert!(text.contains(r#""kind":"turn""#), "{text}");
        assert_eq!(serde_json::from_str::<SpanView>(&text).unwrap(), span);
        assert_eq!(span.ms(), Some(2500));
        assert!(span.is_root() && span.finished());
    }
}
