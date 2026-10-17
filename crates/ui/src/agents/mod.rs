pub mod detail;
pub mod list;
pub mod network;
pub mod page;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::AgentInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTab {
    Overview,
    Yaml,
    Network,
}

#[derive(Clone, Copy)]
pub struct AgentsState {
    pub groups: crate::ds::group::Groups,
    pub agents: RwSignal<Vec<AgentInfo>>,
    pub selected: RwSignal<Option<String>>,
    pub show_plans: RwSignal<bool>,
    pub tab: RwSignal<AgentTab>,
}

impl AgentsState {
    pub fn new() -> Self {
        Self {
            groups: crate::ds::group::Groups::new(),
            agents: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            show_plans: RwSignal::new(false),
            tab: RwSignal::new(AgentTab::Overview),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            let agents = ipc::agent_infos().await.unwrap_or_default();
            let keep = self
                .selected
                .get_untracked()
                .filter(|name| agents.iter().any(|a| &a.name == name));
            let first = agents
                .iter()
                .find(|a| a.origin == loon_dive_ipc::Origin::User)
                .or_else(|| agents.first())
                .map(|a| a.name.clone());
            self.selected.set(keep.or(first));
            self.agents.set(agents);
        });
    }

    pub fn current(self) -> Option<AgentInfo> {
        let name = self.selected.get()?;
        self.agents.get().into_iter().find(|a| a.name == name)
    }
}
