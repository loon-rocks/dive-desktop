use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotScript {
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_themes")]
    pub themes: Vec<ShotTheme>,
    #[serde(default = "default_start_ms")]
    pub start_ms: u32,
    #[serde(default = "default_settle_ms")]
    pub settle_ms: u32,
    #[serde(default, rename = "shot")]
    pub shots: Vec<Shot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub name: String,
    pub section: ShotSection,
    #[serde(default)]
    pub select: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub available: Option<String>,
    #[serde(default)]
    pub tab: Option<ShotTab>,
    #[serde(default)]
    pub left_pane: Option<bool>,
    #[serde(default)]
    pub right_pane: Option<bool>,
    #[serde(default)]
    pub palette: bool,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub themes: Option<Vec<ShotTheme>>,
    #[serde(default)]
    pub settle_ms: Option<u32>,
    #[serde(default = "default_pages")]
    pub pages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotSection {
    Chats,
    Agents,
    Plans,
    Tools,
    Packs,
    Settings,
    DesignSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShotTheme {
    Light,
    Dark,
}

impl ShotTheme {
    pub fn label(self) -> &'static str {
        match self {
            ShotTheme::Light => "light",
            ShotTheme::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShotTab {
    General,
    Models,
    Secrets,
    Providers,
    Config,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub stem: String,
    pub width: u32,
    pub height: u32,
    pub theme: ShotTheme,
    pub settle_ms: u32,
    pub pages: u32,
}

impl Frame {
    pub fn file(&self, page: u32) -> String {
        if page == 0 {
            format!("{}.png", self.stem)
        } else {
            format!("{}-{}.png", self.stem, page + 1)
        }
    }
}

impl ShotScript {
    pub fn frames(&self, shot: &Shot) -> Vec<Frame> {
        let themes = shot.themes.as_ref().unwrap_or(&self.themes);
        themes
            .iter()
            .map(|&theme| Frame {
                stem: format!("{}-{}", shot.name, theme.label()),
                width: shot.width.unwrap_or(self.width),
                height: shot.height.unwrap_or(self.height),
                theme,
                settle_ms: shot.settle_ms.unwrap_or(self.settle_ms),
                pages: shot.pages,
            })
            .collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for shot in &self.shots {
            let valid = !shot.name.is_empty()
                && shot
                    .name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !valid {
                problems.push(format!(
                    "shot name {:?} must be letters, digits, - or _",
                    shot.name
                ));
            }
            if !seen.insert(shot.name.as_str()) {
                problems.push(format!("shot name {:?} is used twice", shot.name));
            }
            if shot.pages == 0 {
                problems.push(format!("shot {:?} needs at least one page", shot.name));
            }
            if shot.themes.as_ref().unwrap_or(&self.themes).is_empty() {
                problems.push(format!("shot {:?} has no themes", shot.name));
            }
        }
        problems
    }
}

fn default_width() -> u32 {
    1280
}

fn default_height() -> u32 {
    820
}

fn default_themes() -> Vec<ShotTheme> {
    vec![ShotTheme::Light, ShotTheme::Dark]
}

fn default_start_ms() -> u32 {
    3000
}

fn default_settle_ms() -> u32 {
    700
}

fn default_pages() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(json: &str) -> ShotScript {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_shot_runs_once_per_theme_with_the_script_defaults() {
        let script = script(r#"{"shot":[{"name":"chats","section":"chats"}]}"#);
        let frames = script.frames(&script.shots[0]);
        assert_eq!(
            frames.iter().map(|f| f.file(0)).collect::<Vec<_>>(),
            ["chats-light.png", "chats-dark.png"]
        );
        assert_eq!(frames[0].pages, 1);
        assert_eq!((frames[0].width, frames[0].height), (1280, 820));
        assert_eq!(frames[0].settle_ms, 700);
    }

    #[test]
    fn a_shot_overrides_size_themes_and_settle_time() {
        let script = script(
            r#"{"width":1000,"shot":[{"name":"narrow","section":"design-system","width":900,"themes":["dark"],"settle_ms":50}]}"#,
        );
        let frames = script.frames(&script.shots[0]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].file(0), "narrow-dark.png");
        assert_eq!((frames[0].width, frames[0].height), (900, 820));
        assert_eq!(frames[0].settle_ms, 50);
    }

    #[test]
    fn later_pages_are_numbered_from_two() {
        let script = script(
            r#"{"shot":[{"name":"gallery","section":"design-system","pages":3,"themes":["light"]}]}"#,
        );
        let frame = &script.frames(&script.shots[0])[0];
        assert_eq!(
            (0..frame.pages)
                .map(|page| frame.file(page))
                .collect::<Vec<_>>(),
            [
                "gallery-light.png",
                "gallery-light-2.png",
                "gallery-light-3.png"
            ]
        );
    }

    #[test]
    fn unknown_keys_are_refused() {
        let error = serde_json::from_str::<ShotScript>(
            r#"{"shot":[{"name":"a","section":"chats","selected":"x"}]}"#,
        )
        .unwrap_err();
        assert!(error.to_string().contains("selected"), "{error}");
    }

    #[test]
    fn bad_and_repeated_names_are_problems() {
        let script = script(
            r#"{"shot":[{"name":"a b","section":"chats"},{"name":"x","section":"tools"},{"name":"x","section":"packs","themes":[],"pages":0}]}"#,
        );
        let problems = script.problems();
        assert_eq!(problems.len(), 4, "{problems:?}");
    }
}
