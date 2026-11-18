use dive_runtime::runtime::{config_notices, load_config, Runtime, Workspace};
use loon_dive_ipc::{ConfigInfo, LayerInfo, ProviderInfo, RoleInfo};
use std::path::Path;

pub fn kind_label(kind: &dive_config::ProviderKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{kind:?}").to_lowercase())
}

pub fn info(runtime: &Runtime, root: &Path) -> ConfigInfo {
    let config = &runtime.config;
    let roles = config
        .models
        .iter()
        .map(|(role, choice)| RoleInfo {
            role: role.to_string(),
            provider: choice.provider.clone(),
            model: choice.model.clone(),
            description: choice.description.clone(),
            fallbacks: choice
                .fallbacks
                .iter()
                .map(|fallback| format!("{}/{}", fallback.provider, fallback.model))
                .collect(),
        })
        .collect();
    let providers = config
        .providers
        .iter()
        .map(|(name, provider)| ProviderInfo {
            name: name.clone(),
            kind: kind_label(&provider.kind),
            base_url: provider.base_url.clone(),
            missing: provider
                .missing_env
                .iter()
                .map(|missing| missing.var.clone())
                .collect(),
        })
        .collect();
    let workspace = Workspace::new(root);
    let loaded = load_config(&workspace).ok();
    let read = workspace.layers();
    let layers = workspace
        .config_paths()
        .into_iter()
        .map(|path| {
            let ignored = !read.contains(&path);
            let full = dive_config::expand_tilde(&path);
            let full = if full.is_relative() {
                root.join(&full)
            } else {
                full
            };
            let version = loaded.as_ref().and_then(|loaded| {
                loaded
                    .layers
                    .iter()
                    .find(|layer| layer.path == full || root.join(&layer.path) == full)
                    .map(|layer| layer.version)
            });
            LayerInfo {
                path: crate::workspace::abbreviate(&full),
                exists: full.exists(),
                version,
                ignored,
            }
        })
        .collect();
    ConfigInfo {
        roles,
        providers,
        layers,
        notices: loaded.as_ref().map(config_notices).unwrap_or_default(),
        data_dir: crate::workspace::abbreviate(&dive_config::expand_tilde(
            &config.settings.data_dir,
        )),
        isolated: (!workspace.is_global()).then(|| workspace.is_isolated()),
    }
}
