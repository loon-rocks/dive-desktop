pub mod blocks;
pub mod conversation;
pub mod detail;
pub mod edit;
pub mod edit_fixtures;
pub mod fixtures;
pub mod follow;
pub mod improve;
pub mod list;
pub mod logs;
pub mod markdown;
pub mod network;
pub mod page;
pub mod session;
pub mod shared_fixtures;
pub mod spans;
pub mod start;
pub mod turn;

use crate::ipc;
use crate::shell::ask;
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    AgentSummary, AttachedImage, AttachmentView, DraftStart, EvidenceView, NetworkAttachmentView,
    RunEvent, RunIdentity, SaveResult, SessionPage, SessionQuery, SessionSummary, SessionView,
    PAGE_SIZE, WORKBENCH_AGENTS,
};

pub const DEFAULT_AGENT: &str = "chat";

const LIVE_POLL_MS: u32 = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerLock {
    Unknown(String),
    Live(RunIdentity),
}

pub fn unknown_agent(agents: &[AgentSummary], summary: &SessionSummary) -> Option<String> {
    if agents.is_empty() || list::is_draft(&summary.owner) {
        return None;
    }
    let known = |name: &str| {
        name.is_empty()
            || WORKBENCH_AGENTS.contains(&name)
            || agents.iter().any(|agent| agent.name == name)
    };
    (!known(&summary.active) && !known(&summary.owner)).then(|| summary.active.clone())
}

pub fn live_note(by: &RunIdentity, me: &RunIdentity) -> String {
    let origin = by.origin();
    if by.user.is_empty() || by.user == me.user {
        format!("Live from {origin}. You can reply once this turn ends.")
    } else {
        format!(
            "Live from {} on {origin}. You can reply once this turn ends.",
            by.user
        )
    }
}

pub fn refresh_limit(loaded: usize) -> usize {
    loaded.max(1).div_ceil(PAGE_SIZE) * PAGE_SIZE
}

pub fn merge_origins(
    known: &mut Vec<loon_dive_ipc::SessionOrigin>,
    found: Vec<loon_dive_ipc::SessionOrigin>,
) {
    known.extend(found);
    known.sort();
    known.dedup();
}

pub fn merge_page(sessions: &mut Vec<SessionSummary>, page: Vec<SessionSummary>) {
    for row in page {
        if !sessions.iter().any(|known| known.id == row.id) {
            sessions.push(row);
        }
    }
}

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
    pub finished: bool,
    pub facts: Vec<(String, String)>,
    pub model: Option<loon_dive_ipc::ModelType>,
    pub recorded: bool,
    pub not_sent: Vec<(String, String)>,
}

impl CallDetail {
    pub fn shows_anything(&self) -> bool {
        !self.input.is_empty()
            || self.error.is_some()
            || !self.output.is_empty()
            || !self.facts.is_empty()
    }
}

#[derive(Clone, Copy)]
pub struct CallOpener {
    pub open: Callback<CallDetail>,
    pub current: Signal<Option<String>>,
}

#[derive(Clone, Copy)]
pub struct ChatState {
    pub sessions: RwSignal<Vec<SessionSummary>>,
    pub query: RwSignal<SessionQuery>,
    pub more: RwSignal<bool>,
    pub loading: RwSignal<bool>,
    pub shared: RwSignal<bool>,
    pub me: RwSignal<RunIdentity>,
    pub filtering: RwSignal<bool>,
    pub origins: RwSignal<Vec<loon_dive_ipc::SessionOrigin>>,
    listing: StoredValue<u64>,
    pub selected: RwSignal<Option<String>>,
    pub view: RwSignal<Option<SessionView>>,
    pub agents: RwSignal<Vec<AgentSummary>>,
    pub agent: RwSignal<String>,
    pub draft: RwSignal<String>,
    pub live: RwSignal<Option<Transcript>>,
    pub pending: RwSignal<Option<String>>,
    pub pending_images: RwSignal<Vec<String>>,
    pub attached: RwSignal<Vec<AttachedImage>>,
    pub attaching: RwSignal<usize>,
    pub attach_error: RwSignal<Option<String>>,
    pub sending: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub lost: RwSignal<Option<LostTurn>>,
    pub picked: RwSignal<u64>,
    pub call: RwSignal<Option<CallDetail>>,
    pub seed: RwSignal<Option<DraftStart>>,
    pub node: RwSignal<Option<String>>,
    pub notes: RwSignal<Vec<String>>,
    pub pane: RwSignal<Option<PaneView>>,
    pub pane_open: RwSignal<bool>,
    pub acting: RwSignal<bool>,
    pub testing: RwSignal<bool>,
    pub approved_tests: RwSignal<Vec<Option<String>>>,
    pub next_test: RwSignal<Vec<Option<String>>>,
    pub skipped: RwSignal<Option<String>>,
    pub saved: RwSignal<Option<SaveResult>>,
    pub shown: RwSignal<Option<u64>>,
    runs: StoredValue<u64>,
    parked: StoredValue<Vec<Parked>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LostTurn {
    pub session_id: String,
    pub run_id: String,
    pub last_seq: u64,
    text: String,
    images: Vec<String>,
}

impl LostTurn {
    pub fn message(&self) -> String {
        format!(
            "Lost connection to the shared store; the turn was stopped after entry {}.",
            self.last_seq
        )
    }
}

#[derive(Debug, Clone)]
struct Parked {
    run: u64,
    session: Option<String>,
    live: Option<Transcript>,
    pending: Option<String>,
    images: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneView {
    Network,
    Items,
    Evidence,
    Usage,
}

pub fn pane_views(attachments: &[AttachmentView], editing: bool) -> Vec<PaneView> {
    attachments
        .iter()
        .flat_map(|attachment| match attachment {
            AttachmentView::Network(network) if editing || network.network.is_edit() => {
                if sketching(&network.network) {
                    vec![PaneView::Network, PaneView::Items]
                } else {
                    vec![PaneView::Items]
                }
            }
            AttachmentView::Network(_) => vec![PaneView::Network],
            AttachmentView::Evidence(_) => vec![PaneView::Evidence],
        })
        .chain([PaneView::Usage])
        .collect()
}

pub fn sketching(network: &loon_dive_ipc::DraftNetwork) -> bool {
    network.restate.is_some() || network.interview.is_some() || network.designs.is_some()
}

pub const TEST_EDITS: &str = "Test the edits against the evidence.";

pub const FIX_TEST: &str = "The test failed. Fix what it found.";

pub fn test_failed(before: usize, network: &loon_dive_ipc::DraftNetwork) -> bool {
    network.tests.len() > before
        && !network.waiting_on_secrets
        && network.tests.last().is_some_and(|test| !test.passed)
}

pub fn test_message(evidence: bool) -> &'static str {
    if evidence {
        TEST_EDITS
    } else {
        "Test the edits. Suggest an input if there isn't one yet."
    }
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            sessions: RwSignal::new(Vec::new()),
            query: RwSignal::new(SessionQuery::default()),
            more: RwSignal::new(false),
            loading: RwSignal::new(false),
            shared: RwSignal::new(false),
            me: RwSignal::new(RunIdentity::default()),
            filtering: RwSignal::new(false),
            origins: RwSignal::new(Vec::new()),
            listing: StoredValue::new(0),
            selected: RwSignal::new(None),
            view: RwSignal::new(None),
            agents: RwSignal::new(Vec::new()),
            agent: RwSignal::new(DEFAULT_AGENT.to_string()),
            draft: RwSignal::new(String::new()),
            live: RwSignal::new(None),
            pending: RwSignal::new(None),
            pending_images: RwSignal::new(Vec::new()),
            attached: RwSignal::new(Vec::new()),
            attaching: RwSignal::new(0),
            attach_error: RwSignal::new(None),
            sending: RwSignal::new(false),
            error: RwSignal::new(None),
            lost: RwSignal::new(None),
            picked: RwSignal::new(0),
            call: RwSignal::new(None),
            seed: RwSignal::new(None),
            node: RwSignal::new(None),
            notes: RwSignal::new(Vec::new()),
            pane: RwSignal::new(None),
            pane_open: RwSignal::new(false),
            acting: RwSignal::new(false),
            testing: RwSignal::new(false),
            approved_tests: RwSignal::new(Vec::new()),
            next_test: RwSignal::new(Vec::new()),
            skipped: RwSignal::new(None),
            saved: RwSignal::new(None),
            shown: RwSignal::new(None),
            runs: StoredValue::new(0),
            parked: StoredValue::new(Vec::new()),
        }
    }

    pub fn reload(self) {
        self.call.set(None);
        self.selected.set(None);
        self.view.set(None);
        self.error.set(None);
        self.lost.set(None);
        self.query.set(SessionQuery::default());
        self.sessions.set(Vec::new());
        self.refresh_sessions();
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

    fn next_listing(self) -> u64 {
        let listing = self.listing.get_value() + 1;
        self.listing.set_value(listing);
        listing
    }

    pub fn apply_page(self, page: SessionPage) {
        self.sessions.set(page.sessions);
        self.more.set(page.more);
        self.shared.set(page.shared);
        self.me.set(page.me);
    }

    pub fn refresh_sessions(self) {
        let listing = self.next_listing();
        let query = SessionQuery {
            offset: 0,
            limit: refresh_limit(self.sessions.with_untracked(Vec::len)),
            ..self.query.get_untracked()
        };
        spawn_local(async move {
            let result = ipc::sessions(&query).await;
            if self.listing.get_value() != listing {
                return;
            }
            match result {
                Ok(page) => self.apply_page(page),
                Err(_) => {
                    self.sessions.set(Vec::new());
                    self.more.set(false);
                }
            }
        });
    }

    pub fn filter(self, query: SessionQuery) {
        self.query.set(query);
        self.sessions.set(Vec::new());
        self.more.set(false);
        self.loading.set(false);
        self.refresh_sessions();
    }

    pub fn load_more(self) {
        if !self.more.get_untracked() || self.loading.get_untracked() {
            return;
        }
        self.loading.set(true);
        let listing = self.listing.get_value();
        let query = SessionQuery {
            offset: self.sessions.with_untracked(Vec::len),
            limit: PAGE_SIZE,
            ..self.query.get_untracked()
        };
        spawn_local(async move {
            let result = ipc::sessions(&query).await;
            if self.listing.get_value() != listing {
                return;
            }
            self.loading.set(false);
            if let Ok(page) = result {
                self.more.set(page.more);
                self.sessions
                    .update(|sessions| merge_page(sessions, page.sessions));
            }
        });
    }

    pub fn composer_lock(self) -> Option<ComposerLock> {
        if self.sending.get() {
            return None;
        }
        let selected = self.selected.get()?;
        self.view.with(|view| {
            let view = view.as_ref().filter(|view| view.summary.id == selected)?;
            if let Some(live) = &view.live {
                return Some(ComposerLock::Live(live.clone()));
            }
            self.agents
                .with(|agents| unknown_agent(agents, &view.summary))
                .map(ComposerLock::Unknown)
        })
    }

    fn follow_live(self, id: String) {
        let picked = self.picked.get_untracked();
        spawn_local(async move {
            loop {
                crate::timing::sleep(LIVE_POLL_MS).await;
                let current = || {
                    self.picked.get_untracked() == picked
                        && self.selected.get_untracked().as_deref() == Some(id.as_str())
                        && !self.sending.get_untracked()
                };
                if !current() {
                    return;
                }
                let Ok(view) = ipc::session(&id).await else {
                    return;
                };
                if !current() {
                    return;
                }
                let still = view.live.is_some();
                self.view.set(Some(view));
                if !still {
                    self.refresh_sessions();
                    return;
                }
            }
        });
    }

    fn show_view(self, view: SessionView) {
        let live = view.live.is_some().then(|| view.summary.id.clone());
        self.view.set(Some(view));
        if let Some(id) = live {
            self.follow_live(id);
        }
    }

    fn park(self) {
        let Some(run) = self.shown.get_untracked() else {
            return;
        };
        let live = self.live.get_untracked();
        let session = live
            .as_ref()
            .and_then(|live| live.session.clone())
            .or_else(|| self.selected.get_untracked());
        self.parked.update_value(|parked| {
            parked.push(Parked {
                run,
                session,
                live,
                pending: self.pending.get_untracked(),
                images: self.pending_images.get_untracked(),
            })
        });
        self.shown.set(None);
        self.live.set(None);
        self.pending.set(None);
        self.pending_images.set(Vec::new());
        self.sending.set(false);
        self.refresh_sessions();
    }

    fn resume(self, session: &str) {
        let mut found = None;
        self.parked.update_value(|parked| {
            if let Some(at) = parked
                .iter()
                .position(|run| run.session.as_deref() == Some(session))
            {
                found = Some(parked.remove(at));
            }
        });
        if let Some(run) = found {
            self.live.set(run.live);
            self.pending.set(run.pending);
            self.pending_images.set(run.images);
            self.sending.set(true);
            self.shown.set(Some(run.run));
        }
    }

    fn reset(self) {
        self.park();
        self.call.set(None);
        self.seed.set(None);
        self.node.set(None);
        self.notes.set(Vec::new());
        self.pane.set(None);
        self.pane_open.set(false);
        self.skipped.set(None);
        self.saved.set(None);
        self.lost.set(None);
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

    pub fn has_attachment(self) -> bool {
        let selected = self.selected.get();
        let current = self.view.with(|view| {
            view.as_ref()
                .is_none_or(|view| Some(&view.summary.id) == selected.as_ref())
        });
        current
            && self
                .attachments()
                .iter()
                .any(|attachment| match attachment {
                    AttachmentView::Network(network) => !network.network.is_empty(),
                    AttachmentView::Evidence(_) => true,
                })
    }

    pub fn editing(self) -> bool {
        self.seed
            .with(|seed| seed.as_ref().is_some_and(DraftStart::is_edit))
            || self
                .attachments()
                .iter()
                .any(|attachment| match attachment {
                    AttachmentView::Network(network) => network.network.is_edit(),
                    AttachmentView::Evidence(_) => true,
                })
    }

    pub fn evidence(self) -> Option<EvidenceView> {
        self.attachments()
            .into_iter()
            .find_map(|attachment| match attachment {
                AttachmentView::Evidence(evidence) => Some(evidence),
                AttachmentView::Network(_) => None,
            })
    }

    pub fn source(self) -> Option<(String, String)> {
        let session = self.evidence()?.session;
        let title = self.sessions.with(|sessions| {
            sessions
                .iter()
                .find(|summary| summary.id == session)
                .map(|summary| summary.title.clone())
        })?;
        Some((session, title))
    }

    pub fn starting_agent(self) -> String {
        match self.seed.get() {
            Some(start) if start.is_edit() => "network_editor".to_string(),
            Some(start) if start.kind.is_none() => "front_desk".to_string(),
            Some(_) => "network_drafter".to_string(),
            None => self.agent.get(),
        }
    }

    pub fn network(self) -> Option<NetworkAttachmentView> {
        self.attachments()
            .into_iter()
            .find_map(|attachment| match attachment {
                AttachmentView::Network(network) => Some(network),
                AttachmentView::Evidence(_) => None,
            })
    }

    pub fn current_pane(self) -> PaneView {
        let views = pane_views(&self.attachments(), self.editing());
        self.pane
            .get()
            .filter(|chosen| views.contains(chosen))
            .unwrap_or(views[0])
    }

    pub fn start_draft(self, start: DraftStart) {
        if start.is_edit() {
            self.begin_edit(start);
            return;
        }
        match start.session.clone() {
            Some(id) => self.open(id),
            None => {
                self.new_chat();
                self.seed.set(Some(start));
            }
        }
    }

    pub fn begin_edit(self, start: DraftStart) {
        let start_now = start.evidence.is_some();
        self.open_edit(start, start_now);
    }

    fn open_edit(self, start: DraftStart, start_now: bool) {
        self.new_chat();
        self.seed.set(Some(start));
        if start_now {
            self.dispatch(String::new(), Vec::new());
        }
    }

    pub fn sends_empty(self) -> bool {
        self.selected.get().is_none()
            && self
                .seed
                .with(|seed| seed.as_ref().is_some_and(|start| start.evidence.is_some()))
    }

    pub fn edit_target(self, target: &improve::Target) {
        let Some(session) = self.selected.get_untracked() else {
            return;
        };
        self.open_edit(
            DraftStart::edit(
                target.items.clone(),
                Some(loon_dive_ipc::EvidenceSource {
                    session,
                    call: target.span.clone(),
                }),
            ),
            target.failed,
        );
    }

    pub fn improve_target(self, id: &str) -> Option<improve::Target> {
        if self.sending.get() {
            return None;
        }
        self.view.with(|view| {
            let view = view.as_ref()?;
            improve::target(&spans::Spans::new(view.spans.clone()), id, &view.editable)
        })
    }

    pub fn test_edits(self) {
        if self.evidence().is_some() {
            self.run_test();
            return;
        }
        let session = self.selected.get_untracked();
        self.next_test.update(|next| {
            if !next.contains(&session) {
                next.push(session);
            }
        });
        self.send_text(test_message(self.evidence().is_some()).to_string());
    }

    fn run_test(self) {
        let Some(session) = self.selected.get_untracked() else {
            return;
        };
        if self.testing.get_untracked() || self.sending.get_untracked() {
            return;
        }
        let before = self
            .network()
            .map(|attached| attached.network.tests.len())
            .unwrap_or_default();
        self.testing.set(true);
        self.error.set(None);
        spawn_local(async move {
            let failed = match ipc::attachment_act(
                &session,
                "network",
                "test",
                &serde_json::json!({}),
            )
            .await
            {
                Ok(result) => {
                    self.view.update(|view| {
                        if let Some(view) = view {
                            view.attachments = result.attachments;
                        }
                    });
                    self.refresh_view();
                    self.network()
                        .is_some_and(|attached| test_failed(before, &attached.network))
                }
                Err(problem) => {
                    self.error.set(Some(problem));
                    false
                }
            };
            self.testing.set(false);
            if failed && self.selected.get_untracked().as_deref() == Some(session.as_str()) {
                self.send_text(FIX_TEST.to_string());
            }
        });
    }

    fn take_next_test(self, session: &Option<String>) -> bool {
        let mut taken = false;
        self.next_test.update(|next| {
            if let Some(at) = next.iter().position(|seen| seen == session) {
                next.remove(at);
                taken = true;
            }
        });
        taken
    }

    pub fn skip_test(self) {
        self.skipped.set(self.selected.get_untracked());
        self.pane.set(Some(PaneView::Items));
    }

    pub fn save_shown(self) -> bool {
        let skipped = self.skipped.get().is_some() && self.skipped.get() == self.selected.get();
        self.network().is_some_and(|attached| {
            let network = &attached.network;
            network.is_edit() && network.changed() > 0 && (network.tested || skipped)
        })
    }

    pub fn act(
        self,
        kind: &'static str,
        action: &'static str,
        input: serde_json::Value,
        done: Callback<()>,
    ) {
        let Some(session) = self.selected.get_untracked() else {
            return;
        };
        self.acting.set(true);
        spawn_local(async move {
            match ipc::attachment_act(&session, kind, action, &input).await {
                Ok(result) => {
                    if let Some(message) = result.message {
                        self.notes.update(|notes| notes.push(message));
                    }
                    self.skipped.set(None);
                    self.saved.set(result.saved);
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
        self.resume(&id);
        spawn_local(async move {
            match ipc::session(&id).await {
                Ok(view) => self.show_view(view),
                Err(problem) => self.error.set(Some(problem)),
            }
        });
    }

    pub fn show(self, network: loon_dive_ipc::DraftNetwork, mut view: SessionView, busy: bool) {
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

    pub fn show_staged(self, staged: edit_fixtures::Staged, attachments: Vec<AttachmentView>) {
        self.reset();
        let mut view = staged.view;
        self.selected.set(Some(view.summary.id.clone()));
        view.attachments = attachments;
        if let Some(source) = staged.source {
            self.sessions.update(|sessions| {
                sessions.retain(|summary| summary.id != source.id);
                sessions.push(source);
            });
        }
        self.skipped
            .set(staged.skipped.then(|| view.summary.id.clone()));
        self.view.set(Some(view));
        self.pane.set(Some(staged.pane));
        self.call.set(staged.call);
        self.live
            .set(edit_fixtures::live(staged.question, staged.ran));
    }

    pub fn refresh_view(self) {
        let Some(id) = self.selected.get_untracked() else {
            return;
        };
        spawn_local(async move {
            if let Ok(view) = ipc::session(&id).await {
                self.show_view(view);
            }
        });
    }

    pub fn approve_tests(self) {
        let session = self.selected.get_untracked();
        self.approved_tests.update(|approved| {
            if !approved.contains(&session) {
                approved.push(session);
            }
        });
    }

    fn tests_approved(self, session: &Option<String>) -> bool {
        self.approved_tests
            .with_untracked(|approved| approved.contains(session))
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

    pub fn blocked_agent(self) -> Option<AgentSummary> {
        let agents = self.agents.get();
        blocked(
            &agents,
            &self.agent.get(),
            self.selected.get().is_some(),
            self.seed.get().is_some(),
        )
        .cloned()
    }

    pub fn send(self) {
        let agents = self.agents.get_untracked();
        if blocked(
            &agents,
            &self.agent.get_untracked(),
            self.selected.get_untracked().is_some(),
            self.seed.get_untracked().is_some(),
        )
        .is_some()
            || untrack(|| self.composer_lock()).is_some()
        {
            return;
        }
        let text = self.draft.get_untracked().trim().to_string();
        let images: Vec<String> = self
            .attached
            .get_untracked()
            .into_iter()
            .map(|image| image.blob)
            .collect();
        if (text.is_empty() && images.is_empty() && !untrack(|| self.sends_empty()))
            || self.sending.get_untracked()
            || self.testing.get_untracked()
            || self.attaching.get_untracked() > 0
        {
            return;
        }
        self.draft.set(String::new());
        self.attached.set(Vec::new());
        self.attach_error.set(None);
        self.dispatch(text, images);
    }

    pub fn send_text(self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        self.dispatch(text, Vec::new());
    }

    pub fn attach(self, files: Vec<web_sys::File>) {
        for file in files {
            if !file.type_().starts_with("image/") {
                self.attach_error.set(Some(format!(
                    "{} isn't an image. Attach a PNG, JPEG, GIF or WebP.",
                    file.name()
                )));
                continue;
            }
            self.attach_error.set(None);
            self.attaching.update(|count| *count += 1);
            spawn_local(async move {
                let name = file.name();
                let result = match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                    Ok(buffer) => {
                        use base64::Engine;
                        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                        ipc::attach_image(&name, &data).await
                    }
                    Err(_) => Err(format!("Couldn't read {name}.")),
                };
                match result {
                    Ok(image) => self.attached.update(|attached| {
                        if !attached.iter().any(|known| known.blob == image.blob) {
                            attached.push(image);
                        }
                    }),
                    Err(problem) => self.attach_error.set(Some(problem)),
                }
                self.attaching
                    .update(|count| *count = count.saturating_sub(1));
            });
        }
    }

    pub fn detach(self, blob: &str) {
        self.attached
            .update(|attached| attached.retain(|image| image.blob != blob));
    }

    pub fn retry(self) {
        if self.sending.get_untracked() {
            return;
        }
        if let Some(lost) = self.lost.get_untracked() {
            self.dispatch_as(lost.text.clone(), lost.images.clone(), Some(lost));
        }
    }

    fn dispatch(self, text: String, images: Vec<String>) {
        self.dispatch_as(text, images, None);
    }

    fn dispatch_as(self, text: String, images: Vec<String>, retry: Option<LostTurn>) {
        if self.sending.get_untracked() {
            return;
        }
        self.skipped.set(None);
        self.lost.set(None);
        let (session, retry_of) = match &retry {
            Some(lost) => (Some(lost.session_id.clone()), Some(lost.run_id.clone())),
            None => (self.selected.get_untracked(), None),
        };
        let seed = session
            .is_none()
            .then(|| self.seed.get_untracked())
            .flatten();
        let agent = (session.is_none() && seed.is_none()).then(|| self.agent.get_untracked());
        let run = self.runs.get_value() + 1;
        self.runs.set_value(run);
        self.shown.set(Some(run));
        self.sending.set(true);
        self.error.set(None);
        self.pending
            .set((!text.trim().is_empty() || !images.is_empty()).then(|| text.clone()));
        self.pending_images.set(images.clone());
        self.live
            .set(Some(Transcript::started(js_sys::Date::now())));
        let key = session.clone();
        spawn_local(async move {
            let live = self.live;
            let caught = std::rc::Rc::new(std::cell::RefCell::new(None));
            let catch = caught.clone();
            let result = ipc::send_message(
                session.as_deref(),
                agent.as_deref(),
                seed.as_ref(),
                &text,
                &images,
                retry_of.as_deref(),
                move |mut event| {
                    if let RunEvent::StoreLost {
                        session_id,
                        run_id,
                        last_seq,
                        ..
                    } = &event
                    {
                        *catch.borrow_mut() = Some((session_id.clone(), run_id.clone(), *last_seq));
                    }
                    if let RunEvent::Ask {
                        id,
                        step,
                        schema,
                        default,
                        detail,
                        ..
                    } = &event
                    {
                        let fields = ask::fields(schema);
                        let approval = if !ask::is_test_approval(step, &fields) {
                            None
                        } else if self.tests_approved(&key) {
                            Some(loon_dive_ipc::TestApproval::AllInChat)
                        } else if step == "test_network" && self.take_next_test(&key) {
                            Some(loon_dive_ipc::TestApproval::Requested)
                        } else {
                            None
                        };
                        if let Some(approval) = approval {
                            let (id, answer) = (*id, ask::approval(&fields, default.as_ref()));
                            spawn_local(async move {
                                let _ = ipc::answer(id, Some(answer)).await;
                            });
                            match detail {
                                Some(loon_dive_ipc::AskDetail::TestRun(detail)) => {
                                    event = RunEvent::Tested {
                                        step: step.clone(),
                                        detail: detail.clone(),
                                        approval,
                                    };
                                }
                                None => return,
                            }
                        }
                    }
                    if self.shown.get_untracked() == Some(run) {
                        live.update(|live| {
                            if let Some(live) = live {
                                live.apply_at(event, js_sys::Date::now());
                            }
                        });
                        return;
                    }
                    self.parked.update_value(|parked| {
                        if let Some(parked) = parked.iter_mut().find(|parked| parked.run == run) {
                            if let Some(live) = &mut parked.live {
                                live.apply_at(event, js_sys::Date::now());
                                if parked.session.is_none() {
                                    parked.session = live.session.clone();
                                }
                            }
                        }
                    });
                },
            )
            .await;
            if self.shown.get_untracked() != Some(run) {
                self.parked
                    .update_value(|parked| parked.retain(|parked| parked.run != run));
                self.next_test
                    .update(|next| next.retain(|key| *key != session));
                self.refresh_sessions();
                if let Ok(sent) = &result {
                    if sent.session_id.is_some() && sent.session_id == self.selected.get_untracked()
                    {
                        self.refresh_view();
                    }
                }
                return;
            }
            let lost = caught.borrow_mut().take();
            let reopen = match (&result, &lost) {
                (Ok(sent), _) => sent.session_id.clone(),
                (Err(_), Some((lost, _, _))) => Some(lost.clone()),
                (Err(_), None) => session.clone(),
            };
            match (result, lost) {
                (Err(_), Some((session_id, run_id, last_seq))) => self.lost.set(Some(LostTurn {
                    session_id,
                    run_id,
                    last_seq,
                    text: text.clone(),
                    images: images.clone(),
                })),
                (Err(problem), None) if problem == loon_dive_ipc::LOST_NOT_EXPIRED => {
                    self.lost.set(retry.clone());
                    self.error.set(Some(problem));
                }
                (Err(problem), None) if problem != "cancelled" => self.error.set(Some(problem)),
                _ => {}
            }
            if let Some(id) = reopen {
                if session.is_none() {
                    self.approved_tests.update(|approved| {
                        if let Some(new) = approved.iter_mut().find(|key| key.is_none()) {
                            *new = Some(id.clone());
                        }
                    });
                }
                self.next_test
                    .update(|next| next.retain(|key| *key != session));
                self.seed.set(None);
                self.selected.set(Some(id.clone()));
                if let Ok(view) = ipc::session(&id).await {
                    if matches!(
                        view.entries.last(),
                        Some(loon_dive_ipc::EntryView::Failed { .. })
                    ) {
                        self.error.set(None);
                    }
                    self.view.set(Some(view));
                }
            }
            self.refresh_sessions();
            self.live.set(None);
            self.pending.set(None);
            self.pending_images.set(Vec::new());
            self.sending.set(false);
            self.shown.set(None);
            if let Some(id) = self.view.with_untracked(|view| {
                view.as_ref()
                    .filter(|view| view.live.is_some())
                    .map(|view| view.summary.id.clone())
            }) {
                self.follow_live(id);
            }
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

pub fn edit_title(start: &DraftStart, evidence: Option<&EvidenceView>) -> String {
    let verb = match (evidence, &start.evidence) {
        (Some(evidence), _) if evidence.error.is_some() => "Fix",
        (Some(_), _) | (None, Some(_)) => "Improve",
        (None, None) => "Edit",
    };
    let named: Vec<String> = start
        .items
        .iter()
        .map(|item| format!("{} {}", item.kind.label(), item.name))
        .collect();
    format!("{verb} {}", named.join(", "))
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

pub fn blocked<'a>(
    agents: &'a [AgentSummary],
    agent: &str,
    session_open: bool,
    seeded: bool,
) -> Option<&'a AgentSummary> {
    if session_open || seeded {
        return None;
    }
    agents
        .iter()
        .find(|summary| summary.name == agent && !summary.missing.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::EditItem;

    #[test]
    fn an_edit_is_titled_like_the_session_graph_opens() {
        let item = EditItem {
            kind: loon_dive_ipc::DraftKind::Plan,
            name: "scored_search".into(),
        };
        let plain = DraftStart::edit(vec![item.clone()], None);
        assert_eq!(edit_title(&plain, None), "Edit plan scored_search");
        let from_call = DraftStart::edit(
            vec![item],
            Some(loon_dive_ipc::EvidenceSource {
                session: "t".into(),
                call: "c".into(),
            }),
        );
        assert_eq!(edit_title(&from_call, None), "Improve plan scored_search");
    }

    #[test]
    fn edit_sessions_show_items_and_evidence_before_usage() {
        let network = AttachmentView::Network(NetworkAttachmentView {
            state: loon_dive_ipc::AttachmentState::Open,
            saved: None,
            network: loon_dive_ipc::DraftNetwork::default(),
            item: None,
        });
        assert_eq!(
            pane_views(std::slice::from_ref(&network), false),
            [PaneView::Network, PaneView::Usage]
        );
        let evidence = AttachmentView::Evidence(EvidenceView {
            session: "t".into(),
            call: None,
            item: EditItem {
                kind: loon_dive_ipc::DraftKind::Tool,
                name: "x".into(),
            },
            input: serde_json::Value::Null,
            output: None,
            error: None,
            input_fields: Vec::new(),
            output_fields: Vec::new(),
        });
        assert_eq!(
            pane_views(&[network, evidence.clone()], true),
            [PaneView::Items, PaneView::Evidence, PaneView::Usage]
        );
        let sketched = AttachmentView::Network(NetworkAttachmentView {
            state: loon_dive_ipc::AttachmentState::Open,
            saved: None,
            network: loon_dive_ipc::DraftNetwork {
                restate: Some(loon_dive_ipc::DraftRestate::default()),
                ..loon_dive_ipc::DraftNetwork::default()
            },
            item: None,
        });
        assert_eq!(
            pane_views(&[sketched, evidence], true),
            [
                PaneView::Network,
                PaneView::Items,
                PaneView::Evidence,
                PaneView::Usage
            ]
        );
        assert_eq!(pane_views(&[], false), [PaneView::Usage]);
    }

    #[test]
    fn only_a_new_failed_test_asks_the_editor_to_fix_it() {
        let run = |passed| loon_dive_ipc::DraftTest {
            entry: "chat".into(),
            message: "m".into(),
            passed,
            ran: Vec::new(),
            answer: "a".into(),
            reason: None,
        };
        let mut network = loon_dive_ipc::DraftNetwork {
            tests: vec![run(false)],
            ..Default::default()
        };
        assert!(test_failed(0, &network));
        assert!(!test_failed(1, &network));
        network.waiting_on_secrets = true;
        assert!(!test_failed(0, &network));
        network.waiting_on_secrets = false;
        network.tests = vec![run(true)];
        assert!(!test_failed(0, &network));
    }

    #[test]
    fn a_handed_off_session_shows_its_route() {
        assert_eq!(
            route("triage", "release_notes"),
            "triage \u{2192} release_notes"
        );
        assert_eq!(route("chat", "chat"), "chat");
        assert_eq!(route("", "chat"), "chat");
    }

    fn agent(name: &str) -> AgentSummary {
        AgentSummary {
            name: name.into(),
            description: String::new(),
            source: String::new(),
            scope: Default::default(),
            missing: Vec::new(),
        }
    }

    fn session(owner: &str, active: &str) -> SessionSummary {
        SessionSummary {
            owner: owner.into(),
            active: active.into(),
            ..SessionSummary::default()
        }
    }

    #[test]
    fn a_session_whose_agents_are_not_installed_here_is_read_only() {
        let agents = [agent("chat"), agent("support")];
        assert_eq!(
            unknown_agent(&agents, &session("billing", "billing")).as_deref(),
            Some("billing")
        );
        assert_eq!(unknown_agent(&agents, &session("support", "billing")), None);
        assert_eq!(unknown_agent(&agents, &session("chat", "chat")), None);
        assert_eq!(
            unknown_agent(&agents, &session("network_drafter", "x")),
            None
        );
        assert_eq!(unknown_agent(&[], &session("billing", "billing")), None);
    }

    #[test]
    fn a_live_session_says_where_its_turn_runs() {
        let me = RunIdentity {
            user: "ada@example.com".into(),
            ..RunIdentity::default()
        };
        let api = RunIdentity {
            user: "bo@example.com".into(),
            tenant: "acme".into(),
            deployment: "api".into(),
            environment: "production".into(),
        };
        assert_eq!(
            live_note(&api, &me),
            "Live from bo@example.com on api \u{b7} production. You can reply once this turn ends."
        );
        let elsewhere = RunIdentity {
            user: me.user.clone(),
            ..api
        };
        assert_eq!(
            live_note(&elsewhere, &me),
            "Live from api \u{b7} production. You can reply once this turn ends."
        );
    }

    #[test]
    fn a_refresh_reloads_the_pages_already_shown_and_a_page_adds_only_new_rows() {
        assert_eq!(refresh_limit(0), 100);
        assert_eq!(refresh_limit(100), 100);
        assert_eq!(refresh_limit(150), 200);
        let row = |id: &str| SessionSummary {
            id: id.into(),
            ..SessionSummary::default()
        };
        let mut shown = vec![row("a"), row("b")];
        merge_page(&mut shown, vec![row("b"), row("c")]);
        assert_eq!(
            shown.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
    }

    #[test]
    fn ages_read_like_the_canvas_session_list() {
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
