use crate::shell::Shell;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use dive_core::files::BlobRef;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tauri::State;

const MAX_INLINE_BYTES: usize = 25_000_000;

fn parse(blob: &str) -> Result<BlobRef, String> {
    BlobRef::parse(blob).ok_or_else(|| format!("{blob} isn't a file reference"))
}

async fn local_path(shell: &Shell, blob: &str) -> Result<PathBuf, String> {
    let blob = parse(blob)?;
    let runtime = crate::open_runtime(shell).await?;
    runtime
        .files()
        .materialize(&blob)
        .await
        .map_err(|error| error.to_string())
}

pub fn data_url(mime: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_INLINE_BYTES {
        return Err(format!(
            "this file is {} MB, too large to show here; open it instead",
            bytes.len() / 1_000_000
        ));
    }
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

pub fn clipboard_class(extension: &str) -> Option<&'static str> {
    match extension {
        "png" => Some("PNGf"),
        "jpg" => Some("JPEG"),
        "gif" => Some("GIFf"),
        "tiff" => Some("TIFF"),
        _ => None,
    }
}

fn run(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("{what}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed"))
    }
}

#[tauri::command]
pub async fn file_data(shell: State<'_, Shell>, blob: String) -> Result<String, String> {
    let parsed = parse(&blob)?;
    let runtime = crate::open_runtime(&shell).await?;
    let bytes = runtime
        .files()
        .get(&parsed)
        .await
        .map_err(|error| error.to_string())?;
    data_url(parsed.mime(), &bytes)
}

#[tauri::command]
pub async fn open_file(shell: State<'_, Shell>, blob: String) -> Result<(), String> {
    let path = local_path(&shell, &blob).await?;
    run(
        Command::new("open").arg(&path),
        &format!("opening {}", path.display()),
    )
}

#[tauri::command]
pub async fn reveal_file(shell: State<'_, Shell>, blob: String) -> Result<(), String> {
    let path = local_path(&shell, &blob).await?;
    run(
        Command::new("open").arg("-R").arg(&path),
        &format!("revealing {}", path.display()),
    )
}

#[tauri::command]
pub async fn copy_file(shell: State<'_, Shell>, blob: String) -> Result<(), String> {
    let parsed = parse(&blob)?;
    let path = local_path(&shell, &blob).await?;
    let script = match clipboard_class(parsed.extension()) {
        Some(class) => format!(
            "set the clipboard to (read (POSIX file \"{}\") as «class {class}»)",
            path.display()
        ),
        None => format!("set the clipboard to (POSIX file \"{}\")", path.display()),
    };
    run(
        Command::new("osascript").arg("-e").arg(script),
        "copying the file",
    )
}

#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    let mut child = Command::new("pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("copying: {error}"))?;
    child
        .stdin
        .take()
        .ok_or_else(|| "copying: no input to pbcopy".to_string())?
        .write_all(text.as_bytes())
        .map_err(|error| format!("copying: {error}"))?;
    let status = child.wait().map_err(|error| format!("copying: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("copying failed".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_files_become_data_urls_and_large_ones_are_refused() {
        assert_eq!(
            data_url("image/png", b"png").unwrap(),
            "data:image/png;base64,cG5n"
        );
        let err = data_url("image/png", &vec![0; MAX_INLINE_BYTES + 1]).unwrap_err();
        assert!(err.contains("open it instead"), "{err}");
    }

    #[test]
    fn images_copy_as_pictures_and_other_files_as_files() {
        assert_eq!(clipboard_class("png"), Some("PNGf"));
        assert_eq!(clipboard_class("jpg"), Some("JPEG"));
        assert_eq!(clipboard_class("webp"), None);
        assert!(parse("blob:sha256-nope.png").is_err());
    }
}
