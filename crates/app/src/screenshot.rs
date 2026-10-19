use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("screenshots"))
        .map_err(|error| error.to_string())
}

pub fn plain_png_name(file: &str) -> bool {
    file.ends_with(".png")
        && Path::new(file).file_name().and_then(|name| name.to_str()) == Some(file)
        && !file.starts_with('.')
}

pub fn inside(folder: &Path, path: &Path) -> bool {
    path.parent() == Some(folder)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(plain_png_name)
}

#[tauri::command]
pub async fn take_screenshot(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    file: String,
) -> Result<String, String> {
    if !plain_png_name(&file) {
        return Err(format!("{file:?} isn't a plain .png file name"));
    }
    let folder = folder(&app)?;
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("creating {}: {error}", folder.display()))?;
    let png = crate::snapshot::png(&window).await?;
    let path = folder.join(&file);
    std::fs::write(&path, png).map_err(|error| format!("writing {}: {error}", path.display()))?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn reveal_screenshot(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !inside(&folder(&app)?, &path)
        && !crate::diagnostics::inside(&crate::diagnostics::folder(&app)?, &path)
    {
        return Err(format!(
            "{} isn't a Dive screenshot or snapshot",
            path.display()
        ));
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

    #[test]
    fn only_a_bare_png_name_is_accepted() {
        assert!(plain_png_name("Dive 2026-10-15 at 09.30.00.png"));
        assert!(!plain_png_name("../escape.png"));
        assert!(!plain_png_name("sub/shot.png"));
        assert!(!plain_png_name("shot.jpg"));
        assert!(!plain_png_name(".png"));
    }

    #[test]
    fn reveal_is_limited_to_the_screenshots_folder() {
        let folder = Path::new("/data/screenshots");
        assert!(inside(folder, &folder.join("a.png")));
        assert!(!inside(folder, Path::new("/data/a.png")));
        assert!(!inside(folder, &folder.join("nested/a.png")));
        assert!(!inside(folder, &folder.join("a.txt")));
    }
}
