pub mod list;
pub mod outline;
pub mod output;
pub mod page;
pub mod run;
pub mod shapes;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{Origin, PlanBrowse, PlanView, RecordedShape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanTab {
    Overview,
    Yaml,
}

#[derive(Clone, Copy)]
pub struct PlansState {
    pub groups: crate::ds::group::Groups,
    pub tab: RwSignal<PlanTab>,
    pub run: run::PlanRun,
    pub browse: RwSignal<PlanBrowse>,
    pub selected: RwSignal<Option<String>>,
    pub view: RwSignal<Option<PlanView>>,
    pub step: RwSignal<Option<String>>,
    pub recorded: RwSignal<Vec<RecordedShape>>,
    pub expand: RwSignal<Vec<String>>,
    pub error: RwSignal<Option<String>>,
}

impl PlansState {
    pub fn new() -> Self {
        Self {
            groups: crate::ds::group::Groups::new(),
            tab: RwSignal::new(PlanTab::Overview),
            run: run::PlanRun::new(),
            browse: RwSignal::new(PlanBrowse::default()),
            selected: RwSignal::new(None),
            view: RwSignal::new(None),
            step: RwSignal::new(None),
            recorded: RwSignal::new(Vec::new()),
            expand: RwSignal::new(Vec::new()),
            error: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            let browse = ipc::plan_browse().await.unwrap_or_default();
            self.recorded
                .set(ipc::tool_shapes().await.unwrap_or_default());
            let keep = self
                .selected
                .get_untracked()
                .filter(|id| browse.plans.iter().any(|p| &p.identifier == id));
            let first = browse
                .plans
                .iter()
                .find(|p| p.origin == Origin::User)
                .or_else(|| browse.plans.first())
                .map(|p| p.identifier.clone());
            self.browse.set(browse);
            match keep.or(first) {
                Some(id) => self.open(id),
                None => {
                    self.selected.set(None);
                    self.view.set(None);
                }
            }
        });
    }

    pub fn open(self, identifier: String) {
        if self.selected.get_untracked().as_deref() != Some(identifier.as_str()) {
            self.step.set(None);
        }
        self.selected.set(Some(identifier.clone()));
        self.error.set(None);
        spawn_local(async move {
            match ipc::plan_view(&identifier).await {
                Ok(view) => self.view.set(Some(view)),
                Err(problem) => {
                    self.view.set(None);
                    self.error.set(Some(problem));
                }
            }
        });
    }
}
