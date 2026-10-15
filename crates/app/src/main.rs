#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod settings;
mod shell;
mod workspace;

use bridge::interlocutor::Asks;
use bridge::runs::Runs;
use loon_dive_ipc::{ActivityItem, RunEvent, Settings, WorkspaceState};
use shell::Shell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[tauri::command]
async fn workspace_state(shell: State<'_, Shell>) -> Result<WorkspaceState, String> {
    Ok(shell.state().await)
}

#[tauri::command]
async fn open_workspace(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
    root: Option<String>,
) -> Result<WorkspaceState, String> {
    if !ready_to_switch(&app, &runs).await {
        return Ok(shell.state().await);
    }
    let state = shell.open(root.map(PathBuf::from)).await;
    let _ = app.emit("workspace-changed", &state);
    Ok(state)
}

#[tauri::command]
async fn pick_workspace(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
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
    if !ready_to_switch(&app, &runs).await {
        return Ok(None);
    }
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

static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);
const SWITCH_LIMIT: Duration = Duration::from_secs(10);

async fn ready_to_switch(app: &tauri::AppHandle, runs: &Runs) -> bool {
    if runs.is_idle() {
        return true;
    }
    let count = runs.snapshot().len();
    let turns = if count == 1 {
        "1 running turn".to_string()
    } else {
        format!("{count} running turns")
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .message(format!(
            "Switching workspaces stops {turns}. Each finishes the tool call it is in first."
        ))
        .title("Stop running turns?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Stop and switch".to_string(),
            "Keep running".to_string(),
        ))
        .show(move |confirmed| {
            let _ = tx.send(confirmed);
        });
    if !rx.await.unwrap_or(false) {
        return false;
    }
    runs.cancel_all();
    runs.wait_idle(SWITCH_LIMIT).await;
    publish_activity(app, runs);
    true
}

fn publish_activity(app: &tauri::AppHandle, runs: &Runs) {
    let _ = app.emit("activity", runs.snapshot());
}

#[tauri::command]
fn activity(runs: State<'_, Arc<Runs>>) -> Vec<ActivityItem> {
    runs.snapshot()
}

#[tauri::command]
fn stop_run(runs: State<'_, Arc<Runs>>, id: u64) -> bool {
    runs.cancel(id)
}

#[tauri::command]
fn answer(asks: State<'_, Arc<Asks>>, id: u64, value: Option<serde_json::Value>) -> bool {
    asks.answer(id, value)
}

#[tauri::command]
async fn smoke_run(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
    asks: State<'_, Arc<Asks>>,
    message: String,
    channel: tauri::ipc::Channel<RunEvent>,
) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Err("smoke runs exist only in dev builds".to_string());
    }
    let runtime = shell
        .runtime()
        .await
        .ok_or("this workspace's config doesn't load")?;
    let runs = runs.inner().clone();
    let cancel = graph_runtime::cancel::CancelHandle::new();
    let id = runs.start("Smoke run", cancel.clone());
    publish_activity(&app, &runs);
    let _ = channel.send(RunEvent::Accepted { run_id: id });
    let emit: bridge::Emit = Arc::new(move |event| {
        let _ = channel.send(event);
    });
    let on_wait: bridge::interlocutor::OnWait = {
        let app = app.clone();
        let runs = runs.clone();
        Arc::new(move |waiting| {
            runs.waiting(id, waiting);
            publish_activity(&app, &runs);
        })
    };
    let store: Arc<dyn graph_core::Store> = Arc::new(graph_store::MemoryStore::new());
    let result = bridge::turn::chat_turn(
        &runtime,
        store,
        &message,
        emit,
        asks.inner().clone(),
        on_wait,
        cancel,
    )
    .await;
    runs.finish(id);
    publish_activity(&app, &runs);
    result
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
            app.manage(Arc::new(Runs::default()));
            app.manage(Arc::new(Asks::default()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_state,
            app_settings,
            update_settings,
            activity,
            answer,
            stop_run,
            smoke_run,
            open_workspace,
            pick_workspace
        ])
        .build(tauri::generate_context!())
        .expect("Loon Dive failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if SHUTTING_DOWN.swap(true, Ordering::SeqCst) {
                    return;
                }
                api.prevent_exit();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let shell = app.state::<Shell>();
                    let _ = tokio::time::timeout(SHUTDOWN_LIMIT, shell.shutdown()).await;
                    app.exit(code.unwrap_or(0));
                });
            }
        });
}
