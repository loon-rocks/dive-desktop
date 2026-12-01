use anyhow::{bail, Result};
use dive_core::secrets::references::Reference;
use dive_runtime::runtime::Workspace;
use dive_runtime::secrets::{self, Layer, SecretScope as Scope, SecretStatus, Secrets};
use loon_dive_ipc::{SecretItem, SecretLayer, SecretScope, SecretState, SecretUse, SecretsView};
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

fn secret_use(root: &Path, reference: &Reference) -> SecretUse {
    let file = Path::new(&reference.file);
    let (owner, pack, field) = match &reference.pack {
        Some(pack) => (pack.clone(), true, reference.field.clone()),
        None if reference.field.starts_with("env.") => (
            file.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| reference.file.clone()),
            false,
            reference.field.clone(),
        ),
        None => {
            let parts: Vec<&str> = reference.field.splitn(3, '.').collect();
            match parts.as_slice() {
                [kind, name, rest] => (format!("{kind}.{name}"), false, rest.to_string()),
                _ => (reference.field.clone(), false, String::new()),
            }
        }
    };
    SecretUse {
        owner,
        pack,
        field,
        scope: if file.starts_with(root) {
            "project"
        } else {
            "global"
        }
        .to_string(),
        file: home_relative(&reference.file),
    }
}

fn layer(layer: Layer) -> SecretLayer {
    match layer {
        Layer::Env => SecretLayer::Env,
        Layer::Project => SecretLayer::Project,
        Layer::Shared => SecretLayer::Shared,
    }
}

pub fn is_global(root: &Path) -> bool {
    dive_runtime::ops::models::Layers::of(&Workspace::new(root)).global_workspace
}

pub fn scope_in(root: &Path, requested: SecretScope) -> Scope {
    match (is_global(root), requested) {
        (true, _) | (false, SecretScope::Shared) => Scope::Shared,
        (false, SecretScope::Project) => Scope::Project,
    }
}

pub fn view(root: &Path) -> SecretsView {
    let workspace = Workspace::new(root);
    let system = Secrets::system();
    let listed = secrets::list(&workspace, &system);
    let items = listed
        .secrets
        .iter()
        .map(|entry| SecretItem {
            name: entry.name.clone(),
            description: entry.description.clone(),
            state: state(&entry.status),
            used_by: entry
                .references
                .iter()
                .map(|r| secret_use(root, r))
                .collect(),
            in_use: entry.in_use.map(layer),
            read_error: entry.read_error.clone(),
            env_value: entry.env_value.clone(),
            project_value: entry.project_value.clone(),
            shared_value: entry.shared_value.clone(),
        })
        .collect();
    SecretsView {
        secrets: items,
        store_available: listed.store.available,
        store_reason: listed.store.reason.clone(),
        problems: listed.problems,
        project: listed.project,
        root: home_relative(&root.display().to_string()),
        global: is_global(root),
        isolated: listed.isolated,
    }
}

pub fn set(root: &Path, name: &str, value: &str, to: SecretScope) -> Result<()> {
    secrets::set(
        &Secrets::system(),
        &Workspace::new(root),
        name,
        value,
        scope_in(root, to),
    )?;
    Ok(())
}

pub fn remove(root: &Path, name: &str, from: SecretScope) -> Result<bool> {
    Ok(secrets::remove(
        &Secrets::system(),
        &Workspace::new(root),
        name,
        scope_in(root, from),
    )?
    .removed)
}

pub fn reveal(root: &Path, name: &str) -> Option<String> {
    secrets::reveal(&Secrets::system(), &Workspace::new(root), name)
}

pub fn keep_env(root: &Path, name: &str, to: SecretScope) -> Result<()> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => set(root, name, &value, to),
        _ => bail!("{name} isn't set in the environment"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(file: &str, field: &str, pack: Option<&str>) -> Reference {
        Reference {
            name: "TOKEN".to_string(),
            kind: dive_core::secrets::references::ReferenceKind::Config,
            file: file.to_string(),
            field: field.to_string(),
            pack: pack.map(str::to_string),
            has_default: false,
            description: None,
        }
    }

    #[test]
    fn uses_name_the_owner_field_and_scope() {
        let root = Path::new("/work/app");
        let config = secret_use(
            root,
            &reference(
                "/work/app/.dive/config.toml",
                "mcp.linear.headers.Authorization",
                None,
            ),
        );
        assert_eq!(
            (
                config.owner.as_str(),
                config.field.as_str(),
                config.scope.as_str()
            ),
            ("mcp.linear", "headers.Authorization", "project")
        );
        let pack = secret_use(
            root,
            &reference("/elsewhere/slack/pack.toml", "requires.env", Some("slack")),
        );
        assert!(pack.pack);
        assert_eq!(
            (pack.owner.as_str(), pack.scope.as_str()),
            ("slack", "global")
        );
        let tool = secret_use(
            root,
            &reference("/work/app/.dive/tools/post.toml", "env.KEY", None),
        );
        assert_eq!(
            (tool.owner.as_str(), tool.field.as_str()),
            ("post", "env.KEY")
        );
    }
}
