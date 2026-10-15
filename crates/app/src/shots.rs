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
    let png = snapshot(&window)?
        .await
        .map_err(|_| "the snapshot never finished".to_string())??;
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

type Png = tokio::sync::oneshot::Receiver<Result<Vec<u8>, String>>;

#[cfg(target_os = "macos")]
fn snapshot(window: &tauri::WebviewWindow) -> Result<Png, String> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::NSError;
    use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
    use std::sync::Mutex;

    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = Mutex::new(Some(tx));
    window
        .with_webview(move |webview| {
            let view = unsafe { &*webview.inner().cast::<WKWebView>() };
            let bounds = view.bounds();
            let inset = view.safeAreaInsets().top;
            let marker = MainThreadMarker::new().expect("with_webview runs on the main thread");
            let visible = unsafe { WKSnapshotConfiguration::new(marker) };
            unsafe {
                visible.setRect(CGRect::new(
                    CGPoint::new(0.0, 0.0),
                    CGSize::new(bounds.size.width, bounds.size.height - inset),
                ))
            };
            let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                let result = match unsafe { image.as_ref() } {
                    Some(image) => encode(image),
                    None => Err(unsafe { error.as_ref() }
                        .map(|error| error.localizedDescription().to_string())
                        .unwrap_or_else(|| "WebKit returned no image".to_string())),
                };
                if let Some(tx) = tx.lock().unwrap().take() {
                    let _ = tx.send(result);
                }
            });
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(&visible), &done) };
        })
        .map_err(|error| error.to_string())?;
    Ok(rx)
}

#[cfg(target_os = "macos")]
fn encode(image: &objc2_app_kit::NSImage) -> Result<Vec<u8>, String> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;

    let tiff = image
        .TIFFRepresentation()
        .ok_or("the snapshot has no bitmap")?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("the snapshot has no bitmap")?;
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("PNG encoding failed")?;
    Ok(png.to_vec())
}

#[cfg(not(target_os = "macos"))]
fn snapshot(_: &tauri::WebviewWindow) -> Result<Png, String> {
    Err("screenshots need macOS".to_string())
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
