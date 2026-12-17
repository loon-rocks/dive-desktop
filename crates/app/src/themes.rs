use loon_dive_ipc::{builtin_themes, is_builtin_theme, Theme, ThemeGroup, ThemePalette};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::{Emitter, State};

pub const CHANGED: &str = "themes-changed";
const FOLDER: &str = "themes";
const POLL: Duration = Duration::from_secs(1);

#[derive(Serialize, Deserialize)]
struct ThemeFile {
    name: String,
    #[serde(flatten)]
    palette: ThemePalette,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    overrides: BTreeMap<String, String>,
}

pub fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join(FOLDER)
}

fn custom(path: &Path) -> Option<Theme> {
    let id = path.file_stem()?.to_str()?.to_string();
    if path.extension()? != "toml" || is_builtin_theme(&id) || slug(&id) != id {
        return None;
    }
    let file: ThemeFile = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let theme = Theme {
        id,
        name: file.name,
        mode: file.palette.mode(),
        group: ThemeGroup::Custom,
        palette: file.palette,
        overrides: file.overrides,
        builtin: false,
        path: Some(path.display().to_string()),
    };
    theme.problems().is_empty().then_some(theme)
}

pub fn load(dir: &Path) -> Vec<Theme> {
    let mut customs: Vec<Theme> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| custom(&entry.path()))
        .collect();
    customs.sort_by_key(|theme| theme.name.to_lowercase());
    builtin_themes().into_iter().chain(customs).collect()
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "theme".to_string()
    } else {
        out
    }
}

fn fresh_id(dir: &Path, name: &str) -> String {
    let base = slug(name);
    (1..)
        .map(|n| match n {
            1 => base.clone(),
            n => format!("{base}-{n}"),
        })
        .find(|id| !is_builtin_theme(id) && !dir.join(format!("{id}.toml")).exists())
        .unwrap_or(base)
}

pub fn save(dir: &Path, theme: Theme) -> Result<Theme, String> {
    let problems = theme.problems();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    let id = if theme.id.is_empty() || is_builtin_theme(&theme.id) || slug(&theme.id) != theme.id {
        fresh_id(dir, &theme.name)
    } else {
        theme.id.clone()
    };
    let file = ThemeFile {
        name: theme.name.trim().to_string(),
        palette: theme.palette,
        overrides: theme.overrides,
    };
    let text = toml::to_string_pretty(&file).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(dir).map_err(|error| format!("creating {}: {error}", dir.display()))?;
    let path = dir.join(format!("{id}.toml"));
    let staged = path.with_extension("toml.tmp");
    std::fs::write(&staged, text)
        .and_then(|()| std::fs::rename(&staged, &path))
        .map_err(|error| format!("writing {}: {error}", path.display()))?;
    custom(&path).ok_or_else(|| format!("{} didn't read back", path.display()))
}

pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    if is_builtin_theme(id) || slug(id) != id {
        return Err(format!("{id:?} isn't a custom theme"));
    }
    let path = dir.join(format!("{id}.toml"));
    std::fs::remove_file(&path).map_err(|error| format!("removing {}: {error}", path.display()))
}

fn signature(dir: &Path) -> Vec<(PathBuf, Option<SystemTime>, u64)> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "toml"))
        .map(|entry| {
            let meta = entry.metadata().ok();
            (
                entry.path(),
                meta.as_ref().and_then(|m| m.modified().ok()),
                meta.map_or(0, |m| m.len()),
            )
        })
        .collect();
    entries.sort();
    entries
}

pub fn watch(app: tauri::AppHandle, dir: PathBuf) {
    std::thread::spawn(move || {
        let mut seen = signature(&dir);
        loop {
            std::thread::sleep(POLL);
            let now = signature(&dir);
            if now != seen {
                seen = now;
                let _ = app.emit(CHANGED, ());
            }
        }
    });
}

#[tauri::command]
pub fn themes(state: State<'_, crate::AppSettings>) -> Vec<Theme> {
    load(&folder(&state.data_dir))
}

#[tauri::command]
pub fn save_theme(state: State<'_, crate::AppSettings>, theme: Theme) -> Result<Theme, String> {
    save(&folder(&state.data_dir), theme)
}

#[tauri::command]
pub fn delete_theme(state: State<'_, crate::AppSettings>, id: String) -> Result<(), String> {
    delete(&folder(&state.data_dir), &id)
}

#[tauri::command]
pub fn reveal_theme(state: State<'_, crate::AppSettings>, id: String) -> Result<(), String> {
    let dir = folder(&state.data_dir);
    let path = dir.join(format!("{id}.toml"));
    if slug(&id) != id || !path.exists() {
        return Err(format!("{id:?} isn't a custom theme"));
    }
    std::process::Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("revealing {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy_of(id: &str, name: &str) -> Theme {
        let mut theme = builtin_themes().into_iter().find(|t| t.id == id).unwrap();
        theme.name = name.to_string();
        theme
    }

    #[test]
    fn a_copy_of_a_builtin_gets_its_own_file_and_loads_after_the_builtins() {
        let dir = tempfile::tempdir().unwrap();
        let mut theme = copy_of("github-dark-dimmed", "My Dimmed!");
        theme.overrides.insert("agent".into(), "#112233".into());
        let saved = save(dir.path(), theme).unwrap();
        assert_eq!(saved.id, "my-dimmed");
        assert!(!saved.builtin);
        let text = std::fs::read_to_string(dir.path().join("my-dimmed.toml")).unwrap();
        assert!(text.contains("background = \"#212830\""), "{text}");
        assert!(text.contains("cursor-color = "), "{text}");
        assert!(text.contains("[overrides]"), "{text}");
        let all = load(dir.path());
        assert_eq!(all.len(), 41);
        assert_eq!(all.last().unwrap().mode, loon_dive_ipc::ThemeMode::Dark);
        assert_eq!(all.last().unwrap().group, ThemeGroup::Custom);
        assert_eq!(all.last().unwrap().overrides["agent"], "#112233");
    }

    #[test]
    fn names_that_clash_get_a_number_and_builtin_ids_are_never_taken() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            save(dir.path(), copy_of("github-light", "GitHub Light"))
                .unwrap()
                .id,
            "github-light-2"
        );
        assert_eq!(
            save(dir.path(), copy_of("github-light", "GitHub Light"))
                .unwrap()
                .id,
            "github-light-3"
        );
        let mut again = load(dir.path())
            .into_iter()
            .find(|t| t.id == "github-light-3")
            .unwrap();
        again.name = "Renamed".into();
        assert_eq!(save(dir.path(), again).unwrap().id, "github-light-3");
    }

    #[test]
    fn bad_colours_are_refused_and_bad_files_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let mut theme = copy_of("github-light", "Broken");
        theme.palette.background = "beige".into();
        assert!(save(dir.path(), theme).unwrap_err().contains("background"));
        std::fs::write(dir.path().join("junk.toml"), "name = 3").unwrap();
        std::fs::write(dir.path().join("github-light.toml"), "name = \"x\"").unwrap();
        assert_eq!(load(dir.path()).len(), 40);
    }

    #[test]
    fn a_hand_written_file_with_ghostty_names_loads_and_takes_its_mode_from_the_colours() {
        let dir = tempfile::tempdir().unwrap();
        let palette = (0..16)
            .map(|i| format!("\"#{:02x}{:02x}{:02x}\"", 40 + i * 10, 80, 200 - i * 5))
            .collect::<Vec<_>>()
            .join(", ");
        let text = format!(
            "name = \"Night\"\nbackground = \"#101010\"\nforeground = \"#f0f0f0\"\ncursor-color = \"#ff8800\"\ncursor-text = \"#101010\"\nselection-background = \"#333333\"\nselection-foreground = \"#f0f0f0\"\npalette = [{palette}]\n"
        );
        std::fs::write(dir.path().join("night.toml"), text).unwrap();
        let night = load(dir.path())
            .into_iter()
            .find(|t| t.id == "night")
            .unwrap();
        assert_eq!(night.mode, loon_dive_ipc::ThemeMode::Dark);
        assert_eq!(night.palette.cursor, "#ff8800");
    }

    #[test]
    fn builtins_cannot_be_deleted() {
        let dir = tempfile::tempdir().unwrap();
        assert!(delete(dir.path(), "github-light").is_err());
        let saved = save(dir.path(), copy_of("nord", "Fog")).unwrap();
        delete(dir.path(), &saved.id).unwrap();
        assert_eq!(load(dir.path()).len(), 40);
    }
}
