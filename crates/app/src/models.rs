use anyhow::{bail, Result};
use dive_config::{ModelKind, ProviderKind};
use dive_runtime::ops::models::{self as ops, Layers, Origin};
use dive_runtime::runtime::Workspace;
use dive_runtime::secrets::{self, Secrets};
use loon_dive_ipc::{
    EntryOrigin, FallbackItem, KeyState, ModelType, ModelsView, PriceEdit, PriceItem,
    PriceTierItem, ProviderEdit, ProviderItem, ProviderProbe, ProviderType, RoleEdit, RoleItem,
    STANDARD_ROLES,
};
use std::path::Path;

fn origin(origin: Origin) -> EntryOrigin {
    match origin {
        Origin::Workspace => EntryOrigin::Workspace,
        Origin::Global => EntryOrigin::Global,
    }
}

pub fn provider_type(kind: ProviderKind) -> ProviderType {
    match kind {
        ProviderKind::Anthropic => ProviderType::Anthropic,
        ProviderKind::Openai => ProviderType::Openai,
        ProviderKind::OpenaiCompat => ProviderType::OpenaiCompat,
        ProviderKind::Systemone => ProviderType::Systemone,
        ProviderKind::Bedrock => ProviderType::Bedrock,
        ProviderKind::Gemini => ProviderType::Gemini,
    }
}

pub fn model_type(kind: ModelKind) -> ModelType {
    match kind {
        ModelKind::Chat => ModelType::Chat,
        ModelKind::Decision => ModelType::Decision,
        ModelKind::Image => ModelType::Image,
    }
}

fn model_kind(kind: ModelType) -> ModelKind {
    match kind {
        ModelType::Chat => ModelKind::Chat,
        ModelType::Decision => ModelKind::Decision,
        ModelType::Image => ModelKind::Image,
    }
}

fn provider_kind(kind: ProviderType) -> ProviderKind {
    match kind {
        ProviderType::Anthropic => ProviderKind::Anthropic,
        ProviderType::Openai => ProviderKind::Openai,
        ProviderType::OpenaiCompat => ProviderKind::OpenaiCompat,
        ProviderType::Systemone => ProviderKind::Systemone,
        ProviderType::Bedrock => ProviderKind::Bedrock,
        ProviderType::Gemini => ProviderKind::Gemini,
    }
}

fn fallback(fallback: &FallbackItem) -> ops::Fallback {
    ops::Fallback {
        provider: fallback.provider.clone(),
        model: fallback.model.clone(),
        temperature: fallback.temperature,
        images: fallback.images,
    }
}

pub fn view(root: &Path) -> ModelsView {
    let workspace = Workspace::new(root);
    let layers = Layers::of(&workspace);
    let view = ops::view(&workspace, &Secrets::system());
    ModelsView {
        file: crate::workspace::abbreviate(&view.file),
        global_file: crate::workspace::abbreviate(&layers.global),
        global_workspace: view.global_workspace,
        blocked: view.blocked,
        providers: view
            .providers
            .into_iter()
            .map(|provider| ProviderItem {
                name: provider.name,
                kind: provider_type(provider.kind),
                api_key: match provider.key {
                    ops::KeyState::InFile => None,
                    _ => provider.api_key,
                },
                key_names: provider.key_names,
                key: match provider.key {
                    ops::KeyState::None => KeyState::None,
                    ops::KeyState::Set => KeyState::Set,
                    ops::KeyState::InEnv => KeyState::InEnv,
                    ops::KeyState::Missing => KeyState::Missing,
                    ops::KeyState::InFile => KeyState::InFile,
                    ops::KeyState::Unreadable => KeyState::Unreadable,
                },
                base_url: provider.base_url,
                origin: origin(provider.origin),
                used_by: provider.used_by,
            })
            .collect(),
        roles: view
            .roles
            .into_iter()
            .map(|role| RoleItem {
                role: role.role,
                standard: role.standard,
                provider: role.provider,
                model: role.model,
                temperature: role.temperature,
                fallbacks: role
                    .fallbacks
                    .into_iter()
                    .map(|f| FallbackItem {
                        provider: f.provider,
                        model: f.model,
                        temperature: f.temperature,
                        images: f.images,
                    })
                    .collect(),
                kind: role.kind.map(model_type),
                description: role.description,
                images: role.images,
                origin: origin(role.origin),
            })
            .collect(),
        pricing: view
            .pricing
            .into_iter()
            .map(|price| PriceItem {
                model: price.model,
                input: price.input,
                output: price.output,
                output_image: price.output_image,
                cache_write: price.cache_write,
                cache_read: price.cache_read,
                tiers: price
                    .tiers
                    .into_iter()
                    .map(|tier| PriceTierItem {
                        above: tier.above,
                        input: tier.input,
                        output: tier.output,
                        cache_write: tier.cache_write,
                        cache_read: tier.cache_read,
                    })
                    .collect(),
                fetched: price.source.as_deref() == Some(ops::CATALOG_SOURCE),
                origin: origin(price.origin),
                used_by: price.used_by,
            })
            .collect(),
        unpriced: view.unpriced,
        problems: view.problems,
        builtin_descriptions: STANDARD_ROLES
            .iter()
            .filter_map(|role| {
                dive_config::builtin_description(role)
                    .map(|text| (role.to_string(), text.to_string()))
            })
            .collect(),
    }
}

fn is_env_name(name: &str) -> bool {
    dive_core::secrets::is_secret_name(name)
}

fn provider_edit(edit: &ProviderEdit) -> Result<ops::ProviderEdit> {
    let key_name = edit
        .key_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    if let Some(name) = key_name {
        if !is_env_name(name) {
            bail!("{name} isn't a variable name: use letters, digits and underscores");
        }
    }
    Ok(ops::ProviderEdit {
        name: edit.name.trim().to_string(),
        kind: provider_kind(edit.kind),
        api_key: key_name.map(|name| format!("${{{name}}}")),
        base_url: edit.base_url.clone(),
        region: None,
        profile: None,
    })
}

pub fn save_provider(root: &Path, original: Option<&str>, edit: &ProviderEdit) -> Result<()> {
    let workspace = Workspace::new(root);
    let mut change = provider_edit(edit)?;
    let value = edit.key_value.as_deref().filter(|value| !value.is_empty());
    let name = edit
        .key_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    match (value, name) {
        (Some(_), None) => bail!("give the key a variable name, such as ANTHROPIC_API_KEY"),
        (Some(value), Some(name)) => {
            secrets::set(
                &Secrets::system(),
                &workspace,
                name,
                value,
                crate::secrets::scope_in(root, loon_dive_ipc::SecretScope::Project),
            )?;
        }
        (None, _) => {
            if let Some(key) = key_in_file(&workspace, original) {
                change.api_key = Some(key);
            }
        }
    }
    ops::save_provider(&workspace, original, &change)
}

pub fn key_name_for(name: &str, kind: ProviderType) -> String {
    kind.key_name().map(str::to_string).unwrap_or_else(|| {
        let base: String = name
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect();
        format!("{base}_API_KEY")
    })
}

pub fn move_key(root: &Path, name: &str) -> Result<String> {
    let workspace = Workspace::new(root);
    let current = ops::view(&workspace, &Secrets::system());
    let Some(provider) = current.providers.iter().find(|p| p.name == name) else {
        bail!("{name} isn't a configured provider");
    };
    if provider.key != ops::KeyState::InFile {
        bail!("{name}'s key isn't written into the config file");
    }
    if provider.origin == Origin::Global && !current.global_workspace {
        bail!("{name} comes from the global config; open the default workspace to move its key");
    }
    let Some(value) = provider.api_key.clone() else {
        bail!("{name} has no key to move");
    };
    let key_name = key_name_for(name, provider_type(provider.kind));
    secrets::set(
        &Secrets::system(),
        &workspace,
        &key_name,
        &value,
        crate::secrets::scope_in(root, loon_dive_ipc::SecretScope::Project),
    )?;
    ops::save_provider(
        &workspace,
        Some(name),
        &ops::ProviderEdit {
            name: provider.name.clone(),
            kind: provider.kind,
            api_key: Some(format!("${{{key_name}}}")),
            base_url: provider.base_url.clone(),
            region: provider.region.clone(),
            profile: provider.profile.clone(),
        },
    )?;
    Ok(key_name)
}

pub fn remove_provider(root: &Path, name: &str) -> Result<()> {
    ops::remove_provider(&Workspace::new(root), name)
}

pub fn save_role(root: &Path, original: Option<&str>, edit: &RoleEdit) -> Result<()> {
    ops::save_role(
        &Workspace::new(root),
        original,
        &ops::RoleEdit {
            kind: edit.kind.map(model_kind),
            role: edit.role.trim().to_string(),
            provider: edit.provider.clone(),
            model: edit.model.clone(),
            temperature: edit.temperature,
            description: edit.description.clone(),
            fallbacks: edit.fallbacks.iter().map(fallback).collect(),
            images: edit.images,
        },
    )
}

pub fn remove_role(root: &Path, role: &str) -> Result<()> {
    ops::remove_role(&Workspace::new(root), role)
}

pub fn save_price(root: &Path, original: Option<&str>, edit: &PriceEdit) -> Result<()> {
    ops::save_price(
        &Workspace::new(root),
        original,
        &ops::PriceEdit {
            model: edit.model.clone(),
            input: edit.input,
            output: edit.output,
            output_image: edit.output_image,
            cache_write: edit.cache_write,
            cache_read: edit.cache_read,
            tiers: edit.tiers.as_ref().map(|tiers| {
                tiers
                    .iter()
                    .map(|tier| dive_config::PriceTier {
                        above: tier.above,
                        input: tier.input,
                        output: tier.output,
                        cache_write: tier.cache_write,
                        cache_read: tier.cache_read,
                    })
                    .collect()
            }),
        },
    )
}

pub async fn fill_prices(root: &Path, refresh: bool) -> Result<ops::PriceFill> {
    ops::fill_prices(&Workspace::new(root), &Secrets::system(), refresh).await
}

pub fn remove_price(root: &Path, model: &str) -> Result<()> {
    ops::remove_price(&Workspace::new(root), model)
}

fn key_in_file(workspace: &Workspace, original: Option<&str>) -> Option<String> {
    let original = original?;
    ops::view(workspace, &Secrets::system())
        .providers
        .into_iter()
        .find(|provider| provider.name == original && provider.key == ops::KeyState::InFile)
        .and_then(|provider| provider.api_key)
}

pub async fn probe(
    root: &Path,
    original: Option<&str>,
    edit: &ProviderEdit,
) -> Result<ProviderProbe> {
    let workspace = Workspace::new(root);
    let mut change = provider_edit(edit)?;
    if let Some(value) = edit.key_value.as_deref().filter(|value| !value.is_empty()) {
        change.api_key = Some(value.to_string());
    } else if let Some(key) = key_in_file(&workspace, original) {
        change.api_key = Some(key);
    }
    let probe = ops::probe(&workspace, &Secrets::system(), &change).await;
    Ok(ProviderProbe {
        ok: probe.ok,
        listed: probe.listed,
        models: probe.models,
        millis: probe.millis,
        error: probe.error,
    })
}

static CATALOG: tokio::sync::OnceCell<ops::Catalog> = tokio::sync::OnceCell::const_new();

pub async fn model_takes_images(root: &Path, provider: &str, model: &str) -> Result<Option<bool>> {
    let catalog = CATALOG.get_or_try_init(ops::Catalog::fetch).await?;
    let workspace = Workspace::new(root);
    let current = ops::view(&workspace, &Secrets::system());
    Ok(ops::model_takes_images(catalog, &current, provider, model))
}

pub async fn provider_models(root: &Path, name: &str) -> Result<Vec<String>> {
    let current = view(root);
    let Some(provider) = current.provider(name) else {
        bail!("{name} isn't a configured provider");
    };
    let edit = ProviderEdit {
        name: provider.name.clone(),
        kind: provider.kind,
        base_url: provider.base_url.clone(),
        key_name: provider.key_names.first().cloned(),
        key_value: None,
    };
    let probe = probe(root, Some(name), &edit).await?;
    match probe.error {
        Some(error) if !probe.ok => bail!(error),
        _ => Ok(probe.models),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_types_map_both_ways() {
        for kind in [
            ProviderType::Anthropic,
            ProviderType::Openai,
            ProviderType::OpenaiCompat,
            ProviderType::Systemone,
            ProviderType::Bedrock,
        ] {
            assert_eq!(provider_type(provider_kind(kind)), kind);
        }
    }

    #[test]
    fn moved_keys_are_named_after_the_provider_type_or_name() {
        assert_eq!(
            key_name_for("anthropic", ProviderType::Anthropic),
            "ANTHROPIC_API_KEY"
        );
        assert_eq!(
            key_name_for("my-local", ProviderType::OpenaiCompat),
            "MY_LOCAL_API_KEY"
        );
    }

    #[test]
    fn a_key_name_becomes_a_reference_and_bad_names_are_refused() {
        let edit = ProviderEdit {
            name: " anthropic ".to_string(),
            kind: ProviderType::Anthropic,
            base_url: None,
            key_name: Some("ANTHROPIC_API_KEY".to_string()),
            key_value: Some("sk".to_string()),
        };
        let change = provider_edit(&edit).unwrap();
        assert_eq!(change.name, "anthropic");
        assert_eq!(change.api_key.as_deref(), Some("${ANTHROPIC_API_KEY}"));
        let bad = ProviderEdit {
            key_name: Some("not a name".to_string()),
            ..edit
        };
        assert!(provider_edit(&bad).is_err());
    }
}
