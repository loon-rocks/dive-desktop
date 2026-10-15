use graph_runtime::packs::RequirementReport;
use graph_runtime::runtime::Runtime;
use loon_dive_ipc::{PackInfo, Requirements};
use std::collections::BTreeSet;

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
