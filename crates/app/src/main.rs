#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;
mod shell;
mod workspace;

use loon_dive_ipc::{Settings, WorkspaceState};
use shell::Shell;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
async fn workspace_state(shell: State<'_, Shell>) -> Result<WorkspaceState, String> {
    Ok(shell.state().await)
}

#[tauri::command]
async fn open_workspace(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    root: Option<String>,
) -> Result<WorkspaceState, String> {
    let state = shell.open(root.map(PathBuf::from)).await;
    let _ = app.emit("workspace-changed", &state);
    Ok(state)
}

#[tauri::command]
async fn pick_workspace(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
) -> Result<Option<WorkspaceState>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Open a project folder")
        .pick_folder(move |picked| {
            let _ = tx.send(picked);
        });
    let Some(picked) = rx.await.map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let root = picked.into_path().map_err(|error| error.to_string())?;
    let state = shell.open(Some(root)).await;
    let _ = app.emit("workspace-changed", &state);
    Ok(Some(state))
}

struct AppSettings {
    data_dir: PathBuf,
    current: Mutex<Settings>,
}

#[tauri::command]
fn app_settings(state: State<'_, AppSettings>) -> Settings {
    state.current.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(
    window: tauri::WebviewWindow,
    state: State<'_, AppSettings>,
    settings: Settings,
) -> Result<Settings, String> {
    settings::save(&state.data_dir, &settings).map_err(|error| error.to_string())?;
    let _ = window.set_theme(settings::window_theme(settings.theme));
    *state.current.lock().unwrap() = settings.clone();
    Ok(settings)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let current = settings::load(&data_dir);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_theme(settings::window_theme(current.theme));
            }
            app.manage(AppSettings {
                data_dir: data_dir.clone(),
                current: Mutex::new(current),
            });
            let shell = Shell::new(data_dir, workspace::default_root());
            tauri::async_runtime::block_on(shell.start());
            app.manage(shell);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_state,
            app_settings,
            update_settings,
            open_workspace,
            pick_workspace
        ])
        .run(tauri::generate_context!())
        .expect("Loon Dive failed to start");
}
