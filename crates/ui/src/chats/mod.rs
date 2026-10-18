pub mod blocks;
pub mod conversation;
pub mod detail;
pub mod fixtures;
pub mod follow;
pub mod list;
pub mod logs;
pub mod markdown;
pub mod network;
pub mod page;
pub mod start;
pub mod thread;
pub mod turn;

use crate::ipc;
use crate::shell::ask;
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    AgentSummary, AttachmentView, DraftStart, NetworkAttachmentView, RunEvent, ThreadSummary,
    ThreadView,
};

pub const DEFAULT_AGENT: &str = "chat";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallDetail {
    pub id: String,
    pub author: String,
    pub name: String,
    pub failed: bool,
    pub ms: Option<u64>,
    pub input: Vec<loon_dive_ipc::ValueField>,
    pub error: Option<String>,
    pub output: Vec<loon_dive_ipc::ValueField>,
}

#[derive(Clone, Copy)]
pub struct CallOpener {
    pub open: Callback<CallDetail>,
    pub current: Signal<Option<String>>,
}

#[derive(Clone, Copy)]
pub struct ChatState {
    pub threads: RwSignal<Vec<ThreadSummary>>,
    pub selected: RwSignal<Option<String>>,
    pub view: RwSignal<Option<ThreadView>>,
    pub agents: RwSignal<Vec<AgentSummary>>,
    pub agent: RwSignal<String>,
    pub draft: RwSignal<String>,
    pub live: RwSignal<Option<Transcript>>,
    pub pending: RwSignal<Option<String>>,
    pub sending: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub picked: RwSignal<u64>,
    pub call: RwSignal<Option<CallDetail>>,
    pub seed: RwSignal<Option<DraftStart>>,
    pub node: RwSignal<Option<String>>,
    pub notes: RwSignal<Vec<String>>,
    pub pane: RwSignal<Option<PaneView>>,
    pub acting: RwSignal<bool>,
    pub approved_tests: RwSignal<Vec<Option<String>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneView {
    Network,
    Usage,
}

pub fn pane_views(attachments: &[AttachmentView]) -> Vec<PaneView> {
    attachments
        .iter()
        .map(|attachment| match attachment {
            AttachmentView::Network(_) => PaneView::Network,
        })
        .chain([PaneView::Usage])
        .collect()
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            threads: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            view: RwSignal::new(None),
            agents: RwSignal::new(Vec::new()),
            agent: RwSignal::new(DEFAULT_AGENT.to_string()),
            draft: RwSignal::new(String::new()),
            live: RwSignal::new(None),
            pending: RwSignal::new(None),
            sending: RwSignal::new(false),
            error: RwSignal::new(None),
            picked: RwSignal::new(0),
            call: RwSignal::new(None),
            seed: RwSignal::new(None),
            node: RwSignal::new(None),
            notes: RwSignal::new(Vec::new()),
            pane: RwSignal::new(None),
            acting: RwSignal::new(false),
            approved_tests: RwSignal::new(Vec::new()),
        }
    }

    pub fn reload(self) {
        self.call.set(None);
        self.selected.set(None);
        self.view.set(None);
        self.error.set(None);
        self.refresh_threads();
        self.agent.set(String::new());
        self.reload_agents();
    }

    pub fn reload_agents(self) {
        spawn_local(async move {
            let agents = ipc::agents().await.unwrap_or_default();
            let current = self.agent.get_untracked();
            let pick = agents
                .iter()
                .any(|agent| agent.name == current)
                .then_some(current)
                .or_else(|| {
                    agents
                        .iter()
                        .any(|agent| agent.name == DEFAULT_AGENT)
                        .then(|| DEFAULT_AGENT.to_string())
                })
                .or_else(|| agents.first().map(|agent| agent.name.clone()))
                .unwrap_or_default();
            self.agent.set(pick);
            self.agents.set(agents);
        });
    }

    pub fn refresh_threads(self) {
        spawn_local(async move {
            match ipc::threads().await {
                Ok(threads) => self.threads.set(threads),
                Err(_) => self.threads.set(Vec::new()),
            }
        });
    }

    fn reset(self) {
        self.call.set(None);
        self.seed.set(None);
        self.node.set(None);
        self.notes.set(Vec::new());
        self.pane.set(None);
    }

    pub fn attachments(self) -> Vec<AttachmentView> {
        let live = self.live.with(|live| {
            live.as_ref()
                .map(|live| live.attachments.clone())
                .unwrap_or_default()
        });
        if !live.is_empty() {
            return live;
        }
        let saved = self.view.with(|view| {
            view.as_ref()
                .map(|view| view.attachments.clone())
                .unwrap_or_default()
        });
        if saved.is_empty() && self.seed.with(Option::is_some) {
            return vec![AttachmentView::Network(NetworkAttachmentView {
                state: loon_dive_ipc::AttachmentState::Open,
                saved: None,
                network: loon_dive_ipc::DraftNetwork::default(),
                item: None,
            })];
        }
        saved
    }

    pub fn starting_agent(self) -> String {
        match self.seed.get() {
            Some(start) if start.kind.is_none() => "front_desk".to_string(),
            Some(_) => "network_drafter".to_string(),
            None => self.agent.get(),
        }
    }

    pub fn network(self) -> Option<NetworkAttachmentView> {
        self.attachments()
            .into_iter()
            .map(|attachment| match attachment {
                AttachmentView::Network(network) => network,
            })
            .next()
    }

    pub fn current_pane(self) -> PaneView {
        let views = pane_views(&self.attachments());
        self.pane
            .get()
            .filter(|chosen| views.contains(chosen))
            .unwrap_or(views[0])
    }

    pub fn start_draft(self, start: DraftStart) {
        match start.thread.clone() {
            Some(id) => self.open(id),
            None => {
                self.new_chat();
                self.seed.set(Some(start));
            }
        }
    }

    pub fn act(
        self,
        kind: &'static str,
        action: &'static str,
        input: serde_json::Value,
        done: Callback<()>,
    ) {
        let Some(thread) = self.selected.get_untracked() else {
            return;
        };
        self.acting.set(true);
        spawn_local(async move {
            match ipc::attachment_act(&thread, kind, action, &input).await {
                Ok(result) => {
                    if let Some(message) = result.message {
                        self.notes.update(|notes| notes.push(message));
                    }
                    self.view.update(|view| {
                        if let Some(view) = view {
                            view.attachments = result.attachments;
                        }
                    });
                    done.run(());
                }
                Err(problem) => self.error.set(Some(problem)),
            }
            self.acting.set(false);
        });
    }

    pub fn open(self, id: String) {
        self.reset();
        self.picked.update(|n| *n += 1);
        self.selected.set(Some(id.clone()));
        self.error.set(None);
        spawn_local(async move {
            match ipc::thread(&id).await {
                Ok(view) => self.view.set(Some(view)),
                Err(problem) => self.error.set(Some(problem)),
            }
        });
    }

    pub fn show(self, network: loon_dive_ipc::DraftNetwork, mut view: ThreadView, busy: bool) {
        self.reset();
        self.selected.set(Some(view.summary.id.clone()));
        view.attachments = vec![AttachmentView::Network(NetworkAttachmentView {
            state: loon_dive_ipc::AttachmentState::Open,
            saved: None,
            network,
            item: None,
        })];
        self.view.set(Some(view));
        self.live
            .set(busy.then(|| Transcript::started(js_sys::Date::now())));
    }

    pub fn refresh_view(self) {
        let Some(id) = self.selected.get_untracked() else {
            return;
        };
        spawn_local(async move {
            if let Ok(view) = ipc::thread(&id).await {
                self.view.set(Some(view));
            }
        });
    }

    pub fn approve_tests(self) {
        let thread = self.selected.get_untracked();
        self.approved_tests.update(|approved| {
            if !approved.contains(&thread) {
                approved.push(thread);
            }
        });
    }

    fn tests_approved(self, thread: &Option<String>) -> bool {
        self.approved_tests
            .with_untracked(|approved| approved.contains(thread))
    }

    pub fn new_chat(self) {
        self.approved_tests
            .update(|approved| approved.retain(Option::is_some));
        self.reset();
        self.picked.update(|n| *n += 1);
        self.selected.set(None);
        self.view.set(None);
        self.error.set(None);
    }

    pub fn send(self) {
        let text = self.draft.get_untracked().trim().to_string();
        if text.is_empty() || self.sending.get_untracked() {
            return;
        }
        self.draft.set(String::new());
        self.send_text(text);
    }

    pub fn send_text(self, text: String) {
        if self.sending.get_untracked() {
            return;
        }
        let thread = self.selected.get_untracked();
        let seed = thread
            .is_none()
            .then(|| self.seed.get_untracked())
            .flatten();
        let agent = (thread.is_none() && seed.is_none()).then(|| self.agent.get_untracked());
        self.sending.set(true);
        self.error.set(None);
        self.pending.set(Some(text.clone()));
        self.live
            .set(Some(Transcript::started(js_sys::Date::now())));
        let key = thread.clone();
        spawn_local(async move {
            let live = self.live;
            let result = ipc::send_message(
                thread.as_deref(),
                agent.as_deref(),
                seed.as_ref(),
                &text,
                move |event| {
                    if let RunEvent::Ask {
                        id,
                        step,
                        schema,
                        default,
                        ..
                    } = &event
                    {
                        let fields = ask::fields(schema);
                        if ask::is_test_approval(step, &fields) && self.tests_approved(&key) {
                            let (id, answer) = (*id, ask::approval(&fields, default.as_ref()));
                            spawn_local(async move {
                                let _ = ipc::answer(id, Some(answer)).await;
                            });
                            return;
                        }
                    }
                    live.update(|live| {
                        if let Some(live) = live {
                            live.apply_at(event, js_sys::Date::now());
                        }
                    })
                },
            )
            .await;
            let reopen = match &result {
                Ok(sent) => sent.thread_id.clone(),
                Err(_) => thread.clone(),
            };
            if let Err(problem) = result {
                if problem != "cancelled" {
                    self.error.set(Some(problem));
                }
            }
            if let Some(id) = reopen {
                if thread.is_none() {
                    self.approved_tests.update(|approved| {
                        if let Some(new) = approved.iter_mut().find(|key| key.is_none()) {
                            *new = Some(id.clone());
                        }
                    });
                }
                self.seed.set(None);
                self.selected.set(Some(id.clone()));
                if let Ok(view) = ipc::thread(&id).await {
                    self.view.set(Some(view));
                }
            }
            self.refresh_threads();
            self.live.set(None);
            self.pending.set(None);
            self.sending.set(false);
        });
    }

    pub fn stop(self) {
        if let Some(id) = self.live.get_untracked().and_then(|live| live.run_id) {
            spawn_local(async move {
                let _ = ipc::stop_run(id).await;
            });
        }
    }
}

pub fn route(owner: &str, active: &str) -> String {
    if owner.is_empty() || owner == active {
        active.to_string()
    } else {
        format!("{owner} \u{2192} {active}")
    }
}

pub fn ago(now_ms: f64, then_ms: i64) -> String {
    let seconds = ((now_ms - then_ms as f64) / 1000.0).max(0.0) as i64;
    match seconds {
        s if s < 60 => "now".to_string(),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3600),
        s if s < 172_800 => "yesterday".to_string(),
        s => format!("{}d", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handed_off_thread_shows_its_route() {
        assert_eq!(
            route("triage", "release_notes"),
            "triage \u{2192} release_notes"
        );
        assert_eq!(route("chat", "chat"), "chat");
        assert_eq!(route("", "chat"), "chat");
    }

    #[test]
    fn ages_read_like_the_canvas_thread_list() {
        let now = 1_000_000_000_000.0;
        let at = |seconds: i64| (now as i64) - seconds * 1000;
        assert_eq!(ago(now, at(5)), "now");
        assert_eq!(ago(now, at(600)), "10m");
        assert_eq!(ago(now, at(7200)), "2h");
        assert_eq!(ago(now, at(100_000)), "yesterday");
        assert_eq!(ago(now, at(864_000)), "10d");
        assert_eq!(ago(now, (now as i64) + 5000), "now");
    }
}
