#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod attachment;
mod bridge;
mod catalog;
mod chat;
mod config;
mod config_watch;
mod diagnostics;
mod draft;
mod edit;
mod events;
mod files;
mod glass;
mod log;
#[cfg(unix)]
mod login_path;
mod models;
mod packs;
mod plans;
mod remove;
mod screenshot;
mod scrub;
mod secrets;
mod sessions;
mod settings;
mod shell;
mod shots;
mod sign_in;
mod snapshot;
mod storage;
mod themes;
mod tools;
mod trace;
mod workspace;

use bridge::interlocutor::Asks;
use bridge::runs::Runs;
use loon_dive_ipc::{
    ActivityItem, AgentInfo, AgentSummary, ConfigInfo, DraftKind, DraftStart, ItemRemoval,
    McpConnection, ModelsView, NewMcpServer, PackChange, PackInfo, PlanBrowse, PlanView,
    PostgresProbe, PriceEdit, PricesFetched, ProviderEdit, ProviderProbe, Registry, RoleEdit,
    RunEvent, SecretScope, SecretsView, SendResult, SessionView, Settings, StorageEdit,
    StorageProbe, StorageView, ToolCatalog, TryResult, WorkspaceState,
};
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

#[tauri::command]
async fn new_workspace(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
) -> Result<Option<WorkspaceState>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("New project")
        .set_file_name("untitled")
        .save_file(move |picked| {
            let _ = tx.send(picked);
        });
    let Some(picked) = rx.await.map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let root = picked.into_path().map_err(|error| error.to_string())?;
    workspace::create(&root).map_err(|error| format!("{error:#}"))?;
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
    let settings = Settings {
        installed_web_pack: state.current.lock().unwrap().installed_web_pack,
        ..settings
    };
    settings::save(&state.data_dir, &settings).map_err(|error| error.to_string())?;
    let _ = window.set_theme(settings::window_theme(settings.theme));
    *state.current.lock().unwrap() = settings.clone();
    Ok(settings)
}

const WEB_PACK: &str = "web";

async fn install_web_pack(app: tauri::AppHandle) {
    let shell = app.state::<Shell>();
    let root = shell.root().await;
    let work_root = root.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        packs::install(&work_root, WEB_PACK, None, true)
    })
    .await
    .map_err(|error| error.to_string())
    .and_then(|result| result);
    match installed {
        Ok(_) => {
            shell.open(Some(root)).await;
            let _ = app.emit("packs-changed", ());
        }
        Err(problem) if problem.contains("already") => {}
        Err(problem) => {
            eprintln!("couldn't install the {WEB_PACK} pack: {problem}");
            return;
        }
    }
    let state = app.state::<AppSettings>();
    let mut current = state.current.lock().unwrap();
    current.installed_web_pack = true;
    let _ = settings::save(&state.data_dir, &current);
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

struct Started {
    id: u64,
    emit: bridge::Emit,
    on_wait: bridge::interlocutor::OnWait,
    cancel: dive_runtime::cancel::CancelHandle,
}

fn start_run(
    app: &tauri::AppHandle,
    runs: &Arc<Runs>,
    label: &str,
    channel: tauri::ipc::Channel<RunEvent>,
) -> Started {
    let cancel = dive_runtime::cancel::CancelHandle::new();
    let id = runs.start(label, cancel.clone());
    publish_activity(app, runs);
    let _ = channel.send(RunEvent::Accepted { run_id: id });
    events::record(
        "run_started",
        serde_json::json!({ "run": id, "label": label }),
    );
    let emit: bridge::Emit = Arc::new(move |event| {
        events::run(id, &event);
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
    Started {
        id,
        emit,
        on_wait,
        cancel,
    }
}

fn finish_run(app: &tauri::AppHandle, runs: &Arc<Runs>, id: u64) {
    events::record("run_finished", serde_json::json!({ "run": id }));
    runs.finish(id);
    publish_activity(app, runs);
}

async fn open_runtime(shell: &Shell) -> Result<Arc<dive_runtime::runtime::Runtime>, String> {
    shell
        .runtime()
        .await
        .ok_or_else(|| "this workspace's config doesn't load".to_string())
}

#[tauri::command]
async fn sessions(
    shell: State<'_, Shell>,
    query: Option<loon_dive_ipc::SessionQuery>,
) -> Result<loon_dive_ipc::SessionPage, String> {
    let runtime = open_runtime(&shell).await?;
    sessions::list(&runtime, &query.unwrap_or_default())
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn session_origins(
    shell: State<'_, Shell>,
) -> Result<Vec<loon_dive_ipc::SessionOrigin>, String> {
    let runtime = open_runtime(&shell).await?;
    sessions::origins(&runtime)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn session(shell: State<'_, Shell>, id: String) -> Result<SessionView, String> {
    let runtime = open_runtime(&shell).await?;
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    let detail = dive_runtime::ops::session::show(store.as_ref(), &id)
        .await
        .map_err(|error| format!("{error:#}"))?;
    let mut view = chat::view(
        &detail,
        &runtime.config.pricing,
        &chat::roles(&runtime),
        &chat::role_types(&runtime),
    );
    let callers = edit::callers(&detail.entries);
    let traced = edit::span_names(&view.spans);
    view.editable = edit::Editable::of(&runtime).of_calls(
        edit::call_names(&detail.entries)
            .chain(callers.iter().map(String::as_str))
            .chain(traced.iter().map(String::as_str)),
    );
    view.live = sessions::live(store.as_ref(), &id).await;
    let root = shell.root().await;
    if let Some(session) = bridge::turn::open(&runtime, store, id, root.clone()).await? {
        view.attachments = attachment::views(&session.attachments());
    }
    Ok(view)
}

#[tauri::command]
async fn attachment_act(
    shell: State<'_, Shell>,
    session: String,
    kind: String,
    action: String,
    input: serde_json::Value,
) -> Result<loon_dive_ipc::ActResult, String> {
    let runtime = open_runtime(&shell).await?;
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    let root = shell.root().await;
    let mut session = bridge::turn::open(&runtime, store, session, root.clone())
        .await?
        .ok_or_else(|| format!("this session has no {kind} attachment"))?;
    let result = session
        .act(&kind, &action, input)
        .await
        .map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    Ok(loon_dive_ipc::ActResult {
        message: edit::act_message(&result),
        attachments: attachment::views(&session.attachments()),
        saved: edit::save_result(&result),
    })
}

#[tauri::command]
async fn delete_session(shell: State<'_, Shell>, id: String) -> Result<(), String> {
    let runtime = open_runtime(&shell).await?;
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    if sessions::live(store.as_ref(), &id).await.is_some() {
        return Err("This session has a turn running; delete it once the turn ends".to_string());
    }
    dive_runtime::ops::session::delete(store.as_ref(), runtime.files().as_ref(), &id)
        .await
        .map(|_| ())
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn agents(shell: State<'_, Shell>) -> Result<Vec<AgentSummary>, String> {
    let runtime = open_runtime(&shell).await?;
    Ok(chat::agents(&runtime))
}

#[tauri::command]
async fn agent_infos(shell: State<'_, Shell>) -> Result<Vec<AgentInfo>, String> {
    let runtime = open_runtime(&shell).await?;
    Ok(agents::infos(&runtime))
}

#[tauri::command]
async fn plan_browse(shell: State<'_, Shell>) -> Result<PlanBrowse, String> {
    let runtime = open_runtime(&shell).await?;
    Ok(plans::browse(&runtime))
}

#[tauri::command]
async fn tool_shapes(shell: State<'_, Shell>) -> Result<Vec<loon_dive_ipc::RecordedShape>, String> {
    let runtime = open_runtime(&shell).await?;
    plans::recorded(&runtime)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn run_plan(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
    asks: State<'_, Arc<Asks>>,
    identifier: String,
    input: serde_json::Value,
    channel: tauri::ipc::Channel<RunEvent>,
) -> Result<loon_dive_ipc::PlanRunResult, String> {
    let runtime = open_runtime(&shell).await?;
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    let runs = runs.inner().clone();
    let run = start_run(&app, &runs, &format!("Plan {identifier}"), channel);
    let result = bridge::plan_run::run(
        &runtime,
        store,
        &identifier,
        input,
        run.emit,
        asks.inner().clone(),
        run.on_wait,
        run.cancel,
    )
    .await;
    finish_run(&app, &runs, run.id);
    result
}

#[tauri::command]
async fn plan_view(shell: State<'_, Shell>, identifier: String) -> Result<PlanView, String> {
    let runtime = open_runtime(&shell).await?;
    plans::view(&runtime, &identifier).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn config_info(shell: State<'_, Shell>) -> Result<ConfigInfo, String> {
    let runtime = open_runtime(&shell).await?;
    Ok(config::info(&runtime, &shell.root().await))
}

#[tauri::command]
async fn set_project_isolated(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    isolate: bool,
) -> Result<ConfigInfo, String> {
    let root = shell.root().await;
    dive_runtime::ops::config::set_isolated(&dive_runtime::runtime::Workspace::new(&root), isolate)
        .map_err(|error| format!("{error:#}"))?;
    let state = shell.open(Some(root.clone())).await;
    let _ = app.emit(config_watch::CHANGED, &state);
    let runtime = open_runtime(&shell).await?;
    Ok(config::info(&runtime, &root))
}

#[tauri::command]
async fn reveal_session(shell: State<'_, Shell>, id: String) -> Result<(), String> {
    let runtime = open_runtime(&shell).await?;
    let data_dir = dive_config::expand_tilde(&runtime.config.settings.data_dir);
    let folder = chat::session_folder(&data_dir, &id)?;
    std::process::Command::new("open")
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("opening {}: {error}", folder.display()))
}

#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if !chat::is_openable_link(&url) {
        return Err(format!("{url} isn't a web or mail link"));
    }
    std::process::Command::new("open")
        .arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("opening {url}: {error}"))
}

#[tauri::command]
async fn tool_catalog(shell: State<'_, Shell>) -> Result<ToolCatalog, String> {
    let runtime = open_runtime(&shell).await?;
    tools::catalog(&runtime, &shell.root().await).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn mcp_connect(shell: State<'_, Shell>, server: String) -> Result<McpConnection, String> {
    let runtime = open_runtime(&shell).await?;
    Ok(tools::connect(&runtime, &server).await)
}

#[tauri::command]
async fn mcp_sign_in(
    shell: State<'_, Shell>,
    sign_ins: State<'_, Arc<sign_in::SignIns>>,
    server: String,
    scope: Option<loon_dive_ipc::SignInScope>,
) -> Result<loon_dive_ipc::SignInStart, String> {
    let runtime = open_runtime(&shell).await?;
    sign_ins
        .start(runtime, shell.root().await, server, scope)
        .await
}

#[tauri::command]
async fn mcp_sign_in_finish(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    sign_ins: State<'_, Arc<sign_in::SignIns>>,
    server: String,
) -> Result<ToolCatalog, String> {
    let finished = sign_ins.finish(&server).await;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
    }
    finished?;
    let runtime = open_runtime(&shell).await?;
    tools::catalog(&runtime, &shell.root().await).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn mcp_sign_in_cancel(
    sign_ins: State<'_, Arc<sign_in::SignIns>>,
    server: String,
) -> Result<(), String> {
    sign_ins.cancel(&server).await;
    Ok(())
}

#[tauri::command]
async fn mcp_set_app(
    shell: State<'_, Shell>,
    server: String,
    client_id: String,
    client_secret: String,
) -> Result<ToolCatalog, String> {
    let root = shell.root().await;
    tools::set_app(&root, &server, &client_id, &client_secret)
        .map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    let runtime = open_runtime(&shell).await?;
    tools::catalog(&runtime, &root).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn mcp_sign_out(
    shell: State<'_, Shell>,
    server: String,
    scope: Option<loon_dive_ipc::SignInScope>,
) -> Result<ToolCatalog, String> {
    let runtime = open_runtime(&shell).await?;
    let root = shell.root().await;
    dive_runtime::ops::mcp::sign_out(
        &runtime.registry,
        &dive_runtime::runtime::Workspace::new(&root),
        &server,
        scope.map(sign_in::engine),
    )
    .await
    .map_err(|error| format!("{error:#}"))?;
    tools::catalog(&runtime, &root).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn try_tool(
    shell: State<'_, Shell>,
    name: String,
    input: serde_json::Value,
) -> Result<TryResult, String> {
    let runtime = open_runtime(&shell).await?;
    tools::try_tool(&runtime, &name, input)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn add_mcp_server(
    shell: State<'_, Shell>,
    server: NewMcpServer,
) -> Result<ToolCatalog, String> {
    let root = shell.root().await;
    let target =
        tools::save_target(&root, server.everywhere).map_err(|error| format!("{error:#}"))?;
    tools::add_server(&target, &server).map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    let runtime = open_runtime(&shell).await?;
    tools::catalog(&runtime, &root).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn remove_mcp_server(shell: State<'_, Shell>, name: String) -> Result<ToolCatalog, String> {
    let root = shell.root().await;
    let path = tools::defining_layer(&root, &name)
        .ok_or_else(|| format!("{name} isn't defined in this workspace's config files"))?;
    tools::remove_server(&path, &name).map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    let runtime = open_runtime(&shell).await?;
    tools::catalog(&runtime, &root).map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn item_removal(
    shell: State<'_, Shell>,
    kind: DraftKind,
    name: String,
) -> Result<ItemRemoval, String> {
    let runtime = open_runtime(&shell).await?;
    dive_runtime::ops::remove::removal(&runtime, remove::kind(kind), &name)
        .map(|removal| remove::view(&removal))
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn remove_item(
    shell: State<'_, Shell>,
    kind: DraftKind,
    name: String,
) -> Result<ItemRemoval, String> {
    let runtime = open_runtime(&shell).await?;
    let removed = dive_runtime::ops::remove::remove(&runtime, remove::kind(kind), &name)
        .map_err(|error| error.to_string())?;
    let root = shell.root().await;
    shell.open(Some(root)).await;
    Ok(remove::view(&removed))
}

#[tauri::command]
async fn installed_packs(shell: State<'_, Shell>) -> Result<Vec<PackInfo>, String> {
    Ok(pack_context(&shell).await?.installed)
}

async fn pack_context(shell: &Shell) -> Result<packs::Context, String> {
    let runtime = shell.runtime().await;
    let root = shell.root().await;
    tauri::async_runtime::spawn_blocking(move || packs::context(runtime.as_deref(), &root))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn models_view(shell: State<'_, Shell>) -> Result<ModelsView, String> {
    Ok(models::view(&shell.root().await))
}

async fn models_changed(shell: &Shell, root: PathBuf) -> ModelsView {
    shell.open(Some(root.clone())).await;
    models::view(&root)
}

#[tauri::command]
async fn save_provider(
    shell: State<'_, Shell>,
    original: Option<String>,
    edit: ProviderEdit,
) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::save_provider(&root, original.as_deref(), &edit)
        .map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn move_provider_key(shell: State<'_, Shell>, name: String) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::move_key(&root, &name).map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn remove_provider(shell: State<'_, Shell>, name: String) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::remove_provider(&root, &name).map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn save_role(
    shell: State<'_, Shell>,
    original: Option<String>,
    edit: RoleEdit,
) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::save_role(&root, original.as_deref(), &edit).map_err(|error| format!("{error:#}"))?;
    if let Err(error) = models::fill_prices(&root, false).await {
        eprintln!("couldn't fill prices from models.dev: {error:#}");
    }
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn fetch_prices(shell: State<'_, Shell>) -> Result<PricesFetched, String> {
    let root = shell.root().await;
    let fill = models::fill_prices(&root, true)
        .await
        .map_err(|error| format!("{error:#}"))?;
    Ok(PricesFetched {
        view: models_changed(&shell, root).await,
        added: fill.added,
        updated: fill.updated,
        kept: fill.kept,
        not_found: fill.not_found,
    })
}

#[tauri::command]
async fn remove_role(shell: State<'_, Shell>, role: String) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::remove_role(&root, &role).map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn save_price(
    shell: State<'_, Shell>,
    original: Option<String>,
    edit: PriceEdit,
) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::save_price(&root, original.as_deref(), &edit).map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

#[tauri::command]
async fn remove_price(shell: State<'_, Shell>, model: String) -> Result<ModelsView, String> {
    let root = shell.root().await;
    models::remove_price(&root, &model).map_err(|error| format!("{error:#}"))?;
    Ok(models_changed(&shell, root).await)
}

async fn dive_data_dir(shell: &Shell) -> PathBuf {
    let dir = match shell.runtime().await {
        Some(runtime) => runtime.config.settings.data_dir.clone(),
        None => dive_config::Settings::default().data_dir,
    };
    dive_config::expand_tilde(&dir)
}

#[tauri::command]
async fn storage_view(shell: State<'_, Shell>) -> Result<StorageView, String> {
    let root = shell.root().await;
    Ok(storage::view(&root, &dive_data_dir(&shell).await))
}

#[tauri::command]
async fn save_storage(shell: State<'_, Shell>, edit: StorageEdit) -> Result<StorageView, String> {
    let root = shell.root().await;
    storage::save(&root, &dive_data_dir(&shell).await, &edit)
        .map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    Ok(storage::view(&root, &dive_data_dir(&shell).await))
}

#[tauri::command]
async fn probe_storage(shell: State<'_, Shell>, edit: StorageEdit) -> Result<StorageProbe, String> {
    Ok(storage::probe(&shell.root().await, &edit).await)
}

#[tauri::command]
async fn probe_postgres(shell: State<'_, Shell>) -> Result<PostgresProbe, String> {
    Ok(storage::probe_postgres(&shell.root().await).await)
}

#[tauri::command]
async fn reveal_data_dir(shell: State<'_, Shell>) -> Result<(), String> {
    let folder = dive_data_dir(&shell).await;
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("creating {}: {error}", folder.display()))?;
    std::process::Command::new("open")
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("opening {}: {error}", folder.display()))
}

#[tauri::command]
async fn pick_data_dir(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose a data folder")
        .pick_folder(move |picked| {
            let _ = tx.send(picked);
        });
    let Some(picked) = rx.await.map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let folder = picked.into_path().map_err(|error| error.to_string())?;
    Ok(Some(workspace::abbreviate(&folder)))
}

#[tauri::command]
async fn probe_provider(
    shell: State<'_, Shell>,
    original: Option<String>,
    edit: ProviderEdit,
) -> Result<ProviderProbe, String> {
    models::probe(&shell.root().await, original.as_deref(), &edit)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn model_takes_images(
    shell: State<'_, Shell>,
    provider: String,
    model: String,
) -> Result<Option<bool>, String> {
    models::model_takes_images(&shell.root().await, &provider, &model)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn provider_models(shell: State<'_, Shell>, name: String) -> Result<Vec<String>, String> {
    models::provider_models(&shell.root().await, &name)
        .await
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
async fn secrets_view(shell: State<'_, Shell>) -> Result<SecretsView, String> {
    Ok(secrets::view(&shell.root().await))
}

#[tauri::command]
async fn set_secret(
    shell: State<'_, Shell>,
    name: String,
    value: String,
    scope: SecretScope,
) -> Result<SecretsView, String> {
    let root = shell.root().await;
    secrets::set(&root, &name, &value, scope).map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    Ok(secrets::view(&root))
}

#[tauri::command]
async fn reveal_secret(shell: State<'_, Shell>, name: String) -> Result<String, String> {
    secrets::reveal(&shell.root().await, &name).ok_or_else(|| format!("{name} is not set"))
}

#[tauri::command]
async fn keep_env_secret(
    shell: State<'_, Shell>,
    name: String,
    scope: SecretScope,
) -> Result<SecretsView, String> {
    let root = shell.root().await;
    secrets::keep_env(&root, &name, scope).map_err(|error| format!("{error:#}"))?;
    shell.open(Some(root.clone())).await;
    Ok(secrets::view(&root))
}

#[tauri::command]
async fn remove_secret(
    shell: State<'_, Shell>,
    name: String,
    scope: SecretScope,
) -> Result<SecretsView, String> {
    let root = shell.root().await;
    if !secrets::remove(&root, &name, scope).map_err(|error| format!("{error:#}"))? {
        return Err(format!("{name} isn't in the Keychain"));
    }
    shell.open(Some(root.clone())).await;
    Ok(secrets::view(&root))
}

#[tauri::command]
async fn pack_registry(shell: State<'_, Shell>) -> Result<Registry, String> {
    let packs::Context { installed, servers } = pack_context(&shell).await?;
    let root = shell.root().await;
    tauri::async_runtime::spawn_blocking(move || packs::registry(&installed, &root, &servers))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn preview_pack(shell: State<'_, Shell>, source: String) -> Result<PackInfo, String> {
    let servers = pack_context(&shell).await?.servers;
    let root = shell.root().await;
    tauri::async_runtime::spawn_blocking(move || packs::preview(&source, &root, &servers))
        .await
        .map_err(|error| error.to_string())?
}

#[derive(Clone)]
enum PackAction {
    Install(Option<String>),
    Update,
    Remove,
}

async fn change_pack(
    shell: &Shell,
    action: PackAction,
    name: String,
    global: bool,
) -> Result<PackChange, String> {
    let root = shell.root().await;
    let work_root = root.clone();
    let change = tauri::async_runtime::spawn_blocking(move || match action {
        PackAction::Install(as_name) => packs::install(&work_root, &name, as_name, global),
        PackAction::Update => packs::update(&work_root, &name, global),
        PackAction::Remove => packs::remove(&work_root, &name, global),
    })
    .await
    .map_err(|error| error.to_string())??;
    shell.open(Some(root)).await;
    Ok(change)
}

#[tauri::command]
async fn install_pack(
    shell: State<'_, Shell>,
    source: String,
    as_name: Option<String>,
    global: bool,
) -> Result<PackChange, String> {
    change_pack(&shell, PackAction::Install(as_name), source, global).await
}

#[tauri::command]
async fn update_pack(
    shell: State<'_, Shell>,
    name: String,
    global: bool,
) -> Result<PackChange, String> {
    change_pack(&shell, PackAction::Update, name, global).await
}

#[tauri::command]
async fn remove_pack(
    shell: State<'_, Shell>,
    name: String,
    global: bool,
) -> Result<PackChange, String> {
    change_pack(&shell, PackAction::Remove, name, global).await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn send_message(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
    asks: State<'_, Arc<Asks>>,
    session: Option<String>,
    agent: Option<String>,
    draft: Option<DraftStart>,
    message: String,
    images: Option<Vec<String>>,
    channel: tauri::ipc::Channel<RunEvent>,
) -> Result<SendResult, String> {
    let runtime = open_runtime(&shell).await?;
    let store = runtime.store().map_err(|error| format!("{error:#}"))?;
    let begins = session.is_none() && draft.as_ref().is_some_and(DraftStart::is_edit);
    let start = match &draft {
        Some(spec) if session.is_none() => Some(edit::start(&runtime, store.as_ref(), spec).await?),
        _ => None,
    };
    let runs = runs.inner().clone();
    let run = start_run(&app, &runs, "Chat", channel);
    let kept = store.clone();
    let continued = session.clone();
    let result = bridge::turn::send(
        &runtime,
        store,
        bridge::turn::Target {
            session,
            agent: agent.as_deref(),
            draft: start,
            root: shell.root().await,
        },
        (!begins || !message.trim().is_empty()).then_some(message.as_str()),
        images.unwrap_or_default(),
        run.emit,
        asks.inner().clone(),
        run.on_wait,
        run.cancel,
    )
    .await;
    let result = match result {
        Err(error) if error == "cancelled" && !runs.stopped(run.id) => {
            Err(sessions::lost(kept.as_ref(), continued.as_deref()).await)
        }
        other => other,
    };
    finish_run(&app, &runs, run.id);
    result
}

#[tauri::command]
async fn capture_snapshot(
    app: tauri::AppHandle,
    shell: State<'_, Shell>,
    runs: State<'_, Arc<Runs>>,
    settings: State<'_, AppSettings>,
    file: String,
    ui: loon_dive_ipc::UiState,
) -> Result<String, String> {
    if !diagnostics::plain_zip_name(&file) {
        return Err(format!("{file:?} isn't a plain .zip file name"));
    }
    let path = diagnostics::folder(&app)?.join(&file);
    let settings = settings.current.lock().unwrap().clone();
    let files = diagnostics::collect(diagnostics::Sources {
        ui,
        settings,
        runs: runs.snapshot(),
        workspace: shell.state().await,
        root: shell.root().await,
        runtime: shell.runtime().await,
        log_dir: app
            .path()
            .app_log_dir()
            .map_err(|error| error.to_string())?,
    })
    .await;
    let written = path.clone();
    tauri::async_runtime::spawn_blocking(move || diagnostics::write_zip(&written, &files))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("writing {}: {error}", path.display()))?;
    events::record("snapshot", serde_json::json!({ "file": file }));
    Ok(path.display().to_string())
}

#[tauri::command]
fn log_ipc_error(command: String, error: String) {
    events::record(
        "ipc_error",
        serde_json::json!({ "command": command, "error": scrub::error(&error) }),
    );
}

fn main() {
    log::start();
    #[cfg(unix)]
    login_path::adopt();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            events::start(&app.path().app_log_dir()?);
            let data_dir = app.path().app_data_dir()?;
            let current = settings::load(&data_dir);
            let offer_web_pack = !current.installed_web_pack;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_theme(settings::window_theme(current.theme));
                glass::apply(&window);
            }
            themes::watch(app.handle().clone(), themes::folder(&data_dir));
            app.manage(AppSettings {
                data_dir: data_dir.clone(),
                current: Mutex::new(current),
            });
            let shell = Shell::new(data_dir, workspace::default_root());
            tauri::async_runtime::block_on(shell.start());
            app.manage(shell);
            if offer_web_pack {
                tauri::async_runtime::spawn(install_web_pack(app.handle().clone()));
            }
            app.manage(Arc::new(Runs::default()));
            app.manage(Arc::new(Asks::default()));
            app.manage(Arc::new(sign_in::SignIns::default()));
            config_watch::watch(app.handle().clone());
            let mut shots = shots::from_env().unwrap_or_else(|problem| {
                eprintln!("shots: {problem}");
                std::process::exit(2);
            });
            if let Some(script) = &shots.script {
                shots::watch(app.handle().clone(), shots::deadline(script));
            } else if cfg!(debug_assertions) {
                shots = shots::live(app.handle())?;
                shots::watch_requests(app.handle().clone());
            }
            app.manage(shots);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_state,
            app_settings,
            update_settings,
            themes::themes,
            themes::save_theme,
            themes::delete_theme,
            themes::reveal_theme,
            activity,
            answer,
            stop_run,
            sessions,
            session_origins,
            session,
            attachment_act,
            delete_session,
            agents,
            agent_infos,
            config_info,
            set_project_isolated,
            models_view,
            save_provider,
            remove_provider,
            move_provider_key,
            save_role,
            remove_role,
            save_price,
            fetch_prices,
            remove_price,
            probe_provider,
            storage_view,
            save_storage,
            probe_storage,
            probe_postgres,
            reveal_data_dir,
            pick_data_dir,
            provider_models,
            model_takes_images,
            reveal_session,
            files::file_data,
            files::attach_image,
            files::open_file,
            files::reveal_file,
            files::copy_file,
            files::copy_text,
            open_link,
            secrets_view,
            set_secret,
            remove_secret,
            reveal_secret,
            keep_env_secret,
            installed_packs,
            pack_registry,
            preview_pack,
            install_pack,
            update_pack,
            remove_pack,
            tool_catalog,
            mcp_connect,
            mcp_sign_in,
            mcp_sign_in_finish,
            mcp_sign_in_cancel,
            mcp_sign_out,
            mcp_set_app,
            try_tool,
            add_mcp_server,
            remove_mcp_server,
            item_removal,
            remove_item,
            plan_browse,
            plan_view,
            tool_shapes,
            run_plan,
            send_message,
            open_workspace,
            pick_workspace,
            new_workspace,
            shots::shot_script,
            shots::shot_prepare,
            shots::shot_capture,
            shots::shot_done,
            screenshot::take_screenshot,
            screenshot::reveal_screenshot,
            capture_snapshot,
            log_ipc_error
        ])
        .build(tauri::generate_context!())
        .expect("Dive failed to start")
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
