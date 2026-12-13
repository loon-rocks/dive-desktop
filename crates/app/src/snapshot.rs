type Png = tokio::sync::oneshot::Receiver<Result<Vec<u8>, String>>;

#[cfg(target_os = "macos")]
fn start(window: &tauri::WebviewWindow) -> Result<Png, String> {
    use block2::RcBlock;
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSError;
    use objc2_web_kit::WKWebView;
    use std::sync::Mutex;

    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = Mutex::new(Some(tx));
    window
        .with_webview(move |webview| {
            let view = unsafe { &*webview.inner().cast::<WKWebView>() };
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
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &done) };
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
fn start(_: &tauri::WebviewWindow) -> Result<Png, String> {
    Err("screenshots need macOS".to_string())
}

pub async fn png(window: &tauri::WebviewWindow) -> Result<Vec<u8>, String> {
    start(window)?
        .await
        .map_err(|_| "the snapshot never finished".to_string())?
}

#[cfg(target_os = "macos")]
pub fn window_png(window: &tauri::WebviewWindow, path: &std::path::Path) -> Result<(), String> {
    use objc2_app_kit::NSWindow;

    let ns_window = window.ns_window().map_err(|error| error.to_string())?;
    let number = unsafe { &*ns_window.cast::<NSWindow>() }.windowNumber();
    let status = std::process::Command::new("screencapture")
        .arg("-x")
        .arg("-o")
        .arg(format!("-l{number}"))
        .arg(path)
        .status()
        .map_err(|error| format!("running screencapture: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("screencapture failed with {status}"))
    }
}

#[cfg(not(target_os = "macos"))]
pub fn window_png(_: &tauri::WebviewWindow, _: &std::path::Path) -> Result<(), String> {
    Err("screenshots need macOS".to_string())
}
