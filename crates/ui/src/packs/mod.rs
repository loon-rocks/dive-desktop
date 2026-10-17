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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Preview,
    Installed(String),
    Available(String),
}

#[derive(Clone, Copy)]
pub struct PacksState {
    pub tab: RwSignal<PackTab>,
    pub preview: RwSignal<Option<PackInfo>>,
    pub preview_source: RwSignal<String>,
    pub installed: RwSignal<Vec<PackInfo>>,
    pub pick: RwSignal<Option<Pick>>,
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
            installed: RwSignal::new(Vec::new()),
            pick: RwSignal::new(None),
            registry: RwSignal::new(None),
            busy: RwSignal::new(false),
            change: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            let installed = ipc::installed_packs().await.unwrap_or_default();
            self.pick
                .set(reloaded(self.pick.get_untracked(), &installed));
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

    pub fn select(self, pick: Pick) {
        match pick {
            Pick::Preview => self.select_preview(),
            Pick::Installed(name) => self.select_installed(name),
            Pick::Available(name) => self.select_available(name),
        }
    }

    pub fn select_installed(self, name: String) {
        self.change.set(None);
        self.pick.set(Some(Pick::Installed(name)));
    }

    pub fn select_available(self, name: String) {
        self.change.set(None);
        self.pick.set(Some(Pick::Available(name)));
    }

    pub fn select_preview(self) {
        self.pick.set(Some(Pick::Preview));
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
        let Some(Pick::Available(name)) = self.pick.get() else {
            return None;
        };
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
        let Some(Pick::Installed(name)) = self.pick.get() else {
            return None;
        };
        self.installed.get().into_iter().find(|p| p.name == name)
    }
}

pub fn reloaded(pick: Option<Pick>, installed: &[PackInfo]) -> Option<Pick> {
    match pick {
        pick @ Some(Pick::Preview | Pick::Available(_)) => pick,
        Some(Pick::Installed(name)) if installed.iter().any(|p| p.name == name) => {
            Some(Pick::Installed(name))
        }
        _ => installed.first().map(|p| Pick::Installed(p.name.clone())),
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
    fn reloading_keeps_a_surviving_pick_and_falls_back_to_the_first_installed_pack() {
        let pack = |name: &str| PackInfo {
            name: name.to_string(),
            ..Default::default()
        };
        let installed = [pack("github"), pack("slack")];
        let installed_pick = |name: &str| Some(Pick::Installed(name.to_string()));
        assert_eq!(
            reloaded(installed_pick("slack"), &installed),
            installed_pick("slack")
        );
        assert_eq!(
            reloaded(installed_pick("gone"), &installed),
            installed_pick("github")
        );
        assert_eq!(reloaded(None, &installed), installed_pick("github"));
        assert_eq!(reloaded(installed_pick("gone"), &[]), None);
        let registry = Some(Pick::Available("words".to_string()));
        assert_eq!(reloaded(registry.clone(), &installed), registry);
        assert_eq!(reloaded(Some(Pick::Preview), &[]), Some(Pick::Preview));
    }

    #[test]
    fn requirement_lines_mark_what_is_unmet() {
        let pack = PackInfo {
            name: "slack".to_string(),
            layer: "global".to_string(),
            official: true,
            requires: Requirements {
                graph: Some(">=0.16".to_string()),
                binaries: vec!["curl".to_string(), "jq".to_string()],
                env: vec!["SLACK_BOT_TOKEN".to_string()],
                ..Default::default()
            },
            unmet: vec!["env: SLACK_BOT_TOKEN is not set".to_string()],
            ..Default::default()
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
