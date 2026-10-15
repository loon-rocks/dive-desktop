use loon_dive_ipc::{ActivityItem, RunEvent, Settings, WorkspaceState};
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

pub async fn smoke_run(message: &str, on_event: impl Fn(RunEvent) + 'static) -> Result<(), String> {
    let channel = Channel::new();
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        if let Ok(event) = serde_wasm_bindgen::from_value::<RunEvent>(message) {
            on_event(event);
        }
    });
    channel.set_onmessage(handler.as_ref().unchecked_ref());
    let args = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &args,
        &JsValue::from_str("message"),
        &JsValue::from_str(message),
    );
    let _ = js_sys::Reflect::set(&args, &JsValue::from_str("channel"), &channel);
    let result = tauri_invoke("smoke_run", args.into())
        .await
        .map(|_| ())
        .map_err(describe);
    handler.forget();
    result
}

#[derive(Serialize)]
struct StopArgs {
    id: u64,
}

pub async fn stop_run(id: u64) -> Result<bool, String> {
    invoke("stop_run", &StopArgs { id }).await
}
