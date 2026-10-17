use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::header::DetailHeader;
use crate::ds::source::Source;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::ask;
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    DraftEvent, DraftItem, DraftKind, DraftNetwork, DraftStart, SaveChoice, ThreadView,
};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Approval {
    pub id: u64,
    pub tool: String,
    pub prompt: Option<String>,
    pub schema: Value,
    pub default: Option<Value>,
}

#[derive(Clone, Copy)]
pub struct DraftState {
    pub open: RwSignal<bool>,
    pub active: RwSignal<String>,
    pub item: RwSignal<Option<DraftItem>>,
    pub network: RwSignal<DraftNetwork>,
    pub selected: RwSignal<Option<String>>,
    pub thread: RwSignal<Option<String>>,
    pub view: RwSignal<Option<ThreadView>>,
    pub live: RwSignal<Option<Transcript>>,
    pub pending: RwSignal<Option<String>>,
    pub notes: RwSignal<Vec<String>>,
    pub busy: RwSignal<bool>,
    pub approvals: RwSignal<Vec<Approval>>,
    pub draft: RwSignal<String>,
    pub error: RwSignal<Option<String>>,
}

pub fn kind_of(kind: DraftKind) -> Kind {
    match kind {
        DraftKind::Agent => Kind::Agent,
        DraftKind::Plan => Kind::Plan,
        DraftKind::Tool => Kind::Tool,
    }
}

impl DraftState {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            active: RwSignal::new(String::new()),
            item: RwSignal::new(None),
            network: RwSignal::new(DraftNetwork::default()),
            selected: RwSignal::new(None),
            thread: RwSignal::new(None),
            view: RwSignal::new(None),
            live: RwSignal::new(None),
            pending: RwSignal::new(None),
            notes: RwSignal::new(Vec::new()),
            busy: RwSignal::new(false),
            approvals: RwSignal::new(Vec::new()),
            draft: RwSignal::new(String::new()),
            error: RwSignal::new(None),
        }
    }

    fn clear(self) {
        self.thread.set(None);
        self.view.set(None);
        self.live.set(None);
        self.pending.set(None);
        self.notes.set(Vec::new());
        self.item.set(None);
        self.selected.set(None);
        self.error.set(None);
        self.approvals.set(Vec::new());
    }

    pub fn start(self, start: DraftStart) {
        self.clear();
        self.network.set(DraftNetwork::default());
        self.open.set(true);
        self.busy.set(true);
        spawn_local(async move {
            let result = ipc::draft_open(&start, move |event| self.on_event(event)).await;
            match result {
                Ok(opened) => {
                    self.active.set(opened.active);
                    self.item.set(opened.item);
                    self.network.set(opened.network);
                    self.thread.set(opened.thread);
                    self.reload().await;
                }
                Err(problem) => self.error.set(Some(problem)),
            }
            self.busy.set(false);
        });
    }

    async fn reload(self) {
        let Some(id) = self.thread.get_untracked() else {
            return;
        };
        match ipc::thread(&id).await {
            Ok(view) => self.view.set(Some(view)),
            Err(problem) => self.error.set(Some(problem)),
        }
    }

    pub fn secret_set(self, name: &str) {
        self.network.update(|network| {
            for secret in network
                .nodes
                .iter_mut()
                .flat_map(|node| node.secrets.iter_mut())
                .filter(|secret| secret.name == name)
            {
                secret.set = true;
            }
        });
    }

    fn on_event(self, event: DraftEvent) {
        match event {
            DraftEvent::Run { event } => self.live.update(|live| {
                if let Some(live) = live {
                    live.apply_at(event, js_sys::Date::now());
                }
            }),
            DraftEvent::Item { item } => self.item.set(item),
            DraftEvent::Network { network } => self.network.set(*network),
            DraftEvent::ActiveAgent { name, .. } => self.active.set(name),
            DraftEvent::Notice { text } => self.notes.update(|notes| notes.push(text)),
            DraftEvent::Saved { message, .. } => self.notes.update(|notes| notes.push(message)),
            DraftEvent::Ask {
                id,
                tool,
                prompt,
                schema,
                default,
            } => self.approvals.update(|queue| {
                queue.push(Approval {
                    id,
                    tool,
                    prompt,
                    schema,
                    default,
                })
            }),
        }
    }

    pub fn show(self, network: DraftNetwork, view: ThreadView, busy: bool) {
        self.clear();
        self.open.set(true);
        self.active.set(view.summary.active.clone());
        self.network.set(network);
        self.thread.set(Some(view.summary.id.clone()));
        self.view.set(Some(view));
        self.busy.set(busy);
        if busy {
            self.live
                .set(Some(Transcript::started(js_sys::Date::now())));
        }
    }

    pub fn send(self) {
        let text = self.draft.get_untracked().trim().to_string();
        if text.is_empty() || self.busy.get_untracked() {
            return;
        }
        self.draft.set(String::new());
        self.send_text(text);
    }

    pub fn send_text(self, text: String) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        self.pending.set(Some(text.clone()));
        self.live
            .set(Some(Transcript::started(js_sys::Date::now())));
        spawn_local(async move {
            match ipc::draft_send(&text).await {
                Ok(sent) => {
                    self.active.set(sent.active);
                    if sent.thread_id.is_some() {
                        self.thread.set(sent.thread_id);
                    }
                }
                Err(problem) => self.error.set(Some(problem)),
            }
            self.reload().await;
            self.live.set(None);
            self.pending.set(None);
            self.busy.set(false);
        });
    }

    pub fn answer(self, id: u64, approve: bool, value: Option<Value>) {
        self.approvals
            .update(|queue| queue.retain(|approval| approval.id != id));
        spawn_local(async move {
            let _ = ipc::draft_answer(id, approve, value).await;
        });
    }

    pub fn close(self) {
        self.open.set(false);
        spawn_local(async move {
            let _ = ipc::draft_close().await;
        });
    }

    pub async fn delete(self) {
        self.open.set(false);
        if let Err(problem) = ipc::draft_delete().await {
            self.error.set(Some(problem));
        }
    }
}

#[component]
pub fn DraftPage(state: DraftState, on_delete: Callback<()>) -> impl IntoView {
    let follow = super::follow::Follow::new();
    follow.watch(move || {
        state.view.track();
        state.live.track();
        state.pending.track();
        state.notes.track();
        state.approvals.track();
        state.busy.track();
        state.error.track();
    });
    view! {
        <Show
            when=move || !super::start::draft_blank(state)
            fallback=move || view! { <super::start::DraftStartPage state /> }
        >
        <section class="chat" aria-label="Draft">
            <header class="chat-head">
                <div class="chat-head-title">
                    <h1>"Draft"</h1>
                    {move || (!state.active.get().is_empty()).then(|| view! { <Chip kind=Kind::Agent name=state.active.get() /> })}
                </div>
                <Button variant=Variant::Ghost on_click=on_delete>"Delete"</Button>
            </header>
            <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
                <div class="chat-entries">
                    <super::thread::ThreadEntries
                        view=Signal::derive(move || state.view.get())
                        pending=Signal::derive(move || state.pending.get())
                        live=Signal::derive(move || state.live.get())
                        author=Signal::derive(move || state.active.get())
                    />
                    {move || state.notes.get().into_iter().map(|note| view! { <p class="msg-meta">{note}</p> }).collect_view()}
                    {move || {
                        let queue = state.approvals.get();
                        let waiting = queue.len();
                        queue.into_iter().next().map(|approval| view! { <ApprovalForm state approval waiting /> })
                    }}
                    {move || {
                        let waiting = state.approvals.get().len();
                        let quiet = state.live.get().is_some() && waiting == 0;
                        (state.busy.get() && !quiet).then(|| {
                            let text = match waiting {
                                0 => "working".to_string(),
                                1 => "waiting for your approval".to_string(),
                                n => format!("waiting for {n} approvals"),
                            };
                            view! { <StatusLabel status=Status::Running text=text /> }
                        })
                    }}
                    {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
                </div>
            </div>
            <form class="composer" on:submit=move |event| { event.prevent_default(); state.send(); }>
                <div class="composer-inner">
                    <div class="composer-agent">
                        <span>"Talking to"</span>
                        {move || (!state.active.get().is_empty()).then(|| view! { <Chip kind=Kind::Agent name=state.active.get() /> })}
                    </div>
                    <div class="composer-box">
                        <textarea
                            rows="2"
                            placeholder=move || if state.network.get().testing.is_some() {
                                "Wait for the test to finish".to_string()
                            } else {
                                format!("Reply to {}", state.active.get())
                            }
                            aria-label="Message"
                            prop:value=move || state.draft.get()
                            on:input=move |event| state.draft.set(event_target_value(&event))
                            on:keydown=move |event| {
                                if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                                    event.prevent_default();
                                    state.send();
                                }
                            }
                        ></textarea>
                        <button type="submit" class="composer-send" aria-label="Send" title="Send (Enter)">
                            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                        </button>
                    </div>
                </div>
            </form>
        </section>
        </Show>
    }
}

#[component]
fn ApprovalForm(state: DraftState, approval: Approval, waiting: usize) -> impl IntoView {
    let id = approval.id;
    let fields = ask::fields(&approval.schema);
    let values = RwSignal::new(
        fields
            .iter()
            .map(|f| (f.name.clone(), String::new()))
            .collect::<Vec<_>>(),
    );
    let has_fields = !fields.is_empty() && approval.default.is_none();
    let submit_fields = fields.clone();
    let approve = Callback::new(move |_: ()| {
        if has_fields {
            if let Ok(value) = ask::answer(&submit_fields, &values.get_untracked()) {
                state.answer(id, true, Some(value));
            }
        } else {
            state.answer(id, true, None);
        }
    });
    view! {
        <div class="question">
            <p class="question-prompt">
                {format!("{} wants your go-ahead", approval.tool)}
                {(waiting > 1).then(|| view! { <span class="muted">{format!(" · 1 of {waiting}")}</span> })}
            </p>
            {match approval.prompt.clone() {
                Some(prompt) => view! { <pre class="yaml">{prompt}</pre> }.into_any(),
                None => approval.default.clone().map(|default| view! { <pre class="yaml">{serde_json::to_string_pretty(&default).unwrap_or_default()}</pre> }).into_any(),
            }}
            {has_fields.then(|| fields.into_iter().map(|field| {
                let key = field.name.clone();
                view! {
                    <label class="question-field">
                        <span>{field.title.clone()}</span>
                        <input on:input=move |event| {
                            let text = event_target_value(&event);
                            values.update(|values| if let Some(entry) = values.iter_mut().find(|(n, _)| *n == key) { entry.1 = text; });
                        } />
                    </label>
                }
            }).collect_view())}
            <div class="question-actions">
                <Button variant=Variant::Primary on_click=approve>"Approve"</Button>
                <Button on_click=Callback::new(move |_| state.answer(id, false, None))>"Decline"</Button>
            </div>
        </div>
    }
}

#[component]
pub fn DraftPane(
    state: DraftState,
    refresh: Callback<()>,
    set_secret: Callback<(String, String)>,
) -> impl IntoView {
    let saving = RwSignal::new(false);
    let save = Callback::new(move |choice: SaveChoice| {
        saving.set(true);
        spawn_local(async move {
            match ipc::draft_save(Some(choice)).await {
                Ok(message) => {
                    state.notes.update(|notes| notes.push(message));
                    refresh.run(());
                }
                Err(problem) => state.error.set(Some(problem)),
            }
            saving.set(false);
        });
    });
    let discard = Callback::new(move |_: ()| {
        spawn_local(async move {
            if let Ok(Some(message)) = ipc::draft_discard().await {
                state.notes.update(|notes| notes.push(message));
            }
        });
    });
    view! {
        <section class="detail-panel" aria-label="Draft pane">
            {move || {
                let network = state.network.get();
                (!network.is_empty()).then(|| view! { <super::network::NetworkPane state network save discard saving set_secret /> })
            }}
            {move || state.network.get().is_empty().then(|| view! { <h2>"Draft pane"</h2> })}
            {move || if !state.network.get().is_empty() { ().into_any() } else { match state.item.get() {
                None => view! { <p class="muted">"Nothing drafted yet. Describe what you want to build."</p> }.into_any(),
                Some(item) => {
                    let kind = kind_of(item.kind);
                    let name = item
                        .yaml
                        .lines()
                        .find_map(|line| line.strip_prefix("name: ").or_else(|| line.strip_prefix("identifier: ")))
                        .unwrap_or("untitled")
                        .trim()
                        .to_string();
                    view! {
                        <DetailHeader kind name source=Source::NotSaved />
                        <div class="row-actions">
                            {if item.problems.is_empty() {
                                view! { <StatusLabel status=Status::Ready text="valid" /> }.into_any()
                            } else {
                                view! { <StatusLabel status=Status::Failed text=format!("{} problems", item.problems.len()) /> }.into_any()
                            }}
                            {item.tested.then(|| view! { <StatusLabel status=Status::Done text="tested" /> })}
                        </div>
                        {(!item.problems.is_empty()).then(|| view! {
                            <ul class="problem-list">{item.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
                        })}
                        {item.last_run.clone().map(|run| view! {
                            <h2>"Last test"</h2>
                            <pre class="yaml">{serde_json::to_string_pretty(&run).unwrap_or_default()}</pre>
                        })}
                        <h2>"YAML"</h2>
                        <Yaml text=item.yaml.clone() />
                        <div class="row-actions">
                            <Button variant=Variant::Primary on_click=Callback::new(move |_| save.run(SaveChoice::default())) disabled=saving.get_untracked()>"Save"</Button>
                            <Button variant=Variant::Ghost on_click=discard>"Discard"</Button>
                        </div>
                    }
                    .into_any()
                }
            }}}
        </section>
    }
}
