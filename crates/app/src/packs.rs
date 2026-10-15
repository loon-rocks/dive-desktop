use graph_runtime::ops::pack::{self as ops, AddRequest, LayerChoice, PackError};
use graph_runtime::packs::RequirementReport;
use graph_runtime::runtime::Runtime;
use graph_runtime::runtime::Workspace;
use loon_dive_ipc::{AvailablePack, PackChange, PackInfo, Registry, Requirements};
use std::collections::BTreeSet;
use std::path::Path;

pub fn installed(runtime: &Runtime) -> Vec<PackInfo> {
    let servers: BTreeSet<String> = runtime.config.mcp.keys().cloned().collect();
    let mut packs: Vec<PackInfo> = runtime
        .packs
        .packs
        .iter()
        .map(|pack| {
            let loaded = &pack.loaded;
            let manifest = &loaded.manifest;
            let requires = &manifest.requires;
            PackInfo {
                name: pack.name().to_string(),
                description: manifest.description.clone(),
                layer: graph_core::packs::layer_label(loaded.source.layer).to_string(),
                tag: pack.lock.tag.clone(),
                git: pack.entry.git.clone(),
                official: pack.entry.git == graph_config::pack::DEFAULT_REPO,
                modified: pack.modified(),
                license: manifest.license.clone(),
                homepage: manifest.homepage.clone(),
                dir: crate::workspace::abbreviate(&loaded.source.dir),
                requires: Requirements {
                    graph: requires.graph.clone(),
                    os: requires.os.clone(),
                    binaries: requires.binaries.clone(),
                    env: requires.env.clone(),
                    mcp: requires.mcp.keys().cloned().collect(),
                },
                unmet: RequirementReport::of(loaded, &servers).unmet,
                tools: loaded
                    .tools
                    .iter()
                    .map(|t| format!("{}__tool__{}", pack.name(), t.name))
                    .collect(),
                plans: loaded.plans.iter().map(|p| p.identifier.clone()).collect(),
                agents: loaded.agents.iter().map(|a| a.name.clone()).collect(),
            }
        })
        .collect();
    packs.sort_by(|a, b| a.name.cmp(&b.name));
    packs
}

pub fn newest_by_pack(tags: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    let mut newest: std::collections::BTreeMap<String, (semver::Version, String)> =
        Default::default();
    for tag in tags {
        let Some((pack, version)) = tag.rsplit_once('/') else {
            continue;
        };
        let Ok(parsed) = semver::Version::parse(version.trim_start_matches('v')) else {
            continue;
        };
        let entry = newest
            .entry(pack.to_string())
            .or_insert((parsed.clone(), version.to_string()));
        if parsed > entry.0 {
            *entry = (parsed, version.to_string());
        }
    }
    newest
        .into_iter()
        .map(|(pack, (_, version))| (pack, version))
        .collect()
}

pub fn registry(installed: &[PackInfo], root: &Path) -> Registry {
    let url = graph_runtime::packs::git::remote_url(graph_config::pack::DEFAULT_REPO);
    let project_available = root.join(".graph").is_dir();
    match graph_runtime::packs::git::ls_remote(&url) {
        Ok(refs) => Registry {
            packs: newest_by_pack(refs.tags.into_keys())
                .into_iter()
                .map(|(name, newest)| AvailablePack {
                    installed: installed.iter().any(|p| p.name == name && p.official),
                    name,
                    newest,
                })
                .collect(),
            error: None,
            project_available,
        },
        Err(error) => Registry {
            packs: Vec::new(),
            error: Some(error),
            project_available,
        },
    }
}

fn describe(error: PackError) -> String {
    let problems = error.problems().to_vec();
    if problems.is_empty() {
        format!("{error:#}")
    } else {
        format!("{error}\n- {}", problems.join("\n- "))
    }
}

fn choice(root: &Path, global: bool) -> LayerChoice {
    LayerChoice {
        global,
        dir: (!global).then(|| root.join(".graph")),
    }
}

pub fn install(root: &Path, source: &str, global: bool) -> Result<PackChange, String> {
    let workspace = Workspace::new(root);
    let layer = ops::target(&workspace, &choice(root, global)).map_err(|e| format!("{e:#}"))?;
    let request = AddRequest {
        source: source.trim().to_string(),
        ..Default::default()
    };
    let installed = ops::add(&layer, &request).map_err(describe)?;
    Ok(PackChange {
        summary: format!(
            "Installed {} {} into the {} layer",
            installed.name,
            installed
                .tag
                .as_deref()
                .map(|t| t.rsplit('/').next().unwrap_or(t))
                .unwrap_or(&installed.reference),
            installed.layer
        ),
        name: installed.name,
        unmet: installed.unmet,
        warnings: installed.warnings,
        snippets: installed.mcp_snippets,
    })
}

pub fn update(root: &Path, name: &str, global: bool) -> Result<PackChange, String> {
    let workspace = Workspace::new(root);
    let layer = ops::target(&workspace, &choice(root, global)).map_err(|e| format!("{e:#}"))?;
    let updates = ops::update(&layer, &[name.to_string()], false).map_err(|e| format!("{e:#}"))?;
    if let Some(error) = updates.error {
        return Err(error);
    }
    let pack = updates.packs.into_iter().find(|p| p.name == name);
    Ok(match pack {
        Some(pack) => PackChange {
            name: pack.name,
            summary: pack.summary,
            unmet: pack.unmet,
            warnings: pack.problems,
            snippets: pack.mcp_snippets,
        },
        None => PackChange {
            name: name.to_string(),
            summary: format!("{name} is up to date"),
            unmet: Vec::new(),
            warnings: Vec::new(),
            snippets: Vec::new(),
        },
    })
}

pub fn remove(root: &Path, name: &str, global: bool) -> Result<PackChange, String> {
    let workspace = Workspace::new(root);
    let layer = ops::target(&workspace, &choice(root, global)).map_err(|e| format!("{e:#}"))?;
    let removed = ops::remove(&layer, name).map_err(describe)?;
    let warnings = if removed.callers.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "still referenced by {}",
            removed.callers.join(", ")
        )]
    };
    Ok(PackChange {
        name: removed.name,
        summary: format!("Removed it from the {} layer", removed.layer),
        unmet: Vec::new(),
        warnings,
        snippets: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_offers_each_pack_at_its_newest_version() {
        let tags = [
            "github/v1.0.0",
            "github/v1.2.0",
            "github/v1.10.0",
            "slack/v0.3.1",
            "README",
            "github/vbad",
        ]
        .map(str::to_string);
        assert_eq!(
            newest_by_pack(tags),
            vec![
                ("github".to_string(), "v1.10.0".to_string()),
                ("slack".to_string(), "v0.3.1".to_string())
            ]
        );
    }
}
