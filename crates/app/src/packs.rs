use dive_config::pack::PackLayer;
use dive_core::agent::doc::AgentDoc;
use dive_core::packs::LoadedPack;
use dive_core::pipeline::doc::PlanDoc;
use dive_core::user_tools::UserToolDoc;
use dive_runtime::ops::pack::{self as ops, AddRequest, LayerChoice, PackError};
use dive_runtime::packs::author;
use dive_runtime::packs::git::RemoteRefs;
use dive_runtime::packs::refs::Target;
use dive_runtime::packs::{InstalledPacks, RequirementReport};
use dive_runtime::runtime::{load_config, Runtime, Workspace};
use loon_dive_ipc::{
    AvailablePack, PackChange, PackFact, PackInfo, PackItem, Registry, Requirements,
};
use std::collections::BTreeSet;
use std::path::Path;

fn short(name: &str) -> String {
    name.rsplit("__").next().unwrap_or(name).to_string()
}

fn chips(facts: &mut Vec<PackFact>, label: &str, names: &[String], fact: fn(String) -> PackFact) {
    if names.is_empty() {
        return;
    }
    if !facts.is_empty() {
        facts.push(PackFact::Sep);
    }
    facts.push(PackFact::Text(label.to_string()));
    facts.extend(names.iter().map(|n| fact(short(n))));
}

fn agent_item(doc: &AgentDoc) -> PackItem {
    let mut facts = vec![
        PackFact::Text("model".to_string()),
        PackFact::Code(doc.model.clone()),
    ];
    chips(&mut facts, "uses", &doc.tool_names(), PackFact::Tool);
    chips(&mut facts, "hands off to", &doc.handoffs, PackFact::Agent);
    let label = if doc.subagents.len() == 1 {
        "subagent"
    } else {
        "subagents"
    };
    chips(&mut facts, label, &doc.subagents, PackFact::Agent);
    PackItem {
        kind: "agent".to_string(),
        name: doc.name.clone(),
        description: doc.description.clone(),
        facts,
    }
}

fn plan_item(doc: &PlanDoc) -> PackItem {
    let mut facts = Vec::new();
    let inputs = crate::plans::schema_fields(doc.input_schema.as_ref());
    if !inputs.is_empty() {
        facts.push(PackFact::Text(
            if inputs.len() == 1 { "input" } else { "inputs" }.to_string(),
        ));
        facts.extend(inputs.into_iter().map(PackFact::Code));
        facts.push(PackFact::Sep);
    }
    let count = doc.steps.len();
    facts.push(PackFact::Text(format!(
        "{count} step{}:",
        if count == 1 { "" } else { "s" }
    )));
    facts.extend(doc.steps.iter().map(|step| {
        let name = short(&step.tool_name);
        if step.tool_name.starts_with("builtin__") || !step.tool_name.contains("__") {
            PackFact::Step(name)
        } else {
            PackFact::Tool(name)
        }
    }));
    PackItem {
        kind: "plan".to_string(),
        name: doc.identifier.clone(),
        description: doc.description.clone(),
        facts,
    }
}

fn tool_item(pack: &str, doc: &UserToolDoc) -> PackItem {
    let mut facts = Vec::new();
    if doc.read_only == Some(true) {
        facts.push(PackFact::Text("read-only".to_string()));
    }
    PackItem {
        kind: "tool".to_string(),
        name: format!("{pack}__tool__{}", doc.name),
        description: doc.description.clone(),
        facts,
    }
}

fn describe_loaded(loaded: &LoadedPack, servers: &BTreeSet<String>) -> PackInfo {
    let manifest = &loaded.manifest;
    let requires = &manifest.requires;
    let name = loaded.source.name.clone();
    let mut items: Vec<PackItem> = loaded.agents.iter().map(agent_item).collect();
    items.extend(loaded.plans.iter().map(plan_item));
    items.extend(loaded.tools.iter().map(|t| tool_item(&name, t)));
    PackInfo {
        description: manifest.description.clone(),
        layer: dive_core::packs::layer_label(loaded.source.layer).to_string(),
        license: manifest.license.clone(),
        homepage: manifest.homepage.clone(),
        dir: crate::workspace::abbreviate(&loaded.source.dir),
        requires: Requirements {
            dive: requires.dive.clone(),
            os: requires.os.clone(),
            binaries: requires.binaries.clone(),
            env: requires.env.clone(),
            mcp: requires.mcp.keys().cloned().collect(),
        },
        unmet: RequirementReport::of(loaded, servers).unmet,
        tools: loaded
            .tools
            .iter()
            .map(|t| format!("{name}__tool__{}", t.name))
            .collect(),
        plans: loaded.plans.iter().map(|p| p.identifier.clone()).collect(),
        agents: loaded.agents.iter().map(|a| a.name.clone()).collect(),
        items,
        name,
        ..Default::default()
    }
}

pub struct Context {
    pub installed: Vec<PackInfo>,
    pub servers: BTreeSet<String>,
}

pub fn context(runtime: Option<&Runtime>, root: &Path) -> Result<Context, String> {
    if let Some(runtime) = runtime {
        let servers: BTreeSet<String> = runtime.config.mcp.keys().cloned().collect();
        return Ok(Context {
            installed: installed(&runtime.packs, &servers),
            servers,
        });
    }
    let loaded = load_config(&Workspace::new(root)).map_err(|error| format!("{error:#}"))?;
    let servers: BTreeSet<String> = loaded.config.mcp.keys().cloned().collect();
    let missing = missing_packs(&loaded.pack_layers);
    let present: Vec<PackLayer> = loaded
        .pack_layers
        .iter()
        .map(|layer| PackLayer {
            packs: layer
                .packs
                .iter()
                .filter(|(name, _)| !missing.contains(*name))
                .map(|(name, entry)| (name.clone(), entry.clone()))
                .collect(),
            ..layer.clone()
        })
        .collect();
    let installed = InstalledPacks::load(&present, &servers)
        .map(|packs| installed(&packs, &servers))
        .unwrap_or_default();
    Ok(Context { installed, servers })
}

fn missing_packs(layers: &[PackLayer]) -> BTreeSet<String> {
    layers
        .iter()
        .flat_map(|layer| {
            let dir = layer.packs_dir();
            layer
                .packs
                .keys()
                .filter(move |name| !dir.join(name).is_dir())
                .cloned()
        })
        .collect()
}

pub fn installed(packs: &InstalledPacks, servers: &BTreeSet<String>) -> Vec<PackInfo> {
    let mut packs: Vec<PackInfo> = packs
        .packs
        .iter()
        .map(|pack| PackInfo {
            name: pack.name().to_string(),
            tag: pack.lock.tag.clone(),
            git: pack.entry.git.clone(),
            official: pack.entry.git == dive_config::pack::DEFAULT_REPO,
            modified: pack.modified(),
            ..describe_loaded(&pack.loaded, servers)
        })
        .collect();
    packs.sort_by(|a, b| a.name.cmp(&b.name));
    packs
}

fn clone_default(url: &str, refs: &RemoteRefs) -> Result<tempfile::TempDir, String> {
    let branch = refs
        .default_branch
        .clone()
        .or_else(|| refs.heads.keys().next().cloned())
        .ok_or_else(|| format!("{url} has no branches"))?;
    let sha = refs.heads.get(&branch).cloned().unwrap_or_default();
    let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
    let target = Target {
        reference: branch,
        tag: None,
        sha,
    };
    dive_runtime::packs::git::clone_at(url, &target, &staging.path().join("clone"))?;
    Ok(staging)
}

fn inspect_dir(dir: &Path, root: &Path, servers: &BTreeSet<String>) -> PackInfo {
    let (loaded, _) = author::inspect_for(author::source_at(dir), &Workspace::new(root));
    describe_loaded(&loaded, servers)
}

pub fn preview(source: &str, root: &Path, servers: &BTreeSet<String>) -> Result<PackInfo, String> {
    let (git, path) = dive_runtime::packs::git::source_of(source.trim(), None);
    let url = dive_runtime::packs::git::remote_url(&git);
    let refs = dive_runtime::packs::git::ls_remote(&url)?;
    let staging = clone_default(&url, &refs)?;
    let dir = staging.path().join("clone").join(&path);
    if !dir.join(dive_config::pack::MANIFEST_FILE).is_file() {
        return Err(format!("{git} has no pack.toml; is it a pack?"));
    }
    Ok(PackInfo {
        git,
        official: url == dive_runtime::packs::git::remote_url(dive_config::pack::DEFAULT_REPO),
        layer: "git".to_string(),
        dir: String::new(),
        ..inspect_dir(&dir, root, servers)
    })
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

pub fn registry(installed: &[PackInfo], root: &Path, servers: &BTreeSet<String>) -> Registry {
    let url = dive_runtime::packs::git::remote_url(dive_config::pack::DEFAULT_REPO);
    let project_available = dive_config::legacy::project_dir(root).is_dir();
    match dive_runtime::packs::git::ls_remote(&url) {
        Ok(refs) => {
            let staging = clone_default(&url, &refs).ok();
            Registry {
                packs: newest_by_pack(refs.tags.keys().cloned())
                    .into_iter()
                    .map(|(name, newest)| {
                        let installed = installed.iter().any(|p| p.name == name && p.official);
                        let info = staging
                            .as_ref()
                            .filter(|_| !installed)
                            .map(|s| s.path().join("clone").join(&name))
                            .filter(|dir| dir.join(dive_config::pack::MANIFEST_FILE).is_file())
                            .map(|dir| PackInfo {
                                git: dive_config::pack::DEFAULT_REPO.to_string(),
                                official: true,
                                layer: "registry".to_string(),
                                dir: String::new(),
                                tag: Some(format!("{name}/{newest}")),
                                ..inspect_dir(&dir, root, servers)
                            });
                        AvailablePack {
                            installed,
                            name,
                            newest,
                            info,
                        }
                    })
                    .collect(),
                error: None,
                project_available,
            }
        }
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
        dir: (!global).then(|| dive_config::legacy::project_dir(root)),
    }
}

pub fn install(
    root: &Path,
    source: &str,
    as_name: Option<String>,
    global: bool,
) -> Result<PackChange, String> {
    let workspace = Workspace::new(root);
    let layer = ops::target(&workspace, &choice(root, global)).map_err(|e| format!("{e:#}"))?;
    let request = AddRequest {
        source: source.trim().to_string(),
        as_name: as_name.filter(|n| !n.trim().is_empty()),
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
    fn a_configured_pack_without_its_directory_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("packs/github")).unwrap();
        let entry = dive_config::pack::PackEntry {
            git: dive_config::pack::DEFAULT_REPO.to_string(),
            path: String::new(),
            reference: None,
            include: Vec::new(),
            exclude: Vec::new(),
        };
        let layer = PackLayer {
            kind: dive_config::pack::LayerKind::Project,
            dir: dir.path().to_path_buf(),
            packs: [("github", &entry), ("slack", &entry)]
                .map(|(name, entry)| (name.to_string(), entry.clone()))
                .into(),
        };
        assert_eq!(
            missing_packs(&[layer]),
            BTreeSet::from(["slack".to_string()])
        );
    }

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
