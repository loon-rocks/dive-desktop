type Png = tokio::sync::oneshot::Receiver<Result<Vec<u8>, String>>;

#[cfg(target_os = "macos")]
fn start(window: &tauri::WebviewWindow) -> Result<Png, String> {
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
fn start(_: &tauri::WebviewWindow) -> Result<Png, String> {
    Err("screenshots need macOS".to_string())
}

pub async fn png(window: &tauri::WebviewWindow) -> Result<Vec<u8>, String> {
    start(window)?
        .await
        .map_err(|_| "the snapshot never finished".to_string())?
}
