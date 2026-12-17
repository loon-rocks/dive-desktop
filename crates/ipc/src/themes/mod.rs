mod builtins;
mod colour;

use builtins::BUILTINS;
use colour::{chroma, contrast, delta_e, hex, lerp, luminance, mix_lab, mix_srgb, parse, Rgb};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_LIGHT_THEME: &str = "github-light";
pub const DEFAULT_DARK_THEME: &str = "github-dark-dimmed";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeGroup {
    Popular,
    HighContrast,
    Loon,
    #[default]
    Custom,
}

impl ThemeGroup {
    pub const ALL: [ThemeGroup; 4] = [
        ThemeGroup::Popular,
        ThemeGroup::HighContrast,
        ThemeGroup::Loon,
        ThemeGroup::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeGroup::Popular => "Popular",
            ThemeGroup::HighContrast => "High contrast",
            ThemeGroup::Loon => "Loon",
            ThemeGroup::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ThemePalette {
    pub background: String,
    pub foreground: String,
    #[serde(rename = "cursor-color")]
    pub cursor: String,
    pub cursor_text: String,
    pub selection_background: String,
    pub selection_foreground: String,
    pub palette: Vec<String>,
}

pub const ANSI_NAMES: [&str; 8] = [
    "Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White",
];

impl ThemePalette {
    pub const TERMINAL: [(&'static str, &'static str); 6] = [
        ("background", "Background"),
        ("foreground", "Text"),
        ("cursor-color", "Cursor"),
        ("cursor-text", "Cursor text"),
        ("selection-background", "Selection"),
        ("selection-foreground", "Selected text"),
    ];

    pub fn get(&self, name: &str) -> Option<&str> {
        Some(match name {
            "background" => &self.background,
            "foreground" => &self.foreground,
            "cursor-color" => &self.cursor,
            "cursor-text" => &self.cursor_text,
            "selection-background" => &self.selection_background,
            "selection-foreground" => &self.selection_foreground,
            _ => return self.palette.get(ansi_index(name)?).map(String::as_str),
        })
    }

    pub fn set(&mut self, name: &str, value: String) {
        let slot = match name {
            "background" => &mut self.background,
            "foreground" => &mut self.foreground,
            "cursor-color" => &mut self.cursor,
            "cursor-text" => &mut self.cursor_text,
            "selection-background" => &mut self.selection_background,
            "selection-foreground" => &mut self.selection_foreground,
            _ => match ansi_index(name).and_then(|i| self.palette.get_mut(i)) {
                Some(slot) => slot,
                None => return,
            },
        };
        *slot = value;
    }

    pub fn mode(&self) -> ThemeMode {
        match (parse(&self.background), parse(&self.foreground)) {
            (Some(bg), Some(fg)) if luminance(bg) < luminance(fg) => ThemeMode::Dark,
            _ => ThemeMode::Light,
        }
    }

    pub fn text_contrast(&self) -> f64 {
        match (parse(&self.background), parse(&self.foreground)) {
            (Some(bg), Some(fg)) => contrast(bg, fg),
            _ => 1.0,
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems: Vec<String> = Self::TERMINAL
            .iter()
            .filter_map(|(name, _)| {
                let value = self.get(name).unwrap_or_default();
                (!is_hex(value)).then(|| format!("{name} {value:?} isn't a #rrggbb colour"))
            })
            .collect();
        if self.palette.len() != 16 {
            problems.push(format!(
                "the palette needs 16 colours, not {}",
                self.palette.len()
            ));
        }
        for (i, value) in self.palette.iter().enumerate() {
            if !is_hex(value) {
                problems.push(format!("palette {i} {value:?} isn't a #rrggbb colour"));
            }
        }
        problems
    }
}

pub fn ansi_name(index: usize) -> String {
    format!("palette-{index}")
}

fn ansi_index(name: &str) -> Option<usize> {
    name.strip_prefix("palette-")?
        .parse()
        .ok()
        .filter(|i| *i < 16)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub mode: ThemeMode,
    #[serde(default)]
    pub group: ThemeGroup,
    pub palette: ThemePalette,
    #[serde(default)]
    pub overrides: BTreeMap<String, String>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub path: Option<String>,
}

impl Theme {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.palette.problems();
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

    pub fn tokens(&self) -> Tokens {
        derive(&self.palette)
    }

    pub fn css_vars(&self) -> Vec<(String, String)> {
        self.tokens()
            .vars()
            .into_iter()
            .map(|(name, value)| (format!("--{name}"), value))
            .chain(
                self.overrides
                    .iter()
                    .map(|(token, value)| (format!("--{token}"), value.clone())),
            )
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Role {
    pub key: &'static str,
    pub cell: u8,
    pub solid: String,
    pub tint: String,
    pub ink: String,
    pub on: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub ground: String,
    pub surface: String,
    pub raised: String,
    pub border: String,
    pub ink: String,
    pub muted: String,
    pub accent: String,
    pub accent_text: String,
    pub on_accent: String,
    pub edge_uses: String,
    pub roles: Vec<Role>,
}

impl Tokens {
    pub fn role(&self, key: &str) -> Option<&Role> {
        self.roles.iter().find(|role| role.key == key)
    }

    pub fn vars(&self) -> Vec<(&'static str, String)> {
        let role = |key: &str| self.role(key).cloned().expect("every role is derived");
        let (agent, plan, tool, subagent) =
            (role("agent"), role("plan"), role("tool"), role("subagent"));
        let (ready, missing, failed) = (role("ready"), role("missing"), role("failed"));
        vec![
            ("ground", self.ground.clone()),
            ("surface", self.surface.clone()),
            ("raised", self.raised.clone()),
            ("border", self.border.clone()),
            ("ink", self.ink.clone()),
            ("muted", self.muted.clone()),
            ("accent", self.accent.clone()),
            ("accent-text", self.accent_text.clone()),
            ("on-accent", self.on_accent.clone()),
            ("agent", agent.solid),
            ("agent-ink", agent.ink),
            ("plan", plan.solid),
            ("plan-ink", plan.ink),
            ("tool", tool.solid),
            ("tool-ink", tool.ink),
            ("subagent", subagent.solid),
            ("subagent-ink", subagent.ink),
            ("decide", role("decide").solid),
            ("image", role("image").solid),
            ("ready-fg", ready.ink.clone()),
            ("code-string", ready.ink),
            ("missing-fg", missing.ink),
            ("failed-fg", failed.ink.clone()),
            ("danger", failed.ink),
            ("testing-fg", self.accent_text.clone()),
            ("edge-uses", self.edge_uses.clone()),
        ]
    }
}

const STATUSES: [(&str, [u8; 3]); 3] = [
    ("ready", [0, 5, 0]),
    ("missing", [5, 5, 0]),
    ("failed", [5, 0, 0]),
];
const ROLES: [(&str, [u8; 3]); 6] = [
    ("agent", [5, 0, 5]),
    ("plan", [0, 5, 5]),
    ("tool", [5, 0, 3]),
    ("subagent", [5, 2, 0]),
    ("decide", [0, 0, 5]),
    ("image", [2, 0, 5]),
];
const TEXT: f64 = 4.6;
const SHAPE: f64 = 3.0;
const DISTINCT: f64 = 20.0;

fn ring() -> Vec<[u8; 3]> {
    let corners = [
        [5, 0, 0],
        [5, 5, 0],
        [0, 5, 0],
        [0, 5, 5],
        [0, 0, 5],
        [5, 0, 5],
    ];
    let mut out = Vec::with_capacity(30);
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        for k in 0..5 {
            out.push([0, 1, 2].map(|c| {
                let (a, b) = (f64::from(a[c]), f64::from(b[c]));
                (a + (b - a) * f64::from(k) / 5.0).round() as u8
            }));
        }
    }
    out
}

pub fn cube_index(cell: [u8; 3]) -> u8 {
    16 + 36 * cell[0] + 6 * cell[1] + cell[2]
}

pub struct Cube {
    corners: [[f64; 3]; 8],
}

impl Cube {
    pub fn new(background: Rgb, foreground: Rgb, hues: [Rgb; 6]) -> Self {
        let lab = colour::to_lab;
        Cube {
            corners: [
                lab(background),
                lab(hues[0]),
                lab(hues[1]),
                lab(hues[2]),
                lab(hues[3]),
                lab(hues[4]),
                lab(hues[5]),
                lab(foreground),
            ],
        }
    }

    pub fn at(&self, cell: [u8; 3]) -> Rgb {
        let [k, red, green, yellow, blue, magenta, cyan, white] = self.corners;
        let [r, g, b] = cell.map(|c| f64::from(c) / 5.0);
        let c00 = lerp(k, red, r);
        let c10 = lerp(green, yellow, r);
        let c01 = lerp(blue, magenta, r);
        let c11 = lerp(cyan, white, r);
        colour::from_lab(lerp(lerp(c00, c10, g), lerp(c01, c11, g), b))
    }
}

fn lighten(start: Rgb, target: Rgb, ok: &impl Fn(Rgb) -> bool) -> Rgb {
    let from = colour::to_lab(start);
    let goal = colour::to_lab(target)[0];
    let mut out = start;
    let mut t: f64 = 0.0;
    while !ok(out) && t < 1.0 {
        t = (t + 0.04).min(1.0);
        out = colour::from_lab([from[0] + (goal - from[0]) * t, from[1], from[2]]);
    }
    out
}

fn blend(start: Rgb, target: Rgb, ok: &impl Fn(Rgb) -> bool) -> Rgb {
    let mut out = start;
    let mut t: f64 = 0.0;
    while !ok(out) && t < 1.0 {
        t = (t + 0.04).min(1.0);
        out = mix_lab(start, target, t);
    }
    out
}

fn reach(colour: Rgb, extreme: Rgb, ok: impl Fn(Rgb) -> bool) -> Rgb {
    let near = lighten(colour, extreme, &ok);
    if ok(near) {
        near
    } else {
        blend(colour, extreme, &ok)
    }
}

fn fallback() -> Rgb {
    [0.5, 0.5, 0.5]
}

pub fn derive(palette: &ThemePalette) -> Tokens {
    let get = |value: &str| parse(value).unwrap_or_else(fallback);
    let (bg, fg) = (get(&palette.background), get(&palette.foreground));
    let ansi: Vec<Rgb> = (0..16)
        .map(|i| palette.palette.get(i).map_or_else(fallback, |c| get(c)))
        .collect();
    let light = luminance(bg) >= luminance(fg);
    let extreme = if light { [0.0; 3] } else { [1.0; 3] };
    let hues = [1, 2, 3, 4, 5, 6].map(|i| {
        if contrast(ansi[i], bg) < 3.0 && contrast(ansi[i + 8], bg) > contrast(ansi[i], bg) {
            ansi[i + 8]
        } else {
            ansi[i]
        }
    });
    let cube = Cube::new(bg, fg, hues);
    let (ground, surface, raised, border, tint) = if light {
        (
            mix_lab(bg, fg, 0.045),
            bg,
            mix_lab(bg, fg, 0.09),
            mix_lab(bg, fg, 0.12),
            0.11,
        )
    } else {
        (
            bg,
            mix_lab(bg, fg, 0.055),
            mix_lab(bg, fg, 0.10),
            mix_lab(bg, fg, 0.17),
            0.20,
        )
    };
    let muted = reach(mix_lab(fg, bg, 0.42), extreme, |c| {
        contrast(c, surface).min(contrast(c, ground)) >= TEXT
    });
    let cursor = get(&palette.cursor);
    let accent_source = if chroma(cursor) >= 25.0 && delta_e(cursor, fg) > 12.0 {
        cursor
    } else {
        hues[3]
    };
    let accent = reach(accent_source, extreme, |c| contrast(c, surface) >= SHAPE);
    let accent_tint = mix_srgb(surface, accent, tint);
    let accent_text = reach(accent, extreme, |c| {
        contrast(c, surface) >= TEXT && contrast(c, accent_tint) >= TEXT
    });
    let best_on = |under: Rgb| {
        let candidates = [[1.0; 3], bg, fg, [0.0; 3]];
        candidates
            .into_iter()
            .find(|c| contrast(*c, under) >= 4.5)
            .unwrap_or_else(|| {
                candidates
                    .into_iter()
                    .max_by(|a, b| contrast(*a, under).total_cmp(&contrast(*b, under)))
                    .unwrap_or(fg)
            })
    };
    let on_accent = best_on(accent);
    let ring = ring();
    let mut chosen: Vec<Rgb> = Vec::new();
    let mut roles = Vec::new();
    for (key, cell) in STATUSES.into_iter().chain(ROLES) {
        let start = ring.iter().position(|c| *c == cell).unwrap_or(0) as i32;
        let mut best: Option<(f64, [u8; 3])> = None;
        for step in -4i32..=4 {
            let candidate = ring[(start + step).rem_euclid(ring.len() as i32) as usize];
            let raw = cube.at(candidate);
            let near = chosen.iter().map(|o| delta_e(raw, *o)).fold(99.0, f64::min);
            let score = if step == 0 && near >= DISTINCT {
                f64::INFINITY
            } else {
                near - 1.5 * f64::from(step.abs())
            };
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, candidate));
            }
        }
        let cell = best.map_or(cell, |(_, c)| c);
        let raw = cube.at(cell);
        chosen.push(raw);
        let solid = reach(raw, extreme, |c| contrast(c, surface) >= SHAPE);
        let is_status = STATUSES.iter().any(|(k, _)| *k == key);
        let ink = if is_status {
            reach(solid, extreme, |c| {
                contrast(c, mix_srgb(surface, c, tint)) >= TEXT
            })
        } else {
            let tinted = mix_srgb(surface, solid, tint);
            reach(solid, extreme, |c| contrast(c, tinted) >= TEXT)
        };
        let tinted = mix_srgb(surface, if is_status { ink } else { solid }, tint);
        roles.push(Role {
            key,
            cell: cube_index(cell),
            solid: hex(solid),
            tint: hex(tinted),
            ink: hex(ink),
            on: hex(best_on(solid)),
        });
    }
    Tokens {
        ground: hex(ground),
        surface: hex(surface),
        raised: hex(raised),
        border: hex(border),
        ink: hex(fg),
        muted: hex(muted),
        accent: hex(accent),
        accent_text: hex(accent_text),
        on_accent: hex(on_accent),
        edge_uses: hex(mix_lab(border, muted, 0.5)),
        roles,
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
    (channels.len() == 3).then(|| hex([channels[0], channels[1], channels[2]]))
}

fn is_token_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn builtin_themes() -> Vec<Theme> {
    BUILTINS
        .iter()
        .map(|b| Theme {
            id: b.id.to_string(),
            name: b.name.to_string(),
            mode: b.mode,
            group: b.group,
            palette: ThemePalette {
                background: b.background.to_string(),
                foreground: b.foreground.to_string(),
                cursor: b.cursor.to_string(),
                cursor_text: b.cursor_text.to_string(),
                selection_background: b.selection_background.to_string(),
                selection_foreground: b.selection_foreground.to_string(),
                palette: b.ansi.iter().map(|c| (*c).to_string()).collect(),
            },
            overrides: BTreeMap::new(),
            builtin: true,
            path: None,
        })
        .collect()
}

pub fn is_builtin_theme(id: &str) -> bool {
    BUILTINS.iter().any(|b| b.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(id: &str) -> Theme {
        builtin_themes().into_iter().find(|t| t.id == id).unwrap()
    }

    #[test]
    fn forty_builtins_valid_with_defaults_first_and_modes_matching_their_palettes() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 40);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let first = themes.iter().find(|t| t.mode == mode).unwrap();
            assert_eq!(first.id, mode.default_theme());
        }
        for theme in &themes {
            assert!(
                theme.problems().is_empty(),
                "{}: {:?}",
                theme.id,
                theme.problems()
            );
            assert_eq!(theme.palette.mode(), theme.mode, "{}", theme.id);
        }
    }

    #[test]
    fn every_builtin_meets_text_contrast_on_its_own_surfaces() {
        for theme in builtin_themes() {
            let t = theme.tokens();
            let c = |a: &str, b: &str| contrast(parse(a).unwrap(), parse(b).unwrap());
            assert!(c(&t.muted, &t.surface) >= 4.5, "{} muted", theme.id);
            assert!(
                c(&t.accent_text, &t.surface) >= 4.5,
                "{} accent text",
                theme.id
            );
            for role in &t.roles {
                assert!(
                    c(&role.ink, &role.tint) >= 4.5,
                    "{} {} ink on tint",
                    theme.id,
                    role.key
                );
                assert!(
                    c(&role.solid, &t.surface) >= 2.95,
                    "{} {} solid",
                    theme.id,
                    role.key
                );
            }
        }
    }

    #[test]
    fn cube_corners_are_the_theme_colours_and_cells_match_xterm_numbering() {
        let theme = find("github-light");
        let p = &theme.palette;
        let get = |s: &str| parse(s).unwrap();
        let hues = [1, 2, 3, 4, 5, 6].map(|i| get(&p.palette[i]));
        let cube = Cube::new(get(&p.background), get(&p.foreground), hues);
        assert_eq!(hex(cube.at([0, 0, 0])), p.background);
        assert_eq!(hex(cube.at([5, 5, 5])), p.foreground);
        assert_eq!(hex(cube.at([5, 0, 5])), p.palette[5]);
        assert_eq!(cube_index([5, 2, 0]), 208);
        assert_eq!(cube_index([5, 0, 5]), 201);
    }

    #[test]
    fn roles_follow_the_theme() {
        let agent = |id: &str| find(id).tokens().role("agent").unwrap().solid.clone();
        assert_ne!(agent("dracula"), agent("gruvbox-dark"));
        assert_ne!(agent("github-light"), agent("catppuccin-latte"));
    }

    #[test]
    fn problems_name_bad_colours_and_override_tokens() {
        let mut theme = find("github-light");
        theme.palette.foreground = "red".into();
        theme.palette.palette.pop();
        theme.overrides.insert("agent".into(), "#12345".into());
        theme.overrides.insert("Bad Name".into(), "#123456".into());
        let problems = theme.problems();
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(problems[0].starts_with("foreground"));
    }

    #[test]
    fn palette_slots_read_and_write_by_name() {
        let mut palette = find("dracula").palette;
        palette.set(&ansi_name(5), "#000001".into());
        palette.set("cursor-color", "#000002".into());
        assert_eq!(palette.get("palette-5"), Some("#000001"));
        assert_eq!(palette.cursor, "#000002");
        assert_eq!(palette.get("palette-16"), None);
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
    fn css_vars_carry_the_derived_tokens_then_the_overrides() {
        let mut theme = find("github-light");
        theme.overrides.insert("agent".into(), "#000000".into());
        let vars = theme.css_vars();
        assert_eq!(vars[0].0, "--ground");
        assert_eq!(
            vars.last().unwrap(),
            &("--agent".to_string(), "#000000".to_string())
        );
        assert!(vars.iter().any(|(n, _)| n == "--plan-ink"));
    }
}
