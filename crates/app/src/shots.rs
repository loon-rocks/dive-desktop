use loon_dive_ipc::{ShotScript, ShotTheme};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{LogicalSize, Manager, State};

pub const SCRIPT_VAR: &str = "LOON_DIVE_SHOTS";
pub const OUT_VAR: &str = "LOON_DIVE_SHOTS_OUT";

#[derive(Default)]
pub struct Shots {
    pub script: Option<ShotScript>,
    pub out: PathBuf,
}

pub fn load(path: &Path) -> Result<ShotScript, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("reading {}: {error}", path.display()))?;
    let mut script: ShotScript =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    script.workspace = script.workspace.map(|root| {
        graph_config::expand_tilde(Path::new(&root))
            .display()
            .to_string()
    });
    let problems = script.problems();
    if !problems.is_empty() {
        return Err(format!("{}: {}", path.display(), problems.join("; ")));
    }
    if script.shots.is_empty() {
        return Err(format!("{} has no [[shot]] entries", path.display()));
    }
    Ok(script)
}

pub fn from_env() -> Result<Shots, String> {
    if !cfg!(debug_assertions) {
        return Ok(Shots::default());
    }
    let Some(path) = std::env::var_os(SCRIPT_VAR) else {
        return Ok(Shots::default());
    };
    let script = load(Path::new(&path))?;
    let out = std::env::var_os(OUT_VAR)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("shots"));
    std::fs::create_dir_all(&out)
        .map_err(|error| format!("creating {}: {error}", out.display()))?;
    Ok(Shots {
        script: Some(script),
        out,
    })
}

pub fn deadline(script: &ShotScript) -> Duration {
    let frames: u64 = script
        .shots
        .iter()
        .flat_map(|shot| script.frames(shot))
        .map(|frame| u64::from(frame.pages) * (u64::from(frame.settle_ms) + 5_000))
        .sum();
    Duration::from_millis(u64::from(script.start_ms) + frames + 60_000)
}

pub fn watch(app: tauri::AppHandle, limit: Duration) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(limit).await;
        eprintln!("shots: gave up after {}s", limit.as_secs());
        app.exit(1);
    });
}

#[tauri::command]
pub fn shot_script(shots: State<'_, Shots>) -> Option<ShotScript> {
    shots.script.clone()
}

#[tauri::command]
pub async fn shot_prepare(
    window: tauri::WebviewWindow,
    width: u32,
    height: u32,
    theme: ShotTheme,
) -> Result<(), String> {
    window
        .set_size(LogicalSize::new(width, height))
        .map_err(|error| error.to_string())?;
    let native = match theme {
        ShotTheme::Light => tauri::Theme::Light,
        ShotTheme::Dark => tauri::Theme::Dark,
    };
    window
        .set_theme(Some(native))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn shot_capture(
    window: tauri::WebviewWindow,
    shots: State<'_, Shots>,
    file: String,
) -> Result<String, String> {
    let png = crate::snapshot::png(&window).await?;
    let path = shots.out.join(&file);
    std::fs::write(&path, png).map_err(|error| format!("writing {}: {error}", path.display()))?;
    println!("shot {}", path.display());
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn shot_done(app: tauri::AppHandle, failures: Vec<String>) {
    for failure in &failures {
        eprintln!("shot failed: {failure}");
    }
    let shots = app.state::<Shots>();
    println!("shots written to {}", shots.out.display());
    app.exit(if failures.is_empty() { 0 } else { 1 });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join("shots.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_script_loads_from_toml() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "themes = [\"dark\"]\n\n[[shot]]\nname = \"agents\"\nsection = \"agents\"\nselect = \"chat\"\n",
        );
        let script = load(&path).unwrap();
        assert_eq!(script.shots[0].select.as_deref(), Some("chat"));
        assert_eq!(script.themes, [ShotTheme::Dark]);
        assert_eq!(script.workspace, None);
    }

    #[test]
    fn a_workspace_with_a_tilde_resolves_to_the_home_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "workspace = \"~/.config/graph\"\n[[shot]]\nname = \"a\"\nsection = \"chats\"\n",
        );
        let workspace = load(&path).unwrap().workspace.unwrap();
        assert!(!workspace.starts_with('~'), "{workspace}");
        assert!(workspace.ends_with(".config/graph"), "{workspace}");
    }

    #[test]
    fn an_empty_or_invalid_script_is_refused_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let empty = load(&write(dir.path(), "width = 900\n")).unwrap_err();
        assert!(empty.contains("no [[shot]]"), "{empty}");
        let bad = load(&write(
            dir.path(),
            "[[shot]]\nname = \"a\"\nsection = \"nowhere\"\n",
        ))
        .unwrap_err();
        assert!(bad.contains("nowhere"), "{bad}");
    }

    #[test]
    fn the_deadline_covers_every_frame() {
        let script: ShotScript = toml::from_str(
            "start_ms = 1000\nsettle_ms = 0\n[[shot]]\nname = \"a\"\nsection = \"chats\"\n",
        )
        .unwrap();
        assert_eq!(
            deadline(&script),
            Duration::from_millis(1_000 + 2 * 5_000 + 60_000)
        );
    }
}
