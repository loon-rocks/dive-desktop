use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub root: String,
    pub name: String,
    pub display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WorkspaceStatus {
    Ready,
    Failed { problems: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub current: RecentWorkspace,
    pub is_default: bool,
    pub status: WorkspaceStatus,
    pub recent: Vec<RecentWorkspace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_state_round_trips_with_a_failed_status() {
        let state = WorkspaceState {
            current: RecentWorkspace {
                root: "/work/site".to_string(),
                name: "site".to_string(),
                display: "/work/site".to_string(),
            },
            is_default: false,
            status: WorkspaceStatus::Failed {
                problems: vec!["config does not match the expected schema".to_string()],
            },
            recent: Vec::new(),
        };
        let text = serde_json::to_string(&state).unwrap();
        assert!(text.contains(r#""kind":"failed""#), "{text}");
        assert_eq!(
            serde_json::from_str::<WorkspaceState>(&text).unwrap(),
            state
        );
    }
}
