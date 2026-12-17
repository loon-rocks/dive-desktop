use crate::themes::{ThemeMode, DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME};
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
    pub light_theme: String,
    pub dark_theme: String,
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
            light_theme: DEFAULT_LIGHT_THEME.to_string(),
            dark_theme: DEFAULT_DARK_THEME.to_string(),
            left_pane: true,
            right_pane: true,
            right_width: 360,
            onboarding: Onboarding::default(),
            installed_web_pack: false,
        }
    }
}

impl Settings {
    pub fn theme_for(&self, mode: ThemeMode) -> &str {
        match mode {
            ThemeMode::Light => &self.light_theme,
            ThemeMode::Dark => &self.dark_theme,
        }
    }

    pub fn set_theme_for(&mut self, mode: ThemeMode, id: String) {
        match mode {
            ThemeMode::Light => self.light_theme = id,
            ThemeMode::Dark => self.dark_theme = id,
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
        assert_eq!(settings.theme_for(ThemeMode::Light), "github-light");
        assert_eq!(settings.theme_for(ThemeMode::Dark), "github-dark-dimmed");
    }

    #[test]
    fn settings_round_trip() {
        let settings = Settings {
            theme: ThemeChoice::Light,
            light_theme: "mist".into(),
            dark_theme: "my-dusk".into(),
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
