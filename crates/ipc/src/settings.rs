use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Onboarding {
    pub step: u8,
    pub finished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub left_pane: bool,
    pub right_pane: bool,
    pub right_width: u32,
    pub onboarding: Onboarding,
    pub installed_web_pack: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            left_pane: true,
            right_pane: true,
            right_width: 360,
            onboarding: Onboarding::default(),
            installed_web_pack: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_take_their_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(settings.theme, ThemeChoice::Dark);
        assert!(settings.left_pane && settings.right_pane);
        assert_eq!(settings.right_width, 360);
        assert_eq!(settings.onboarding, Onboarding::default());
    }

    #[test]
    fn settings_round_trip() {
        let settings = Settings {
            theme: ThemeChoice::Light,
            left_pane: false,
            right_pane: true,
            right_width: 420,
            onboarding: Onboarding {
                step: 3,
                finished: false,
            },
            installed_web_pack: true,
        };
        let text = serde_json::to_string(&settings).unwrap();
        assert!(text.contains(r#""theme":"light""#), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
    }
}
