use crate::EditItem;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemRemoval {
    pub item: EditItem,
    pub path: String,
    pub overrides: bool,
    pub takes_over: Option<String>,
    pub users: Vec<EditItem>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DraftKind;

    #[test]
    fn removals_round_trip() {
        let removal = ItemRemoval {
            item: EditItem {
                kind: DraftKind::Tool,
                name: "user__echo".to_string(),
            },
            path: "/w/.graph/tools/echo.yaml".to_string(),
            overrides: false,
            takes_over: None,
            users: vec![EditItem {
                kind: DraftKind::Plan,
                name: "caller".to_string(),
            }],
        };
        let text = serde_json::to_string(&removal).unwrap();
        assert_eq!(serde_json::from_str::<ItemRemoval>(&text).unwrap(), removal);
    }
}
