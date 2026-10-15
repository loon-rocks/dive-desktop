pub mod list;
pub mod page;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{McpConnection, ToolCatalog, ToolInfo};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Tool(String),
    Server(String),
    AddServer,
}

#[derive(Clone, Copy)]
pub struct ToolsState {
    pub catalog: RwSignal<ToolCatalog>,
    pub selected: RwSignal<Option<Selection>>,
    pub connections: RwSignal<BTreeMap<String, McpConnection>>,
    pub connecting: RwSignal<Option<String>>,
    pub error: RwSignal<Option<String>>,
}

impl ToolsState {
    pub fn new() -> Self {
        Self {
            catalog: RwSignal::new(ToolCatalog::default()),
            selected: RwSignal::new(None),
            connections: RwSignal::new(BTreeMap::new()),
            connecting: RwSignal::new(None),
            error: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        self.connections.set(BTreeMap::new());
        spawn_local(async move {
            match ipc::tool_catalog().await {
                Ok(catalog) => {
                    let first = catalog
                        .tools
                        .first()
                        .map(|t| Selection::Tool(t.name.clone()));
                    let keep = self.selected.get_untracked().filter(|s| match s {
                        Selection::Tool(name) => catalog.tools.iter().any(|t| &t.name == name),
                        Selection::Server(name) => catalog.servers.iter().any(|s| &s.name == name),
                        Selection::AddServer => true,
                    });
                    self.selected.set(keep.or(first));
                    self.catalog.set(catalog);
                }
                Err(problem) => self.error.set(Some(problem)),
            }
        });
    }

    pub fn set_catalog(self, catalog: ToolCatalog) {
        self.connections.set(BTreeMap::new());
        self.catalog.set(catalog);
    }

    pub fn connect(self, server: String) {
        self.connecting.set(Some(server.clone()));
        spawn_local(async move {
            if let Ok(connection) = ipc::mcp_connect(&server).await {
                self.connections.update(|all| {
                    all.insert(server.clone(), connection);
                });
            }
            self.connecting.set(None);
        });
    }

    pub fn find(self, name: &str) -> Option<ToolInfo> {
        self.catalog
            .get()
            .tools
            .into_iter()
            .chain(self.connections.get().into_values().flat_map(|c| c.tools))
            .find(|tool| tool.name == name)
    }
}

pub fn used_by(tool: &str, agents: &[loon_dive_ipc::AgentInfo]) -> Vec<String> {
    agents
        .iter()
        .filter(|agent| agent.tools.iter().any(|t| t == tool))
        .map(|agent| agent.name.clone())
        .collect()
}

pub fn split_command(line: &str) -> (Option<String>, Vec<String>) {
    let mut words = line.split_whitespace().map(str::to_string);
    let command = words.next();
    (command, words.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_split_into_command_and_arguments() {
        assert_eq!(
            split_command("npx -y @modelcontextprotocol/server-everything"),
            (
                Some("npx".to_string()),
                vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-everything".to_string()
                ]
            )
        );
        assert_eq!(split_command("   "), (None, Vec::new()));
    }
}
