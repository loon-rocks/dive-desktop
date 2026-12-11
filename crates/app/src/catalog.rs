use dive_core::agent::doc::{AgentDoc, AgentSource};
use dive_core::requirements::{Item, Missing};
use dive_runtime::scope::{ListContext, Scope as EngineScope};
use loon_dive_ipc::{MissingItem, Scope};

pub fn scope(scope: EngineScope) -> Scope {
    match scope {
        EngineScope::Project => Scope::Project,
        EngineScope::Global => Scope::Global,
        EngineScope::Pack => Scope::Pack,
        EngineScope::Builtin => Scope::Builtin,
    }
}

pub fn missing(entries: &[Missing]) -> Vec<MissingItem> {
    serde_json::to_value(entries)
        .and_then(serde_json::from_value)
        .unwrap_or_default()
}

pub fn agent_scope(context: &ListContext, doc: &AgentDoc) -> Scope {
    match &doc.source {
        AgentSource::Builtin => Scope::Builtin,
        AgentSource::Pack { .. } => Scope::Pack,
        AgentSource::File(path) => scope(context.scope_of_path(path)),
        AgentSource::Catalog { .. } => Scope::Global,
    }
}

pub fn agent_missing(context: &ListContext, name: &str) -> Vec<MissingItem> {
    missing(&context.missing(&Item::Agent(name.to_string())))
}

pub fn plan_missing(context: &ListContext, identifier: &str) -> Vec<MissingItem> {
    missing(&context.missing(&Item::Plan(identifier.to_string())))
}

pub fn server_scope(context: &ListContext, server: &str) -> Scope {
    context
        .servers
        .get(server)
        .copied()
        .map_or(Scope::Global, scope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dive_core::requirements::{Hop, Reason, Via};

    #[test]
    fn an_engine_missing_entry_converts_with_its_path() {
        let entry = Missing {
            item: Item::Tool("user__crawl4ai_markdown".to_string()),
            reason: Reason::NotInCatalog,
            path: vec![Hop {
                item: Item::Tool("user__crawl4ai_markdown".to_string()),
                via: Via::Step("sources/page".to_string()),
            }],
        };
        let converted = missing(&[entry]);
        assert_eq!(converted[0].path[0].step.as_deref(), Some("sources/page"));
    }

    #[test]
    fn a_server_with_no_known_layer_is_global() {
        assert_eq!(
            server_scope(&ListContext::default(), "linear"),
            Scope::Global
        );
    }
}
