use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_LIGHT_THEME: &str = "paper";
pub const DEFAULT_DARK_THEME: &str = "dimmed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn default_theme(self) -> &'static str {
        match self {
            ThemeMode::Light => DEFAULT_LIGHT_THEME,
            ThemeMode::Dark => DEFAULT_DARK_THEME,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub ground: String,
    pub surface: String,
    pub raised: String,
    pub border: String,
    pub ink: String,
    pub muted: String,
    pub accent: String,
}

impl ThemeColors {
    pub const NAMES: [&'static str; 7] = [
        "ground", "surface", "raised", "border", "ink", "muted", "accent",
    ];

    pub fn get(&self, name: &str) -> Option<&str> {
        Some(match name {
            "ground" => &self.ground,
            "surface" => &self.surface,
            "raised" => &self.raised,
            "border" => &self.border,
            "ink" => &self.ink,
            "muted" => &self.muted,
            "accent" => &self.accent,
            _ => return None,
        })
    }

    pub fn set(&mut self, name: &str, value: String) {
        let slot = match name {
            "ground" => &mut self.ground,
            "surface" => &mut self.surface,
            "raised" => &mut self.raised,
            "border" => &mut self.border,
            "ink" => &mut self.ink,
            "muted" => &mut self.muted,
            "accent" => &mut self.accent,
            _ => return,
        };
        *slot = value;
    }

    pub fn problems(&self) -> Vec<String> {
        Self::NAMES
            .iter()
            .filter_map(|name| {
                let value = self.get(name).unwrap_or_default();
                (!is_hex(value)).then(|| format!("{name} {value:?} isn't a #rrggbb colour"))
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub mode: ThemeMode,
    pub colors: ThemeColors,
    #[serde(default)]
    pub overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub path: Option<String>,
}

impl Theme {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.colors.problems();
        if self.name.trim().is_empty() {
            problems.push("a theme needs a name".to_string());
        }
        for (token, value) in &self.overrides {
            if !is_token_name(token) {
                problems.push(format!("{token:?} isn't a token name"));
            } else if !is_hex(value) {
                problems.push(format!("{token} {value:?} isn't a #rrggbb colour"));
            }
        }
        problems
    }

    pub fn css_vars(&self) -> Vec<(String, String)> {
        ThemeColors::NAMES
            .iter()
            .map(|name| {
                (
                    format!("--{name}"),
                    self.colors.get(name).unwrap_or_default().to_string(),
                )
            })
            .chain(
                self.overrides
                    .iter()
                    .map(|(token, value)| (format!("--{token}"), value.clone())),
            )
            .collect()
    }
}

pub fn is_hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn hex_from_css(css: &str) -> Option<String> {
    let css = css.trim();
    let channels: Vec<f64> = if let Some(inner) = css
        .strip_prefix("rgba(")
        .or_else(|| css.strip_prefix("rgb("))
    {
        inner
            .trim_end_matches(')')
            .split([',', ' ', '/'])
            .filter(|part| !part.is_empty())
            .take(3)
            .map(|part| part.parse::<f64>().map(|v| v / 255.0))
            .collect::<Result<_, _>>()
            .ok()?
    } else if let Some(inner) = css.strip_prefix("color(srgb ") {
        inner
            .trim_end_matches(')')
            .split([' ', '/'])
            .filter(|part| !part.is_empty())
            .take(3)
            .map(str::parse::<f64>)
            .collect::<Result<_, _>>()
            .ok()?
    } else {
        return None;
    };
    (channels.len() == 3).then(|| {
        channels
            .iter()
            .map(|c| format!("{:02x}", (c.clamp(0.0, 1.0) * 255.0).round() as u8))
            .fold(String::from("#"), |hex, part| hex + &part)
    })
}

fn is_token_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

const LIGHT_ACCENT: &str = "#2b4fc4";
const DARK_ACCENT: &str = "#5577e6";

const BUILTINS: [(&str, &str, ThemeMode, [&str; 6]); 14] = [
    (
        "paper",
        "Paper",
        ThemeMode::Light,
        [
            "#f4f3f0", "#ffffff", "#e9e7e1", "#e4e2dc", "#1b1b19", "#5e5d58",
        ],
    ),
    (
        "chalk",
        "Chalk",
        ThemeMode::Light,
        [
            "#f5f5f4", "#ffffff", "#ebebea", "#e3e3e1", "#18181b", "#5f5f63",
        ],
    ),
    (
        "linen",
        "Linen",
        ThemeMode::Light,
        [
            "#f3efe7", "#fdfbf7", "#e8e2d6", "#e0d9cc", "#1f1b16", "#655e54",
        ],
    ),
    (
        "mist",
        "Mist",
        ThemeMode::Light,
        [
            "#f6f8fa", "#ffffff", "#eaeef2", "#d8dee4", "#1f2328", "#59636e",
        ],
    ),
    (
        "cloud",
        "Cloud",
        ThemeMode::Light,
        [
            "#f2f3f5", "#ffffff", "#e6e8eb", "#dcdfe4", "#1c1f24", "#5c626c",
        ],
    ),
    (
        "frost",
        "Frost",
        ThemeMode::Light,
        [
            "#eef2f8", "#fafcff", "#e1e8f2", "#d3dcea", "#172033", "#56637a",
        ],
    ),
    (
        "dawn",
        "Dawn",
        ThemeMode::Light,
        [
            "#f1f1f8", "#fdfdff", "#e5e5f0", "#dadae8", "#1d1d2e", "#5d5d75",
        ],
    ),
    (
        "dimmed",
        "Dimmed",
        ThemeMode::Dark,
        [
            "#22272e", "#2d333b", "#373e47", "#444c56", "#e6edf3", "#9aa5b1",
        ],
    ),
    (
        "ink",
        "Ink",
        ThemeMode::Dark,
        [
            "#141413", "#1e1e1c", "#2a2a27", "#34332f", "#eceae4", "#a3a198",
        ],
    ),
    (
        "graphite",
        "Graphite",
        ThemeMode::Dark,
        [
            "#1f1f1d", "#292927", "#33332f", "#3e3d39", "#edebe5", "#a6a49b",
        ],
    ),
    (
        "stone",
        "Stone",
        ThemeMode::Dark,
        [
            "#282522", "#322e2a", "#3c3833", "#4a453f", "#efebe4", "#aba498",
        ],
    ),
    (
        "slate",
        "Slate",
        ThemeMode::Dark,
        [
            "#1c1e22", "#25282d", "#2f3238", "#3b3f46", "#e8eaed", "#9da2aa",
        ],
    ),
    (
        "midnight",
        "Midnight",
        ThemeMode::Dark,
        [
            "#10151f", "#172030", "#1f2a3d", "#2a3750", "#e6ecf5", "#97a3b6",
        ],
    ),
    (
        "dusk",
        "Dusk",
        ThemeMode::Dark,
        [
            "#1d2330", "#262e3e", "#30394b", "#3d4759", "#e8edf5", "#9ea8b8",
        ],
    ),
];

pub fn builtin_themes() -> Vec<Theme> {
    BUILTINS
        .iter()
        .map(
            |(id, name, mode, [ground, surface, raised, border, ink, muted])| Theme {
                id: (*id).to_string(),
                name: (*name).to_string(),
                mode: *mode,
                colors: ThemeColors {
                    ground: (*ground).to_string(),
                    surface: (*surface).to_string(),
                    raised: (*raised).to_string(),
                    border: (*border).to_string(),
                    ink: (*ink).to_string(),
                    muted: (*muted).to_string(),
                    accent: match mode {
                        ThemeMode::Light => LIGHT_ACCENT,
                        ThemeMode::Dark => DARK_ACCENT,
                    }
                    .to_string(),
                },
                overrides: BTreeMap::new(),
                builtin: true,
                path: None,
            },
        )
        .collect()
}

pub fn is_builtin_theme(id: &str) -> bool {
    BUILTINS.iter().any(|(builtin, ..)| *builtin == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_builtins_per_mode_with_paper_and_dimmed_first_and_valid() {
        let themes = builtin_themes();
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let ids: Vec<_> = themes
                .iter()
                .filter(|t| t.mode == mode)
                .map(|t| t.id.as_str())
                .collect();
            assert_eq!(ids.len(), 7, "{mode:?}");
            assert_eq!(ids[0], mode.default_theme());
        }
        for theme in &themes {
            assert!(
                theme.problems().is_empty(),
                "{}: {:?}",
                theme.id,
                theme.problems()
            );
            assert!(theme.overrides.is_empty());
        }
    }

    #[test]
    fn problems_name_bad_colours_and_override_tokens() {
        let mut theme = builtin_themes().remove(0);
        theme.colors.ink = "red".into();
        theme.overrides.insert("agent".into(), "#12345".into());
        theme.overrides.insert("Bad Name".into(), "#123456".into());
        let problems = theme.problems();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].starts_with("ink"));
    }

    #[test]
    fn computed_colours_come_back_as_hex() {
        assert_eq!(hex_from_css("rgb(43, 79, 196)").as_deref(), Some("#2b4fc4"));
        assert_eq!(
            hex_from_css("rgba(0, 0, 0, 0.5)").as_deref(),
            Some("#000000")
        );
        assert_eq!(
            hex_from_css("color(srgb 1 0.5 0)").as_deref(),
            Some("#ff8000")
        );
        assert_eq!(hex_from_css("red"), None);
    }

    #[test]
    fn css_vars_carry_the_base_then_the_overrides() {
        let mut theme = builtin_themes().remove(0);
        theme.overrides.insert("agent".into(), "#000000".into());
        let vars = theme.css_vars();
        assert_eq!(vars[0], ("--ground".into(), "#f4f3f0".into()));
        assert_eq!(vars.len(), 8);
        assert_eq!(vars[7], ("--agent".into(), "#000000".into()));
    }
}
