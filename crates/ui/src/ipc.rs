use loon_dive_ipc::{
    ActivityItem, AgentInfo, AgentSummary, ConfigInfo, DraftKind, ItemRemoval, McpConnection,
    ModelsView, NewMcpServer, PackChange, PackInfo, PlanBrowse, PlanView, PostgresProbe, PriceEdit,
    PricesFetched, ProviderEdit, ProviderProbe, Registry, RoleEdit, RunEvent, SecretScope,
    SecretsView, SendResult, SessionOrigin, SessionPage, SessionQuery, SessionView, Settings,
    ShotScript, ShotTheme, StorageEdit, StorageProbe, StorageView, Theme, ToolCatalog, TryResult,
    WorkspaceState,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"])]
    type Channel;

    #[wasm_bindgen(constructor, js_namespace = ["window", "__TAURI__", "core"], js_class = "Channel")]
    fn new() -> Channel;

    #[wasm_bindgen(method, setter = onmessage)]
    fn set_onmessage(this: &Channel, handler: &js_sys::Function);
}

fn describe(error: JsValue) -> String {
    error.as_string().unwrap_or_else(|| format!("{error:?}"))
}

async fn invoke<A: Serialize, T: DeserializeOwned>(command: &str, args: &A) -> Result<T, String> {
    let result = call(command, args).await;
    if let Err(error) = &result {
        report(command, error).await;
    }
    result
}

async fn call<A: Serialize, T: DeserializeOwned>(command: &str, args: &A) -> Result<T, String> {
    let args = serde_wasm_bindgen::to_value(args).map_err(|error| error.to_string())?;
    let value = tauri_invoke(command, args).await.map_err(describe)?;
    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

#[derive(Serialize)]
struct IpcErrorArgs<'a> {
    command: &'a str,
    error: &'a str,
}

async fn report(command: &str, error: &str) {
    let _ = call::<_, ()>("log_ipc_error", &IpcErrorArgs { command, error }).await;
}

#[derive(Serialize)]
struct NoArgs {}

#[derive(Serialize)]
struct OpenArgs {
    root: Option<String>,
}

pub async fn workspace_state() -> Result<WorkspaceState, String> {
    invoke("workspace_state", &NoArgs {}).await
}

pub async fn open_workspace(root: Option<String>) -> Result<WorkspaceState, String> {
    invoke("open_workspace", &OpenArgs { root }).await
}

pub async fn new_workspace() -> Result<Option<WorkspaceState>, String> {
    invoke("new_workspace", &NoArgs {}).await
}

pub async fn pick_workspace() -> Result<Option<WorkspaceState>, String> {
    invoke("pick_workspace", &NoArgs {}).await
}

#[derive(Serialize)]
struct SettingsArgs<'a> {
    settings: &'a Settings,
}

pub async fn app_settings() -> Result<Settings, String> {
    invoke("app_settings", &NoArgs {}).await
}

pub async fn update_settings(settings: &Settings) -> Result<Settings, String> {
    invoke("update_settings", &SettingsArgs { settings }).await
}

#[derive(Serialize)]
struct ThemeArgs<'a> {
    theme: &'a Theme,
}

#[derive(Serialize)]
struct ThemeIdArgs<'a> {
    id: &'a str,
}

pub async fn themes() -> Result<Vec<Theme>, String> {
    invoke("themes", &NoArgs {}).await
}

pub async fn save_theme(theme: &Theme) -> Result<Theme, String> {
    invoke("save_theme", &ThemeArgs { theme }).await
}

pub async fn delete_theme(id: &str) -> Result<(), String> {
    invoke("delete_theme", &ThemeIdArgs { id }).await
}

pub async fn reveal_theme(id: &str) -> Result<(), String> {
    invoke("reveal_theme", &ThemeIdArgs { id }).await
}

pub async fn activity() -> Result<Vec<ActivityItem>, String> {
    invoke("activity", &NoArgs {}).await
}

#[derive(Serialize)]
struct AnswerArgs {
    id: u64,
    value: Option<serde_json::Value>,
}

pub async fn answer(id: u64, value: Option<serde_json::Value>) -> Result<bool, String> {
    invoke("answer", &AnswerArgs { id, value }).await
}

pub async fn listen<T: DeserializeOwned + 'static>(event: &str, on_payload: impl Fn(T) + 'static) {
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload =
            js_sys::Reflect::get(&event, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        if let Ok(value) = serde_wasm_bindgen::from_value::<T>(payload) {
            on_payload(value);
        }
    });
    let _ = tauri_listen(event, handler.as_ref().unchecked_ref()).await;
    handler.forget();
}

async fn invoke_streaming<T: DeserializeOwned>(
    command: &str,
    args: js_sys::Object,
    on_event: impl Fn(RunEvent) + 'static,
) -> Result<T, String> {
    let channel = Channel::new();
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        if let Ok(event) = serde_wasm_bindgen::from_value::<RunEvent>(message) {
            on_event(event);
        }
    });
    channel.set_onmessage(handler.as_ref().unchecked_ref());
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("channel"), &channel);
    let result = tauri_invoke(command, args.into()).await.map_err(describe);
    handler.forget();
    let result = result
        .and_then(|value| serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string()));
    if let Err(error) = &result {
        report(command, error).await;
    }
    result
}

fn set(args: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map(JsValue::from_str).unwrap_or(JsValue::NULL);
    let _ = js_sys::Reflect::set(args, &JsValue::from_str(key), &value);
}

pub async fn send_message(
    session: Option<&str>,
    agent: Option<&str>,
    draft: Option<&loon_dive_ipc::DraftStart>,
    message: &str,
    images: &[String],
    retry_of: Option<&str>,
    on_event: impl Fn(RunEvent) + 'static,
) -> Result<SendResult, String> {
    let args = js_sys::Object::new();
    set(&args, "session", session);
    set(&args, "agent", agent);
    set(&args, "retryOf", retry_of);
    set(&args, "message", Some(message));
    let images: js_sys::Array = images.iter().map(|blob| JsValue::from_str(blob)).collect();
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("images"), &images);
    let draft = draft
        .map(|draft| draft.serialize(&serde_wasm_bindgen::Serializer::json_compatible()))
        .transpose()
        .map_err(|error| error.to_string())?
        .unwrap_or(JsValue::NULL);
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("draft"), &draft);
    invoke_streaming("send_message", args, on_event).await
}

#[derive(Serialize)]
struct ActArgs<'a> {
    session: &'a str,
    kind: &'a str,
    action: &'a str,
    input: &'a serde_json::Value,
}

pub async fn attachment_act(
    session: &str,
    kind: &str,
    action: &str,
    input: &serde_json::Value,
) -> Result<loon_dive_ipc::ActResult, String> {
    invoke(
        "attachment_act",
        &ActArgs {
            session,
            kind,
            action,
            input,
        },
    )
    .await
}

pub async fn run_plan(
    identifier: &str,
    input: &serde_json::Value,
    on_event: impl Fn(RunEvent) + 'static,
) -> Result<loon_dive_ipc::PlanRunResult, String> {
    let args = js_sys::Object::new();
    set(&args, "identifier", Some(identifier));
    let value = input
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|error| error.to_string())?;
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("input"), &value);
    invoke_streaming("run_plan", args, on_event).await
}

#[derive(Serialize)]
struct IdArgs<'a> {
    id: &'a str,
}

#[derive(Serialize)]
struct QueryArgs<'a> {
    query: &'a SessionQuery,
}

pub async fn sessions(query: &SessionQuery) -> Result<SessionPage, String> {
    invoke("sessions", &QueryArgs { query }).await
}

pub async fn session_origins() -> Result<Vec<SessionOrigin>, String> {
    invoke("session_origins", &NoArgs {}).await
}

pub async fn session(id: &str) -> Result<SessionView, String> {
    invoke("session", &IdArgs { id }).await
}

pub async fn delete_session(id: &str) -> Result<(), String> {
    invoke("delete_session", &IdArgs { id }).await
}

pub async fn agents() -> Result<Vec<AgentSummary>, String> {
    invoke("agents", &NoArgs {}).await
}

#[derive(Serialize)]
struct StopArgs {
    id: u64,
}

pub async fn stop_run(id: u64) -> Result<bool, String> {
    invoke("stop_run", &StopArgs { id }).await
}

pub async fn agent_infos() -> Result<Vec<AgentInfo>, String> {
    invoke("agent_infos", &NoArgs {}).await
}

pub async fn plan_browse() -> Result<PlanBrowse, String> {
    invoke("plan_browse", &NoArgs {}).await
}

pub async fn tool_shapes() -> Result<Vec<loon_dive_ipc::RecordedShape>, String> {
    invoke("tool_shapes", &NoArgs {}).await
}

#[derive(Serialize)]
struct PlanArgs<'a> {
    identifier: &'a str,
}

pub async fn plan_view(identifier: &str) -> Result<PlanView, String> {
    invoke("plan_view", &PlanArgs { identifier }).await
}

pub async fn config_info() -> Result<ConfigInfo, String> {
    invoke("config_info", &NoArgs {}).await
}

#[derive(Serialize)]
struct IsolateArgs {
    isolate: bool,
}

pub async fn set_project_isolated(isolate: bool) -> Result<ConfigInfo, String> {
    invoke("set_project_isolated", &IsolateArgs { isolate }).await
}

pub async fn tool_catalog() -> Result<ToolCatalog, String> {
    invoke("tool_catalog", &NoArgs {}).await
}

#[derive(Serialize)]
struct ServerArgs<'a> {
    server: &'a str,
}

pub async fn mcp_connect(server: &str) -> Result<McpConnection, String> {
    invoke("mcp_connect", &ServerArgs { server }).await
}

#[derive(Serialize)]
struct SignInArgs<'a> {
    server: &'a str,
    scope: Option<loon_dive_ipc::SignInScope>,
}

pub async fn mcp_sign_in(
    server: &str,
    scope: Option<loon_dive_ipc::SignInScope>,
) -> Result<loon_dive_ipc::SignInStart, String> {
    invoke("mcp_sign_in", &SignInArgs { server, scope }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppArgs<'a> {
    server: &'a str,
    client_id: &'a str,
    client_secret: &'a str,
}

pub async fn mcp_set_app(
    server: &str,
    client_id: &str,
    client_secret: &str,
) -> Result<ToolCatalog, String> {
    invoke(
        "mcp_set_app",
        &AppArgs {
            server,
            client_id,
            client_secret,
        },
    )
    .await
}

pub async fn mcp_sign_in_finish(server: &str) -> Result<ToolCatalog, String> {
    invoke("mcp_sign_in_finish", &ServerArgs { server }).await
}

pub async fn mcp_sign_in_cancel(server: &str) -> Result<(), String> {
    invoke("mcp_sign_in_cancel", &ServerArgs { server }).await
}

pub async fn mcp_sign_out(
    server: &str,
    scope: Option<loon_dive_ipc::SignInScope>,
) -> Result<ToolCatalog, String> {
    invoke("mcp_sign_out", &SignInArgs { server, scope }).await
}

#[derive(Serialize)]
struct TryArgs<'a> {
    name: &'a str,
    input: serde_json::Value,
}

pub async fn try_tool(name: &str, input: serde_json::Value) -> Result<TryResult, String> {
    invoke("try_tool", &TryArgs { name, input }).await
}

#[derive(Serialize)]
struct AddServerArgs<'a> {
    server: &'a NewMcpServer,
}

pub async fn add_mcp_server(server: &NewMcpServer) -> Result<ToolCatalog, String> {
    invoke("add_mcp_server", &AddServerArgs { server }).await
}

#[derive(Serialize)]
struct NameArgs<'a> {
    name: &'a str,
}

pub async fn remove_mcp_server(name: &str) -> Result<ToolCatalog, String> {
    invoke("remove_mcp_server", &NameArgs { name }).await
}

#[derive(Serialize)]
struct ItemArgs<'a> {
    kind: DraftKind,
    name: &'a str,
}

pub async fn item_removal(kind: DraftKind, name: &str) -> Result<ItemRemoval, String> {
    invoke("item_removal", &ItemArgs { kind, name }).await
}

pub async fn remove_item(kind: DraftKind, name: &str) -> Result<ItemRemoval, String> {
    invoke("remove_item", &ItemArgs { kind, name }).await
}

pub async fn installed_packs() -> Result<Vec<PackInfo>, String> {
    invoke("installed_packs", &NoArgs {}).await
}

pub async fn secrets_view() -> Result<SecretsView, String> {
    invoke("secrets_view", &NoArgs {}).await
}

#[derive(Serialize)]
struct SecretArgs<'a> {
    name: &'a str,
    value: &'a str,
    scope: SecretScope,
}

#[derive(Serialize)]
struct ScopedArgs<'a> {
    name: &'a str,
    scope: SecretScope,
}

pub async fn set_secret(
    name: &str,
    value: &str,
    scope: SecretScope,
) -> Result<SecretsView, String> {
    invoke("set_secret", &SecretArgs { name, value, scope }).await
}

pub async fn remove_secret(name: &str, scope: SecretScope) -> Result<SecretsView, String> {
    invoke("remove_secret", &ScopedArgs { name, scope }).await
}

pub async fn reveal_secret(name: &str) -> Result<String, String> {
    invoke("reveal_secret", &NameArgs { name }).await
}

pub async fn keep_env_secret(name: &str, scope: SecretScope) -> Result<SecretsView, String> {
    invoke("keep_env_secret", &ScopedArgs { name, scope }).await
}

pub async fn pack_registry() -> Result<Registry, String> {
    invoke("pack_registry", &NoArgs {}).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallArgs<'a> {
    source: &'a str,
    as_name: Option<&'a str>,
    global: bool,
}

pub async fn install_pack(
    source: &str,
    as_name: Option<&str>,
    global: bool,
) -> Result<PackChange, String> {
    invoke(
        "install_pack",
        &InstallArgs {
            source,
            as_name,
            global,
        },
    )
    .await
}

#[derive(Serialize)]
struct SourceArgs<'a> {
    source: &'a str,
}

pub async fn preview_pack(source: &str) -> Result<PackInfo, String> {
    invoke("preview_pack", &SourceArgs { source }).await
}

#[derive(Serialize)]
struct PackNameArgs<'a> {
    name: &'a str,
    global: bool,
}

pub async fn update_pack(name: &str, global: bool) -> Result<PackChange, String> {
    invoke("update_pack", &PackNameArgs { name, global }).await
}

pub async fn remove_pack(name: &str, global: bool) -> Result<PackChange, String> {
    invoke("remove_pack", &PackNameArgs { name, global }).await
}

pub async fn shot_script() -> Result<Option<ShotScript>, String> {
    invoke("shot_script", &NoArgs {}).await
}

#[derive(Serialize)]
struct ShotPrepareArgs {
    width: Option<u32>,
    height: Option<u32>,
    theme: Option<ShotTheme>,
}

pub async fn shot_prepare(
    width: Option<u32>,
    height: Option<u32>,
    theme: Option<ShotTheme>,
) -> Result<(), String> {
    invoke(
        "shot_prepare",
        &ShotPrepareArgs {
            width,
            height,
            theme,
        },
    )
    .await
}

#[derive(Serialize)]
struct ShotCaptureArgs<'a> {
    file: &'a str,
}

pub async fn shot_capture(file: &str) -> Result<String, String> {
    invoke("shot_capture", &ShotCaptureArgs { file }).await
}

#[derive(Serialize)]
struct ShotDoneArgs {
    failures: Vec<String>,
}

pub async fn shot_done(failures: Vec<String>) {
    let _: Result<(), String> = invoke("shot_done", &ShotDoneArgs { failures }).await;
}

#[derive(Serialize)]
struct ScreenshotArgs<'a> {
    file: &'a str,
}

pub async fn take_screenshot(file: &str) -> Result<String, String> {
    invoke("take_screenshot", &ScreenshotArgs { file }).await
}

#[derive(Serialize)]
struct SnapshotArgs<'a> {
    file: &'a str,
    ui: &'a loon_dive_ipc::UiState,
}

pub async fn capture_snapshot(file: &str, ui: &loon_dive_ipc::UiState) -> Result<String, String> {
    invoke("capture_snapshot", &SnapshotArgs { file, ui }).await
}

#[derive(Serialize)]
struct RevealArgs<'a> {
    path: &'a str,
}

pub async fn reveal_screenshot(path: &str) -> Result<(), String> {
    invoke("reveal_screenshot", &RevealArgs { path }).await
}

#[derive(Serialize)]
struct LinkArgs<'a> {
    url: &'a str,
}

pub async fn open_link(url: &str) -> Result<(), String> {
    invoke("open_link", &LinkArgs { url }).await
}

#[derive(Serialize)]
struct SessionArgs<'a> {
    id: &'a str,
}

pub async fn reveal_session(id: &str) -> Result<(), String> {
    invoke("reveal_session", &SessionArgs { id }).await
}

#[derive(Serialize)]
struct ProviderArgs<'a> {
    original: Option<&'a str>,
    edit: &'a ProviderEdit,
}

#[derive(Serialize)]
struct RoleArgs<'a> {
    original: Option<&'a str>,
    edit: &'a RoleEdit,
}

#[derive(Serialize)]
struct PriceArgs<'a> {
    original: Option<&'a str>,
    edit: &'a PriceEdit,
}

#[derive(Serialize)]
struct RoleNameArgs<'a> {
    role: &'a str,
}

#[derive(Serialize)]
struct ModelArgs<'a> {
    model: &'a str,
}

#[derive(Serialize)]
struct StorageArgs<'a> {
    edit: &'a StorageEdit,
}

pub async fn storage_view() -> Result<StorageView, String> {
    invoke("storage_view", &NoArgs {}).await
}

pub async fn save_storage(edit: &StorageEdit) -> Result<StorageView, String> {
    invoke("save_storage", &StorageArgs { edit }).await
}

pub async fn probe_storage(edit: &StorageEdit) -> Result<StorageProbe, String> {
    invoke("probe_storage", &StorageArgs { edit }).await
}

pub async fn probe_postgres() -> Result<PostgresProbe, String> {
    invoke("probe_postgres", &NoArgs {}).await
}

pub async fn reveal_data_dir() -> Result<(), String> {
    invoke("reveal_data_dir", &NoArgs {}).await
}

pub async fn pick_data_dir() -> Result<Option<String>, String> {
    invoke("pick_data_dir", &NoArgs {}).await
}

pub async fn models_view() -> Result<ModelsView, String> {
    invoke("models_view", &NoArgs {}).await
}

pub async fn save_provider(
    original: Option<&str>,
    edit: &ProviderEdit,
) -> Result<ModelsView, String> {
    invoke("save_provider", &ProviderArgs { original, edit }).await
}

pub async fn move_provider_key(name: &str) -> Result<ModelsView, String> {
    invoke("move_provider_key", &NameArgs { name }).await
}

pub async fn remove_provider(name: &str) -> Result<ModelsView, String> {
    invoke("remove_provider", &NameArgs { name }).await
}

pub async fn save_role(original: Option<&str>, edit: &RoleEdit) -> Result<ModelsView, String> {
    invoke("save_role", &RoleArgs { original, edit }).await
}

pub async fn remove_role(role: &str) -> Result<ModelsView, String> {
    invoke("remove_role", &RoleNameArgs { role }).await
}

pub async fn save_price(original: Option<&str>, edit: &PriceEdit) -> Result<ModelsView, String> {
    invoke("save_price", &PriceArgs { original, edit }).await
}

pub async fn remove_price(model: &str) -> Result<ModelsView, String> {
    invoke("remove_price", &ModelArgs { model }).await
}

pub async fn fetch_prices() -> Result<PricesFetched, String> {
    invoke("fetch_prices", &NoArgs {}).await
}

pub async fn probe_provider(
    original: Option<&str>,
    edit: &ProviderEdit,
) -> Result<ProviderProbe, String> {
    invoke("probe_provider", &ProviderArgs { original, edit }).await
}

pub async fn provider_models(name: &str) -> Result<Vec<String>, String> {
    invoke("provider_models", &NameArgs { name }).await
}

#[derive(Serialize)]
struct ProviderModelArgs<'a> {
    provider: &'a str,
    model: &'a str,
}

pub async fn model_takes_images(provider: &str, model: &str) -> Result<Option<bool>, String> {
    invoke("model_takes_images", &ProviderModelArgs { provider, model }).await
}

pub async fn is_fullscreen() -> Result<bool, String> {
    invoke("plugin:window|is_fullscreen", &NoArgs {}).await
}

pub async fn window_command(command: &str) -> Result<(), String> {
    invoke(&format!("plugin:window|{command}"), &NoArgs {}).await
}

#[derive(Serialize)]
struct BlobArgs<'a> {
    blob: &'a str,
}

thread_local! {
    static FILE_DATA: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub async fn file_data(blob: &str) -> Result<String, String> {
    if let Some(url) = FILE_DATA.with(|cache| cache.borrow().get(blob).cloned()) {
        return Ok(url);
    }
    let url: String = invoke("file_data", &BlobArgs { blob }).await?;
    FILE_DATA.with(|cache| cache.borrow_mut().insert(blob.to_string(), url.clone()));
    Ok(url)
}

#[derive(Serialize)]
struct AttachArgs<'a> {
    name: &'a str,
    data: &'a str,
}

pub async fn attach_image(name: &str, data: &str) -> Result<loon_dive_ipc::AttachedImage, String> {
    invoke("attach_image", &AttachArgs { name, data }).await
}

pub async fn open_file(blob: &str) -> Result<(), String> {
    invoke("open_file", &BlobArgs { blob }).await
}

pub async fn reveal_file(blob: &str) -> Result<(), String> {
    invoke("reveal_file", &BlobArgs { blob }).await
}

pub async fn copy_file(blob: &str) -> Result<(), String> {
    invoke("copy_file", &BlobArgs { blob }).await
}

#[derive(Serialize)]
struct TextArgs<'a> {
    text: &'a str,
}

pub async fn copy_text(text: &str) -> Result<(), String> {
    invoke("copy_text", &TextArgs { text }).await
}
