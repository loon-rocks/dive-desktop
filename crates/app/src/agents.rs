use dive_core::agent::doc::{AgentDoc, AgentSource};
use dive_runtime::runtime::Runtime;
use dive_runtime::scope::ListContext;
use loon_dive_ipc::{AgentInfo, Origin};

pub fn official_pack(runtime: &Runtime, name: &str) -> bool {
    runtime.packs.packs.iter().any(|pack| {
        pack.loaded.source.name == name && pack.entry.git == dive_config::pack::DEFAULT_REPO
    })
}

pub fn builtin_names() -> Vec<String> {
    dive_core::agent::doc::builtin_agents(&dive_runtime::workbench::agents::builtin_sources())
        .into_iter()
        .map(|doc| doc.name)
        .collect()
}

pub fn info(runtime: &Runtime, context: &ListContext, doc: &AgentDoc) -> AgentInfo {
    let (origin, source, official, path) = match &doc.source {
        AgentSource::Builtin => (Origin::Builtin, "Built-in".to_string(), false, None),
        AgentSource::File(path) => (
            Origin::User,
            crate::workspace::abbreviate(path),
            false,
            Some(path.clone()),
        ),
        AgentSource::Pack { source, path } => (
            Origin::Pack,
            format!("{} pack", source.name),
            official_pack(runtime, &source.name),
            Some(path.clone()),
        ),
        AgentSource::Catalog { .. } => (Origin::User, doc.source.describe(), false, None),
    };
    let yaml = path
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .or_else(|| serde_yaml::to_string(doc).ok())
        .unwrap_or_default();
    AgentInfo {
        scope: crate::catalog::agent_scope(context, doc),
        missing: crate::catalog::agent_missing(context, &doc.name),
        name: doc.name.clone(),
        description: doc.description.clone(),
        model: doc.model.clone(),
        tools: doc.tool_names(),
        subagents: doc.subagents.clone(),
        handoffs: doc.handoffs.clone(),
        origin,
        source,
        official,
        overrides: matches!(doc.source, AgentSource::File(_))
            && builtin_names().contains(&doc.name),
        path: path.map(|path| path.display().to_string()),
        yaml,
        system_prompt: doc.system_prompt.clone(),
    }
}

pub fn infos(runtime: &Runtime) -> Vec<AgentInfo> {
    let context = runtime.list_context_or_default();
    let mut infos: Vec<AgentInfo> = runtime
        .agent_set()
        .iter()
        .map(|doc| info(runtime, &context, &doc))
        .collect();
    infos.sort_by(|a, b| a.name.cmp(&b.name));
    infos
}
