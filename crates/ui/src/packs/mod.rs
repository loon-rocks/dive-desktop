pub mod page;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{AvailablePack, PackChange, PackInfo, Registry};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PackTab {
    #[default]
    All,
    Installed,
    Updates,
}

#[derive(Clone, Copy)]
pub struct PacksState {
    pub tab: RwSignal<PackTab>,
    pub preview: RwSignal<Option<PackInfo>>,
    pub preview_source: RwSignal<String>,
    pub preview_selected: RwSignal<bool>,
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
            tab: RwSignal::new(PackTab::All),
            preview: RwSignal::new(None),
            preview_source: RwSignal::new(String::new()),
            preview_selected: RwSignal::new(false),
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
        self.preview_selected.set(false);
        self.available.set(None);
        self.change.set(None);
        self.selected.set(Some(name));
    }

    pub fn select_available(self, name: String) {
        self.preview_selected.set(false);
        self.selected.set(None);
        self.change.set(None);
        self.available.set(Some(name));
    }

    pub fn select_preview(self) {
        self.selected.set(None);
        self.available.set(None);
        self.preview_selected.set(true);
    }

    pub fn look(self, source: String, done: impl FnOnce(Result<(), String>) + 'static) {
        spawn_local(async move {
            match ipc::preview_pack(&source).await {
                Ok(info) => {
                    self.preview_source.set(source);
                    self.preview.set(Some(info));
                    self.tab.set(PackTab::All);
                    self.select_preview();
                    done(Ok(()));
                }
                Err(error) => done(Err(error)),
            }
        });
    }

    pub fn available_pack(self) -> Option<AvailablePack> {
        let name = self.available.get()?;
        self.registry
            .get()?
            .packs
            .into_iter()
            .find(|p| p.name == name)
    }

    pub fn newest(self, pack: &PackInfo) -> Option<String> {
        if !pack.official {
            return None;
        }
        let newest = self
            .registry
            .get()?
            .packs
            .into_iter()
            .find(|p| p.name == pack.name)?
            .newest;
        let current = pack.tag.as_deref()?.rsplit('/').next()?.to_string();
        (newest != current).then_some(newest)
    }

    pub fn secret_set(self, name: &str) {
        let clear = |pack: &mut PackInfo| pack.unmet.retain(|problem| !problem.contains(name));
        self.installed
            .update(|packs| packs.iter_mut().for_each(clear));
        self.preview.update(|pack| pack.iter_mut().for_each(clear));
        self.registry.update(|registry| {
            if let Some(registry) = registry {
                registry
                    .packs
                    .iter_mut()
                    .filter_map(|p| p.info.as_mut())
                    .for_each(clear);
            }
        });
    }

    pub fn current(self) -> Option<PackInfo> {
        let name = self.selected.get()?;
        self.installed.get().into_iter().find(|p| p.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub met: bool,
    pub label: String,
    pub code: String,
    pub secret: bool,
}

fn requirement(met: bool, label: &str, code: impl Into<String>, secret: bool) -> Requirement {
    Requirement {
        met,
        label: label.to_string(),
        code: code.into(),
        secret,
    }
}

pub fn unmet(pack: &PackInfo) -> bool {
    requirement_lines(pack).iter().any(|line| !line.met)
}

pub fn requirement_lines(pack: &PackInfo) -> Vec<Requirement> {
    let failing = |needle: &str| pack.unmet.iter().any(|problem| problem.contains(needle));
    let requires = &pack.requires;
    let mut lines = Vec::new();
    if let Some(graph) = &requires.graph {
        lines.push(requirement(
            !failing("graph"),
            "graph",
            graph.clone(),
            false,
        ));
    }
    if !requires.os.is_empty() {
        lines.push(requirement(
            !failing("os") && !failing("system"),
            "runs on",
            requires.os.join(", "),
            false,
        ));
    }
    if !requires.binaries.is_empty() {
        let missing = requires.binaries.iter().any(|b| failing(b));
        lines.push(requirement(
            !missing,
            "binaries",
            requires.binaries.join(", "),
            false,
        ));
    }
    for env in &requires.env {
        lines.push(requirement(!failing(env), "", env.clone(), true));
    }
    for server in &requires.mcp {
        lines.push(requirement(
            !failing(server),
            "MCP server",
            server.clone(),
            false,
        ));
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
            items: Vec::new(),
        };
        let lines = requirement_lines(&pack);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].met && lines[1].met);
        assert_eq!(lines[1].code, "curl, jq");
        assert_eq!(
            lines[2],
            Requirement {
                met: false,
                label: String::new(),
                code: "SLACK_BOT_TOKEN".to_string(),
                secret: true,
            }
        );
        assert!(unmet(&pack));
        let met = PackInfo {
            unmet: Vec::new(),
            ..pack
        };
        assert!(!unmet(&met));
    }
}
