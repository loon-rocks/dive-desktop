use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{builtin_themes, hex_from_css, Settings, Theme, ThemeChoice, ThemeMode};

pub const CHANGED: &str = "themes-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    Light,
    Dark,
}

impl Resolved {
    pub fn mode(self) -> ThemeMode {
        match self {
            Resolved::Light => ThemeMode::Light,
            Resolved::Dark => ThemeMode::Dark,
        }
    }
}

pub fn resolve(choice: ThemeChoice, os_prefers_dark: bool) -> Resolved {
    match choice {
        ThemeChoice::Light => Resolved::Light,
        ThemeChoice::Dark => Resolved::Dark,
        ThemeChoice::System if os_prefers_dark => Resolved::Dark,
        ThemeChoice::System => Resolved::Light,
    }
}

pub const CHOICES: [(ThemeChoice, &str); 3] = [
    (ThemeChoice::System, "System"),
    (ThemeChoice::Light, "Light"),
    (ThemeChoice::Dark, "Dark"),
];

pub const FIXED: [&str; 22] = [
    "accent-text",
    "on-accent",
    "danger",
    "shadow",
    "agent",
    "decide",
    "image",
    "agent-ink",
    "plan",
    "plan-ink",
    "tool",
    "tool-ink",
    "testing-fg",
    "ready-fg",
    "failed-fg",
    "missing-fg",
    "subagent",
    "subagent-ink",
    "edge-uses",
    "code-string",
    "scrim",
    "shadow-modal",
];

pub const DERIVED: [&str; 44] = [
    "nav",
    "nav-border",
    "glass",
    "content",
    "detail-bg",
    "overlay",
    "ink-2",
    "faint",
    "danger-tint",
    "agent-tint",
    "image-tint",
    "plan-tint",
    "tool-tint",
    "testing-bg",
    "testing-border",
    "testing-track",
    "ready-bg",
    "ready-border",
    "failed-bg",
    "failed-border",
    "failed-surface",
    "missing-bg",
    "missing-border",
    "missing-surface",
    "neutral-bg",
    "neutral-fg",
    "queued-border",
    "subagent-surface",
    "subagent-line",
    "selected",
    "bubble",
    "pane",
    "field-border",
    "send",
    "row-divider",
    "label",
    "line-highlight",
    "agent-shade-1",
    "agent-shade-2",
    "agent-shade-3",
    "subagent-badge",
    "field-soft",
    "border-soft",
    "file-card",
];

#[derive(Clone, Copy)]
pub struct ThemesState {
    pub list: RwSignal<Vec<Theme>>,
    pub draft: RwSignal<Option<Theme>>,
    pub error: RwSignal<Option<String>>,
}

impl ThemesState {
    pub fn new() -> Self {
        Self {
            list: RwSignal::new(builtin_themes()),
            draft: RwSignal::new(None),
            error: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            if let Ok(list) = ipc::themes().await {
                self.list.set(list);
            }
        });
    }

    pub fn of(self, mode: ThemeMode) -> Vec<Theme> {
        self.list
            .get()
            .into_iter()
            .filter(|theme| theme.mode == mode)
            .collect()
    }
}

pub fn active(list: &[Theme], settings: &Settings, mode: ThemeMode) -> Theme {
    let wanted = settings.theme_for(mode);
    list.iter()
        .find(|theme| theme.id == wanted && theme.mode == mode)
        .or_else(|| list.iter().find(|theme| theme.id == mode.default_theme()))
        .cloned()
        .unwrap_or_else(|| {
            builtin_themes()
                .into_iter()
                .find(|theme| theme.id == mode.default_theme())
                .expect("every mode has a default built-in")
        })
}

pub fn style(theme: &Theme) -> String {
    theme
        .css_vars()
        .into_iter()
        .map(|(name, value)| format!("{name}: {value};"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn computed_hex(token: &str) -> Option<String> {
    let document = document();
    let probe = document.create_element("span").ok()?;
    let _ = probe.set_attribute(
        "style",
        &format!("position: absolute; visibility: hidden; color: var(--{token});"),
    );
    let body = document.body()?;
    let _ = body.append_child(&probe);
    let color = window()
        .get_computed_style(&probe)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value("color").ok());
    probe.remove();
    color.as_deref().and_then(hex_from_css)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: [&str; 7] = [
        "ground", "surface", "raised", "border", "ink", "muted", "accent",
    ];

    #[test]
    fn system_follows_the_os_and_explicit_choices_ignore_it() {
        assert_eq!(resolve(ThemeChoice::System, true), Resolved::Dark);
        assert_eq!(resolve(ThemeChoice::System, false), Resolved::Light);
        assert_eq!(resolve(ThemeChoice::Light, true), Resolved::Light);
        assert_eq!(resolve(ThemeChoice::Dark, false), Resolved::Dark);
    }

    #[test]
    fn every_colour_token_but_the_base_can_be_overridden() {
        let css = include_str!("../styles/tokens.css");
        let declared: BTreeSet<&str> = css
            .lines()
            .filter_map(|line| line.trim().strip_prefix("--"))
            .filter_map(|line| line.split(':').next())
            .filter(|name| {
                !name.starts_with("font-") && !name.starts_with("mix-") && *name != "radius"
            })
            .filter(|name| !BASE.contains(name))
            .collect();
        let offered: BTreeSet<&str> = FIXED.iter().chain(DERIVED.iter()).copied().collect();
        assert_eq!(offered.len(), FIXED.len() + DERIVED.len());
        assert_eq!(declared, offered);
    }

    fn block(css: &str, selector: &str) -> BTreeMap<String, String> {
        let start = css.find(selector).expect("selector") + selector.len();
        let body = &css[start..start + css[start..].find('}').expect("block end")];
        body.lines()
            .filter_map(|line| line.trim().strip_prefix("--"))
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| {
                (
                    name.trim().to_string(),
                    value.trim().trim_end_matches(';').to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn token_defaults_are_the_default_themes() {
        let css = include_str!("../styles/tokens.css");
        let list = builtin_themes();
        for (selector, id) in [
            (
                "[data-theme=\"light\"] {",
                loon_dive_ipc::DEFAULT_LIGHT_THEME,
            ),
            ("[data-theme=\"dark\"] {", loon_dive_ipc::DEFAULT_DARK_THEME),
        ] {
            let declared = block(css, selector);
            let theme = list.iter().find(|t| t.id == id).unwrap();
            let wrong: Vec<String> = theme
                .tokens()
                .vars()
                .into_iter()
                .filter(|(name, value)| declared.get(*name) != Some(value))
                .map(|(name, value)| format!("  --{name}: {value};"))
                .collect();
            assert!(
                wrong.is_empty(),
                "{id} in tokens.css should have:\n{}",
                wrong.join("\n")
            );
        }
    }

    #[test]
    fn an_unknown_or_wrong_mode_id_falls_back_to_the_default() {
        let list = builtin_themes();
        let mut settings = Settings {
            light_theme: "github-dark-dimmed".into(),
            dark_theme: "gone".into(),
            ..Settings::default()
        };
        assert_eq!(
            active(&list, &settings, ThemeMode::Light).id,
            "github-light"
        );
        assert_eq!(
            active(&list, &settings, ThemeMode::Dark).id,
            "github-dark-dimmed"
        );
        settings.dark_theme = "nord".into();
        assert_eq!(active(&list, &settings, ThemeMode::Dark).id, "nord");
    }
}
