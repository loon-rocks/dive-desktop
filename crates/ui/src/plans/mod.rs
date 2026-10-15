pub mod list;
pub mod page;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{Origin, PlanBrowse, PlanView};

#[derive(Clone, Copy)]
pub struct PlansState {
    pub browse: RwSignal<PlanBrowse>,
    pub selected: RwSignal<Option<String>>,
    pub view: RwSignal<Option<PlanView>>,
    pub error: RwSignal<Option<String>>,
}

impl PlansState {
    pub fn new() -> Self {
        Self {
            browse: RwSignal::new(PlanBrowse::default()),
            selected: RwSignal::new(None),
            view: RwSignal::new(None),
            error: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            let browse = ipc::plan_browse().await.unwrap_or_default();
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
