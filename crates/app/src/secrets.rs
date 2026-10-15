use anyhow::Result;
use graph_runtime::runtime::Workspace;
use graph_runtime::secrets::{self, SecretStatus, Secrets};
use loon_dive_ipc::{SecretItem, SecretState, SecretsView};
use std::path::Path;

fn state(status: &SecretStatus) -> SecretState {
    match status {
        SecretStatus::Env => SecretState::Env,
        SecretStatus::Store => SecretState::Store,
        SecretStatus::EnvShadowsStore => SecretState::EnvShadowsStore,
        SecretStatus::Missing => SecretState::Missing,
    }
}

fn home_relative(text: &str) -> String {
    match dirs::home_dir() {
        Some(home) => text.replace(&format!("{}/", home.display()), "~/"),
        None => text.to_string(),
    }
}

pub fn view(root: &Path) -> SecretsView {
    let workspace = Workspace::new(root);
    let system = Secrets::system();
    let listed = secrets::list(&workspace, &system);
    let items = listed
        .secrets
        .iter()
        .map(|entry| {
            let detail = secrets::show(&workspace, &system, &entry.name).ok();
            SecretItem {
                name: entry.name.clone(),
                state: state(&entry.status),
                used_by: entry
                    .references
                    .iter()
                    .map(|r| home_relative(&r.describe()))
                    .collect(),
                env_value: detail.as_ref().and_then(|d| d.env_value.clone()),
                store_value: detail.and_then(|d| d.store_value),
            }
        })
        .collect();
    SecretsView {
        secrets: items,
        store_available: listed.store.available,
        store_reason: listed.store.reason.clone(),
        problems: listed.problems,
    }
}

pub fn set(name: &str, value: &str) -> Result<bool> {
    Ok(secrets::set(&Secrets::system(), name, value)?.shadowed_by_env)
}

pub fn remove(name: &str) -> Result<bool> {
    Ok(secrets::remove(&Secrets::system(), name)?.removed)
}
