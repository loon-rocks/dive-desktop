use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_round_trips() {
        let info = AppInfo {
            name: "Loon Dive".to_string(),
            version: "0.1.0".to_string(),
        };
        let text = serde_json::to_string(&info).unwrap();
        assert_eq!(serde_json::from_str::<AppInfo>(&text).unwrap(), info);
    }
}
