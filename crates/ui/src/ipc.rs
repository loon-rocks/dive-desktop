use loon_dive_ipc::{Settings, WorkspaceState};
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

async fn invoke<A: Serialize, T: DeserializeOwned>(command: &str, args: &A) -> Result<T, String> {
    let args = serde_wasm_bindgen::to_value(args).map_err(|error| error.to_string())?;
    let value = tauri_invoke(command, args)
        .await
        .map_err(|error| error.as_string().unwrap_or_else(|| format!("{error:?}")))?;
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
