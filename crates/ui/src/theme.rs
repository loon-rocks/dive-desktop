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

pub const FIXED: [&str; 21] = [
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

pub const DERIVED: [&str; 45] = [
    "nav",
    "nav-border",
    "glass",
    "content",
    "detail-bg",
    "ink-2",
    "faint",
    "accent-text",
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
    "start-ground",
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
    use std::collections::BTreeSet;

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
            .filter(|name| !loon_dive_ipc::ThemeColors::NAMES.contains(name))
            .collect();
        let offered: BTreeSet<&str> = FIXED.iter().chain(DERIVED.iter()).copied().collect();
        assert_eq!(offered.len(), FIXED.len() + DERIVED.len());
        assert_eq!(declared, offered);
    }

    #[test]
    fn an_unknown_or_wrong_mode_id_falls_back_to_the_default() {
        let list = builtin_themes();
        let mut settings = Settings {
            light_theme: "dimmed".into(),
            dark_theme: "gone".into(),
            ..Settings::default()
        };
        assert_eq!(active(&list, &settings, ThemeMode::Light).id, "paper");
        assert_eq!(active(&list, &settings, ThemeMode::Dark).id, "dimmed");
        settings.dark_theme = "dusk".into();
        assert_eq!(active(&list, &settings, ThemeMode::Dark).id, "dusk");
    }
}
