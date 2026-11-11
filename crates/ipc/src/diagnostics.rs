use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    pub section: String,
    pub session: Option<String>,
    pub agent: Option<String>,
    pub plan: Option<String>,
    pub plan_step: Option<String>,
    pub tool: Option<String>,
    pub sending: bool,
    pub errors: Vec<String>,
    pub window: (u32, u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_round_trips() {
        let state = UiState {
            section: "Chats".into(),
            session: Some("t1".into()),
            window: (1200, 800),
            ..UiState::default()
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("\"planStep\""), "{json}");
        assert_eq!(serde_json::from_str::<UiState>(&json).unwrap(), state);
    }
}
