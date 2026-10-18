use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

pub const HEIGHT: i32 = 40;

const CONTROLS: &str = "a, button, input, select, textarea, label, summary, \
    [contenteditable]:not([contenteditable='false']), [tabindex]:not([tabindex='-1']), \
    [role='button'], [role='link'], [role='menuitem'], [role='tab'], [role='checkbox'], \
    [role='radio'], [role='switch'], [role='option'], [role='separator'], [data-tauri-drag-region]";

fn on_control(event: &web_sys::MouseEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_none_or(|element| element.closest(CONTROLS).ok().flatten().is_some())
}

pub fn install() {
    let _drag = window_event_listener(leptos::ev::mousedown, move |event| {
        if event.button() != 0 || event.client_y() >= HEIGHT || on_control(&event) {
            return;
        }
        let command = match event.detail() {
            1 => "start_dragging",
            2 => "internal_toggle_maximize",
            _ => return,
        };
        event.prevent_default();
        spawn_local(async move {
            let _ = ipc::window_command(command).await;
        });
    });
}

pub fn fullscreen() -> RwSignal<bool> {
    let fullscreen = RwSignal::new(false);
    let check = move || {
        spawn_local(async move {
            if let Ok(now) = ipc::is_fullscreen().await {
                fullscreen.set(now);
            }
        });
    };
    check();
    let _resize = window_event_listener(leptos::ev::resize, move |_| check());
    fullscreen
}
