pub mod blocks;
pub mod conversation;
pub mod detail;
pub mod draft;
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
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{AgentSummary, ThreadSummary, ThreadView};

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

    pub fn open(self, id: String) {
        self.call.set(None);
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

    pub fn new_chat(self) {
        self.call.set(None);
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
        let thread = self.selected.get_untracked();
        let agent = thread.is_none().then(|| self.agent.get_untracked());
        self.sending.set(true);
        self.error.set(None);
        self.pending.set(Some(text.clone()));
        self.live
            .set(Some(Transcript::started(js_sys::Date::now())));
        self.draft.set(String::new());
        spawn_local(async move {
            let live = self.live;
            let result = ipc::send_message(
                thread.as_deref(),
                agent.as_deref(),
                None,
                &text,
                move |event| {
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
