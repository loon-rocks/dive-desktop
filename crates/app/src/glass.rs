#[cfg(target_os = "macos")]
pub fn apply(window: &tauri::WebviewWindow) {
    use window_vibrancy::{
        apply_liquid_glass, apply_vibrancy, LiquidGlassOptions, NSGlassEffectViewStyle,
        NSVisualEffectMaterial, NSVisualEffectState,
    };

    let glass = apply_liquid_glass(
        window,
        LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular),
    );
    if let Err(problem) = glass {
        eprintln!("glass: {problem}; falling back to sidebar vibrancy");
        let _ = apply_vibrancy(
            window,
            NSVisualEffectMaterial::Sidebar,
            Some(NSVisualEffectState::FollowsWindowActiveState),
            None,
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply(_: &tauri::WebviewWindow) {}
