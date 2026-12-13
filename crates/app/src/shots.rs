use loon_dive_ipc::{ShotScript, ShotTheme};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Emitter, LogicalSize, Manager, State};

pub const SCRIPT_VAR: &str = "LOON_DIVE_SHOTS";
pub const OUT_VAR: &str = "LOON_DIVE_SHOTS_OUT";

pub const REQUEST_EVENT: &str = "shots-request";
const POLL: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Shots {
    pub script: Option<ShotScript>,
    pub out: PathBuf,
    pub live: bool,
    restore: Mutex<Option<LogicalSize<f64>>>,
}

pub fn load(path: &Path) -> Result<ShotScript, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("reading {}: {error}", path.display()))?;
    parse(&text).map_err(|problem| format!("{}: {problem}", path.display()))
}

pub fn parse(text: &str) -> Result<ShotScript, String> {
    let mut script: ShotScript = toml::from_str(text).map_err(|error| error.to_string())?;
    script.workspace = script.workspace.map(|root| {
        dive_config::expand_tilde(Path::new(&root))
            .display()
            .to_string()
    });
    let problems = script.problems();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    if script.shots.is_empty() {
        return Err("no [[shot]] entries".to_string());
    }
    Ok(script)
}

pub fn live_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    crate::screenshot::folder(app).map(|folder| folder.join("live"))
}

pub fn live(app: &tauri::AppHandle) -> Result<Shots, String> {
    let out = live_folder(app)?;
    std::fs::create_dir_all(&out)
        .map_err(|error| format!("creating {}: {error}", out.display()))?;
    Ok(Shots {
        out,
        live: true,
        ..Shots::default()
    })
}

pub fn clear(out: &Path) {
    let Ok(entries) = std::fs::read_dir(out) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let stale = path.extension().is_some_and(|ext| ext == "png")
            || path.file_name().is_some_and(|name| name == "done");
        if stale {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn finish(out: &Path, failures: &[String]) {
    let mut text = failures.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let _ = std::fs::write(out.join("done"), text);
}

pub fn watch_requests(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(request) = crate::screenshot::folder(&app).map(|folder| folder.join("request.toml"))
        else {
            return;
        };
        loop {
            tokio::time::sleep(POLL).await;
            let Ok(text) = std::fs::read_to_string(&request) else {
                continue;
            };
            let _ = std::fs::remove_file(&request);
            let shots = app.state::<Shots>();
            clear(&shots.out);
            let script = match parse(&text) {
                Ok(script) => ShotScript {
                    start_ms: 0,
                    workspace: None,
                    ..script
                },
                Err(problem) => {
                    finish(&shots.out, &[format!("request.toml: {problem}")]);
                    continue;
                }
            };
            if let Some(window) = app.get_webview_window("main") {
                let size = window
                    .inner_size()
                    .ok()
                    .zip(window.scale_factor().ok())
                    .map(|(size, scale)| size.to_logical::<f64>(scale));
                *shots.restore.lock().unwrap() = size;
            }
            let _ = app.emit(REQUEST_EVENT, &script);
        }
    });
}

pub fn from_env() -> Result<Shots, String> {
    if !cfg!(debug_assertions) {
        return Ok(Shots::default());
    }
    let Some(path) = std::env::var_os(SCRIPT_VAR) else {
        return Ok(Shots::default());
    };
    let script = load(Path::new(&path))?.with_defaults();
    let out = std::env::var_os(OUT_VAR)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("shots"));
    std::fs::create_dir_all(&out)
        .map_err(|error| format!("creating {}: {error}", out.display()))?;
    Ok(Shots {
        script: Some(script),
        out,
        ..Shots::default()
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
    width: Option<u32>,
    height: Option<u32>,
    theme: Option<ShotTheme>,
) -> Result<(), String> {
    if width.is_some() || height.is_some() {
        let current = window
            .inner_size()
            .map_err(|error| error.to_string())?
            .to_logical::<u32>(window.scale_factor().map_err(|error| error.to_string())?);
        window
            .set_size(LogicalSize::new(
                width.unwrap_or(current.width),
                height.unwrap_or(current.height),
            ))
            .map_err(|error| error.to_string())?;
    }
    if let Some(theme) = theme {
        let native = match theme {
            ShotTheme::Light => tauri::Theme::Light,
            ShotTheme::Dark => tauri::Theme::Dark,
        };
        window
            .set_theme(Some(native))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn shot_capture(
    window: tauri::WebviewWindow,
    shots: State<'_, Shots>,
    file: String,
) -> Result<String, String> {
    let path = shots.out.join(&file);
    if std::env::var_os("LOON_DIVE_SHOTS_NATIVE").is_some() {
        crate::snapshot::window_png(&window, &path)?;
    } else {
        let png = crate::snapshot::png(&window).await?;
        std::fs::write(&path, png)
            .map_err(|error| format!("writing {}: {error}", path.display()))?;
    }
    println!("shot {}", path.display());
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn shot_done(app: tauri::AppHandle, failures: Vec<String>) {
    for failure in &failures {
        eprintln!("shot failed: {failure}");
    }
    let shots = app.state::<Shots>();
    if !shots.live {
        println!("shots written to {}", shots.out.display());
        app.exit(if failures.is_empty() { 0 } else { 1 });
        return;
    }
    if let (Some(size), Some(window)) = (
        shots.restore.lock().unwrap().take(),
        app.get_webview_window("main"),
    ) {
        let _ = window.set_size(size);
    }
    finish(&shots.out, &failures);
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
        assert_eq!(script.themes, Some(vec![ShotTheme::Dark]));
        assert_eq!(script.workspace, None);
    }

    #[test]
    fn a_workspace_with_a_tilde_resolves_to_the_home_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(
            dir.path(),
            "workspace = \"~/.config/dive\"\n[[shot]]\nname = \"a\"\nsection = \"chats\"\n",
        );
        let workspace = load(&path).unwrap().workspace.unwrap();
        assert!(!workspace.starts_with('~'), "{workspace}");
        assert!(workspace.ends_with(".config/dive"), "{workspace}");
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
    fn clearing_removes_old_shots_and_the_done_marker_only() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.png", "done", "keep.txt"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        clear(dir.path());
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["keep.txt"]);
    }

    #[test]
    fn the_done_marker_lists_failures_and_is_empty_on_success() {
        let dir = tempfile::tempdir().unwrap();
        finish(dir.path(), &[]);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("done")).unwrap(),
            ""
        );
        finish(dir.path(), &["a.png: no image".to_string()]);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("done")).unwrap(),
            "a.png: no image\n"
        );
    }

    #[test]
    fn a_bare_request_parses_without_a_section_or_size() {
        let script = parse("[[shot]]\nname = \"now\"\n").unwrap();
        assert_eq!(script.shots[0].section, None);
        assert_eq!(script.width, None);
    }

    #[test]
    fn the_deadline_covers_every_frame() {
        let script = ShotScript::with_defaults(
            toml::from_str(
                "start_ms = 1000\nsettle_ms = 0\n[[shot]]\nname = \"a\"\nsection = \"chats\"\n",
            )
            .unwrap(),
        );
        assert_eq!(
            deadline(&script),
            Duration::from_millis(1_000 + 2 * 5_000 + 60_000)
        );
    }
}
