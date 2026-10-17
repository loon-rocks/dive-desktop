pub mod list;
pub mod page;
pub mod secrets;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolTab {
    Overview,
    Yaml,
}

#[derive(Clone, Copy)]
pub struct ToolsState {
    pub groups: crate::ds::group::Groups,
    pub catalog: RwSignal<ToolCatalog>,
    pub selected: RwSignal<Option<Selection>>,
    pub connections: RwSignal<BTreeMap<String, McpConnection>>,
    pub connecting: RwSignal<Option<String>>,
    pub error: RwSignal<Option<String>>,
    pub tab: RwSignal<ToolTab>,
    pub trial: RwSignal<Option<String>>,
    pub open_packs: RwSignal<Vec<String>>,
}

impl ToolsState {
    pub fn new() -> Self {
        Self {
            groups: crate::ds::group::Groups::new(),
            catalog: RwSignal::new(ToolCatalog::default()),
            selected: RwSignal::new(None),
            connections: RwSignal::new(BTreeMap::new()),
            connecting: RwSignal::new(None),
            error: RwSignal::new(None),
            tab: RwSignal::new(ToolTab::Overview),
            trial: RwSignal::new(None),
            open_packs: RwSignal::new(Vec::new()),
        }
    }

    pub fn select(self, selection: Selection) {
        self.tab.set(ToolTab::Overview);
        self.trial.set(None);
        self.selected.set(Some(selection));
    }

    pub fn trial_tool(self) -> Option<ToolInfo> {
        match self.selected.get()? {
            Selection::Tool(name) => self.find(&name),
            Selection::Server(server) => {
                let connection = self.connections.get().get(&server).cloned()?;
                let wanted = self.trial.get();
                connection
                    .tools
                    .iter()
                    .find(|tool| Some(&tool.name) == wanted.as_ref())
                    .or(connection.tools.first())
                    .cloned()
            }
            Selection::AddServer => None,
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

pub fn matches(tool: &ToolInfo, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || tool.name.to_lowercase().contains(&filter)
        || tool.description.to_lowercase().contains(&filter)
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn terminal(name: &str, values: &[(String, String)]) -> String {
    let mut line = format!("graph tool test {name}");
    for (key, value) in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let plain = value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:@".contains(c));
        if plain {
            line.push_str(&format!(" --input {key}={value}"));
        } else {
            line.push_str(&format!(
                " --input '{key}={}'",
                value.replace('\'', "'\\''")
            ));
        }
    }
    line
}

pub fn secret_refs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                if !name.is_empty() && !found.iter().any(|f| f == name) {
                    found.push(name.to_string());
                }
                rest = &after[end + 1..];
            }
            None => break,
        }
    }
    found
}

pub fn toml_preview(server: &loon_dive_ipc::NewMcpServer) -> String {
    let quote = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let name = if server.name.trim().is_empty() {
        "<name>"
    } else {
        server.name.trim()
    };
    let mut out = format!("[mcp.{name}]\n");
    if let Some(description) = server
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        out.push_str(&format!("description = {}\n", quote(description)));
    }
    let http = server.url.is_some();
    match (&server.url, &server.command) {
        (Some(url), _) => out.push_str(&format!("url = {}\n", quote(url.trim()))),
        (None, Some(command)) => {
            out.push_str(&format!("command = {}\n", quote(command)));
            let args: Vec<String> = server.args.iter().map(|a| quote(a)).collect();
            out.push_str(&format!("args = [{}]\n", args.join(", ")));
        }
        (None, None) => {}
    }
    let pairs: Vec<&(String, String)> = if http { &server.headers } else { &server.env }
        .iter()
        .filter(|(k, _)| !k.trim().is_empty())
        .collect();
    if !pairs.is_empty() {
        out.push_str(&format!(
            "\n[mcp.{name}.{}]\n",
            if http { "headers" } else { "env" }
        ));
        for (key, value) in pairs {
            out.push_str(&format!("{} = {}\n", key.trim(), quote(value)));
        }
    }
    out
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

    #[test]
    fn terminal_lines_quote_only_what_needs_it() {
        let values = vec![
            ("version".to_string(), "v0.16.0".to_string()),
            ("empty".to_string(), " ".to_string()),
            ("title".to_string(), "it's done".to_string()),
        ];
        assert_eq!(
            terminal("user__changelog_section", &values),
            "graph tool test user__changelog_section --input version=v0.16.0 --input 'title=it'\\''s done'"
        );
    }

    #[test]
    fn secret_references_are_found_once_each() {
        assert_eq!(
            secret_refs("Bearer ${LINEAR_API_KEY} ${LINEAR_API_KEY} ${OTHER}"),
            vec!["LINEAR_API_KEY".to_string(), "OTHER".to_string()]
        );
        assert!(secret_refs("no refs ${").is_empty());
    }

    #[test]
    fn previews_show_the_toml_the_form_adds() {
        let server = loon_dive_ipc::NewMcpServer {
            name: "linear".to_string(),
            url: Some("https://mcp.linear.app/mcp".to_string()),
            description: Some("Issues in Linear".to_string()),
            headers: vec![(
                "Authorization".to_string(),
                "Bearer ${LINEAR_API_KEY}".to_string(),
            )],
            ..Default::default()
        };
        assert_eq!(
            toml_preview(&server),
            "[mcp.linear]\ndescription = \"Issues in Linear\"\nurl = \"https://mcp.linear.app/mcp\"\n\n[mcp.linear.headers]\nAuthorization = \"Bearer ${LINEAR_API_KEY}\"\n"
        );
    }
}
