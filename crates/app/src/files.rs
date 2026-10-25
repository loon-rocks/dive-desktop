use crate::shell::Shell;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use dive_core::files::BlobRef;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tauri::State;

const MAX_INLINE_BYTES: usize = 25_000_000;

const LONG_EDGE: u32 = 1568;

const MAX_ATTACH_BYTES: usize = 40_000_000;

#[derive(Debug)]
struct Prepared {
    bytes: Vec<u8>,
    mime: &'static str,
    width: u32,
    height: u32,
}

fn prepare(bytes: Vec<u8>) -> Result<Prepared, String> {
    use image::{GenericImageView, ImageFormat};
    if bytes.len() > MAX_ATTACH_BYTES {
        return Err(format!(
            "This image is {} MB. Attach one under 40 MB.",
            bytes.len() / 1_000_000
        ));
    }
    let unsupported = "This isn't an image Dive can attach. Use a PNG, JPEG, GIF or WebP.";
    let format = image::guess_format(&bytes).map_err(|_| unsupported.to_string())?;
    let mime = match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Gif => "image/gif",
        ImageFormat::WebP => "image/webp",
        _ => return Err(unsupported.to_string()),
    };
    let decoded = image::load_from_memory_with_format(&bytes, format)
        .map_err(|error| format!("Couldn't read this image: {error}"))?;
    let (width, height) = decoded.dimensions();
    if width.max(height) <= LONG_EDGE {
        return Ok(Prepared {
            bytes,
            mime,
            width,
            height,
        });
    }
    let scaled = decoded.resize(LONG_EDGE, LONG_EDGE, image::imageops::FilterType::Lanczos3);
    let mut out = std::io::Cursor::new(Vec::new());
    let mime = if format == ImageFormat::Jpeg {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
            .encode_image(&scaled.to_rgb8())
            .map_err(|error| format!("Couldn't scale this image: {error}"))?;
        "image/jpeg"
    } else {
        scaled
            .write_to(&mut out, ImageFormat::Png)
            .map_err(|error| format!("Couldn't scale this image: {error}"))?;
        "image/png"
    };
    Ok(Prepared {
        bytes: out.into_inner(),
        mime,
        width: scaled.width(),
        height: scaled.height(),
    })
}

#[tauri::command]
pub async fn attach_image(
    shell: State<'_, Shell>,
    name: String,
    data: String,
) -> Result<loon_dive_ipc::AttachedImage, String> {
    let bytes = STANDARD
        .decode(data.as_bytes())
        .map_err(|error| format!("Couldn't read this image: {error}"))?;
    let prepared = tokio::task::spawn_blocking(move || prepare(bytes))
        .await
        .map_err(|error| error.to_string())??;
    let runtime = crate::open_runtime(&shell).await?;
    let stored = runtime
        .files()
        .put(prepared.bytes, prepared.mime)
        .await
        .map_err(|error| error.to_string())?;
    Ok(loon_dive_ipc::AttachedImage {
        blob: stored.blob.to_string(),
        name,
        width: prepared.width,
        height: prepared.height,
        bytes: stored.bytes,
    })
}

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

    fn encoded(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn large_images_are_scaled_to_the_long_edge_and_small_ones_kept_as_they_are() {
        let big = prepare(encoded(3136, 1000, image::ImageFormat::Png)).unwrap();
        assert_eq!((big.width, big.height, big.mime), (1568, 500, "image/png"));
        let photo = prepare(encoded(2000, 4000, image::ImageFormat::Jpeg)).unwrap();
        assert_eq!(
            (photo.width, photo.height, photo.mime),
            (784, 1568, "image/jpeg")
        );
        let small_bytes = encoded(640, 480, image::ImageFormat::Png);
        let small = prepare(small_bytes.clone()).unwrap();
        assert_eq!(small.bytes, small_bytes);
        assert_eq!((small.width, small.height), (640, 480));
    }

    #[test]
    fn only_png_jpeg_gif_and_webp_attach() {
        let err = prepare(b"%PDF-1.7 not an image".to_vec()).unwrap_err();
        assert!(err.contains("PNG, JPEG, GIF or WebP"), "{err}");
        let mut bmp = b"BM".to_vec();
        bmp.extend([0; 60]);
        assert!(prepare(bmp).unwrap_err().contains("PNG, JPEG, GIF or WebP"));
    }

    #[test]
    fn images_copy_as_pictures_and_other_files_as_files() {
        assert_eq!(clipboard_class("png"), Some("PNGf"));
        assert_eq!(clipboard_class("jpg"), Some("JPEG"));
        assert_eq!(clipboard_class("webp"), None);
        assert!(parse("blob:sha256-nope.png").is_err());
    }
}
