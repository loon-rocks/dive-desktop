use loon_dive_ipc::{
    ActivityItem, AgentInfo, AgentSummary, ConfigInfo, DraftEvent, DraftOpened, DraftStart,
    McpConnection, ModelsView, NewMcpServer, PackChange, PackInfo, PlanBrowse, PlanView, PriceEdit,
    ProviderEdit, ProviderProbe, Registry, RoleEdit, RunEvent, SecretScope, SecretsView,
    SendResult, Settings, ShotScript, ShotTheme, ThreadSummary, ThreadView, ToolCatalog, TryResult,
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
    let args = serde_wasm_bindgen::to_value(args).map_err(|error| error.to_string())?;
    let value = tauri_invoke(command, args).await.map_err(describe)?;
    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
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
    serde_wasm_bindgen::from_value(result?).map_err(|error| error.to_string())
}

fn set(args: &js_sys::Object, key: &str, value: Option<&str>) {
    let value = value.map(JsValue::from_str).unwrap_or(JsValue::NULL);
    let _ = js_sys::Reflect::set(args, &JsValue::from_str(key), &value);
}

pub async fn send_message(
    thread: Option<&str>,
    agent: Option<&str>,
    draft: Option<&loon_dive_ipc::DraftStart>,
    message: &str,
    on_event: impl Fn(RunEvent) + 'static,
) -> Result<SendResult, String> {
    let args = js_sys::Object::new();
    set(&args, "thread", thread);
    set(&args, "agent", agent);
    set(&args, "message", Some(message));
    let draft = draft
        .map(|draft| draft.serialize(&serde_wasm_bindgen::Serializer::json_compatible()))
        .transpose()
        .map_err(|error| error.to_string())?
        .unwrap_or(JsValue::NULL);
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("draft"), &draft);
    invoke_streaming("send_message", args, on_event).await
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

pub async fn threads() -> Result<Vec<ThreadSummary>, String> {
    invoke("threads", &NoArgs {}).await
}

pub async fn thread(id: &str) -> Result<ThreadView, String> {
    invoke("thread", &IdArgs { id }).await
}

pub async fn delete_thread(id: &str) -> Result<(), String> {
    invoke("delete_thread", &IdArgs { id }).await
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

pub async fn draft_open(
    start: &DraftStart,
    on_event: impl Fn(DraftEvent) + 'static,
) -> Result<DraftOpened, String> {
    let channel = Channel::new();
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        if let Ok(event) = serde_wasm_bindgen::from_value::<DraftEvent>(message) {
            on_event(event);
        }
    });
    channel.set_onmessage(handler.as_ref().unchecked_ref());
    handler.forget();
    let args = js_sys::Object::new();
    let start = serde_wasm_bindgen::to_value(start).map_err(|error| error.to_string())?;
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("start"), &start);
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("channel"), &channel);
    let value = tauri_invoke("draft_open", args.into())
        .await
        .map_err(describe)?;
    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

#[derive(Serialize)]
struct MessageArgs<'a> {
    message: &'a str,
}

pub async fn draft_send(message: &str) -> Result<loon_dive_ipc::SendResult, String> {
    invoke("draft_send", &MessageArgs { message }).await
}

#[derive(Serialize)]
struct SaveArgs {
    choice: Option<loon_dive_ipc::SaveChoice>,
}

pub async fn draft_save(choice: Option<loon_dive_ipc::SaveChoice>) -> Result<String, String> {
    invoke("draft_save", &SaveArgs { choice }).await
}

pub async fn draft_discard() -> Result<Option<String>, String> {
    invoke("draft_discard", &NoArgs {}).await
}

#[derive(Serialize)]
struct ApprovalArgs {
    id: u64,
    approve: bool,
    value: Option<serde_json::Value>,
}

pub async fn draft_answer(
    id: u64,
    approve: bool,
    value: Option<serde_json::Value>,
) -> Result<bool, String> {
    invoke("draft_answer", &ApprovalArgs { id, approve, value }).await
}

pub async fn draft_delete() -> Result<(), String> {
    invoke("draft_delete", &NoArgs {}).await
}

pub async fn draft_close() -> Result<(), String> {
    invoke("draft_close", &NoArgs {}).await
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
struct ThreadArgs<'a> {
    id: &'a str,
}

pub async fn reveal_thread(id: &str) -> Result<(), String> {
    invoke("reveal_thread", &ThreadArgs { id }).await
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

pub async fn probe_provider(
    original: Option<&str>,
    edit: &ProviderEdit,
) -> Result<ProviderProbe, String> {
    invoke("probe_provider", &ProviderArgs { original, edit }).await
}

pub async fn provider_models(name: &str) -> Result<Vec<String>, String> {
    invoke("provider_models", &NameArgs { name }).await
}

pub async fn window_command(command: &str) -> Result<(), String> {
    invoke(&format!("plugin:window|{command}"), &NoArgs {}).await
}
