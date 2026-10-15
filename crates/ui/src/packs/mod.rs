pub mod page;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{PackChange, PackInfo, Registry};

#[derive(Clone, Copy)]
pub struct PacksState {
    pub installed: RwSignal<Vec<PackInfo>>,
    pub selected: RwSignal<Option<String>>,
    pub available: RwSignal<Option<String>>,
    pub registry: RwSignal<Option<Registry>>,
    pub busy: RwSignal<bool>,
    pub change: RwSignal<Option<Result<PackChange, String>>>,
}

impl PacksState {
    pub fn new() -> Self {
        Self {
            installed: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            available: RwSignal::new(None),
            registry: RwSignal::new(None),
            busy: RwSignal::new(false),
            change: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            let installed = ipc::installed_packs().await.unwrap_or_default();
            let keep = self
                .selected
                .get_untracked()
                .filter(|name| installed.iter().any(|p| &p.name == name));
            self.selected
                .set(keep.or_else(|| installed.first().map(|p| p.name.clone())));
            self.installed.set(installed);
        });
    }

    pub fn load_registry(self) {
        spawn_local(async move {
            match ipc::pack_registry().await {
                Ok(registry) => self.registry.set(Some(registry)),
                Err(problem) => self.registry.set(Some(Registry {
                    error: Some(problem),
                    ..Default::default()
                })),
            }
        });
    }

    pub fn select_installed(self, name: String) {
        self.available.set(None);
        self.change.set(None);
        self.selected.set(Some(name));
    }

    pub fn select_available(self, name: String) {
        self.selected.set(None);
        self.change.set(None);
        self.available.set(Some(name));
    }

    pub fn current(self) -> Option<PackInfo> {
        let name = self.selected.get()?;
        self.installed.get().into_iter().find(|p| p.name == name)
    }
}

pub fn requirement_lines(pack: &PackInfo) -> Vec<(bool, String)> {
    let failing = |needle: &str| pack.unmet.iter().any(|problem| problem.contains(needle));
    let mut lines = Vec::new();
    if let Some(graph) = &pack.requires.graph {
        lines.push((!failing("graph"), format!("graph {graph}")));
    }
    if !pack.requires.os.is_empty() {
        lines.push((
            !failing("os") && !failing("system"),
            format!("runs on {}", pack.requires.os.join(", ")),
        ));
    }
    for binary in &pack.requires.binaries {
        lines.push((!failing(binary), format!("binary {binary}")));
    }
    for env in &pack.requires.env {
        lines.push((!failing(env), format!("secret {env}")));
    }
    for server in &pack.requires.mcp {
        lines.push((!failing(server), format!("MCP server {server}")));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::Requirements;

    #[test]
    fn requirement_lines_mark_what_is_unmet() {
        let pack = PackInfo {
            name: "slack".to_string(),
            description: String::new(),
            layer: "global".to_string(),
            tag: None,
            git: String::new(),
            official: true,
            modified: false,
            license: None,
            homepage: None,
            dir: String::new(),
            requires: Requirements {
                graph: Some(">=0.16".to_string()),
                os: Vec::new(),
                binaries: vec!["curl".to_string(), "jq".to_string()],
                env: vec!["SLACK_BOT_TOKEN".to_string()],
                mcp: Vec::new(),
            },
            unmet: vec!["env: SLACK_BOT_TOKEN is not set".to_string()],
            tools: Vec::new(),
            plans: Vec::new(),
            agents: Vec::new(),
        };
        let lines = requirement_lines(&pack);
        assert_eq!(lines.len(), 4);
        assert!(lines[0].0 && lines[1].0 && lines[2].0);
        assert_eq!(lines[3], (false, "secret SLACK_BOT_TOKEN".to_string()));
    }
}
