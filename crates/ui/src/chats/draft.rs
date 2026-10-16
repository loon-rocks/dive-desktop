use super::turn::{markdown_view, tool_row, TurnHead};
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::draft_row::{DraftRow, DraftState as RowState};
use crate::ds::header::DetailHeader;
use crate::ds::source::Source;
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::ask;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    DraftEvent, DraftItem, DraftKind, DraftNetwork, DraftNode, DraftStart, NodeStatus,
};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum DraftLine {
    User(String),
    Agent { author: String, text: String },
    Tool { name: String, state: Option<bool> },
    Note(String),
}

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
    pub lines: RwSignal<Vec<DraftLine>>,
    pub live: RwSignal<String>,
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

pub fn apply(lines: &mut Vec<DraftLine>, event: &DraftEvent) {
    match event {
        DraftEvent::ToolStarted { name } => lines.push(DraftLine::Tool {
            name: name.clone(),
            state: None,
        }),
        DraftEvent::ToolFinished { name, is_error } => {
            if let Some(DraftLine::Tool { state, .. }) = lines
                .iter_mut()
                .rev()
                .find(|line| matches!(line, DraftLine::Tool { name: n, state: None } if n == name))
            {
                *state = Some(!*is_error);
            }
        }
        DraftEvent::ActiveAgent { name, note } => lines.push(DraftLine::Note(match note {
            Some(note) => format!("now with {name}: {note}"),
            None => format!("now with {name}"),
        })),
        DraftEvent::Notice { text } => lines.push(DraftLine::Note(text.clone())),
        DraftEvent::Saved { message, .. } => lines.push(DraftLine::Note(message.clone())),
        _ => {}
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
            lines: RwSignal::new(Vec::new()),
            live: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
            approvals: RwSignal::new(Vec::new()),
            draft: RwSignal::new(String::new()),
            error: RwSignal::new(None),
        }
    }

    pub fn start(self, start: DraftStart) {
        self.lines.set(Vec::new());
        self.live.set(String::new());
        self.item.set(None);
        self.network.set(DraftNetwork::default());
        self.selected.set(None);
        self.error.set(None);
        self.approvals.set(Vec::new());
        self.open.set(true);
        self.busy.set(true);
        spawn_local(async move {
            let result = ipc::draft_open(&start, move |event| self.on_event(event)).await;
            match result {
                Ok(opened) => {
                    self.active.set(opened.active);
                    self.item.set(opened.item);
                    self.network.set(opened.network);
                }
                Err(problem) => self.error.set(Some(problem)),
            }
            self.busy.set(false);
        });
    }

    fn on_event(self, event: DraftEvent) {
        match &event {
            DraftEvent::Delta { text } => self.live.update(|live| live.push_str(text)),
            DraftEvent::Item { item } => self.item.set(item.clone()),
            DraftEvent::Network { network } => self.network.set(network.clone()),
            DraftEvent::ActiveAgent { name, .. } => self.active.set(name.clone()),
            DraftEvent::Ask {
                id,
                tool,
                prompt,
                schema,
                default,
            } => self.approvals.update(|queue| {
                queue.push(Approval {
                    id: *id,
                    tool: tool.clone(),
                    prompt: prompt.clone(),
                    schema: schema.clone(),
                    default: default.clone(),
                })
            }),
            _ => {}
        }
        self.lines.update(|lines| apply(lines, &event));
    }

    pub fn send(self) {
        let text = self.draft.get_untracked().trim().to_string();
        if text.is_empty() || self.busy.get_untracked() {
            return;
        }
        self.draft.set(String::new());
        self.lines
            .update(|lines| lines.push(DraftLine::User(text.clone())));
        self.busy.set(true);
        self.error.set(None);
        spawn_local(async move {
            let result = ipc::draft_send(&text).await;
            let streamed = self.live.get_untracked();
            self.live.set(String::new());
            match result {
                Ok(reply) => {
                    let text = if reply.trim().is_empty() {
                        streamed
                    } else {
                        reply
                    };
                    if !text.trim().is_empty() {
                        let author = self.active.get_untracked();
                        self.lines
                            .update(|lines| lines.push(DraftLine::Agent { author, text }));
                    }
                }
                Err(problem) => self.error.set(Some(problem)),
            }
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
}

#[component]
pub fn DraftPage(state: DraftState) -> impl IntoView {
    let follow = super::follow::Follow::new();
    follow.watch(move || {
        state.lines.track();
        state.live.track();
        state.approvals.track();
        state.busy.track();
        state.error.track();
    });
    view! {
        <section class="chat" aria-label="Draft">
            <header class="chat-head">
                <h1>"Draft"</h1>
                {move || (!state.active.get().is_empty()).then(|| view! { <Chip kind=Kind::Agent name=state.active.get() /> })}
                <span class="ds-spacer"></span>
                <Button variant=Variant::Ghost on_click=Callback::new(move |_| state.close())>"Close draft"</Button>
            </header>
            <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
                <div class="chat-entries">
                    {move || render_lines(state.lines.get(), state.live.get(), state.active.get())}
                    {move || {
                        let queue = state.approvals.get();
                        let waiting = queue.len();
                        queue.into_iter().next().map(|approval| view! { <ApprovalForm state approval waiting /> })
                    }}
                    {move || state.busy.get().then(|| {
                        let waiting = state.approvals.get().len();
                        let text = match waiting {
                            0 => "working".to_string(),
                            1 => "waiting for your approval".to_string(),
                            n => format!("waiting for {n} approvals"),
                        };
                        view! { <StatusLabel status=Status::Running text=text /> }
                    })}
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
                            placeholder=move || format!("Reply to {}", state.active.get())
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
    }
}

fn render_lines(lines: Vec<DraftLine>, live: String, active: String) -> Vec<AnyView> {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut tools: Vec<AnyView> = Vec::new();
    let card = |tools: &mut Vec<AnyView>| {
        (!tools.is_empty()).then(|| {
            let rows = std::mem::take(tools);
            view! { <div class="call-card">{rows}</div> }.into_any()
        })
    };
    for line in lines {
        match line {
            DraftLine::Tool { name, state } => {
                let (glyph, class, label) = match state {
                    None => (Glyph::Spin, "call-status running", "running"),
                    Some(true) => (Glyph::Check, "call-status done", "done"),
                    Some(false) => (Glyph::Cross, "call-status failed", "failed"),
                };
                tools.push(tool_row(
                    name,
                    Some(glyph),
                    class,
                    label,
                    String::new(),
                    None,
                ));
            }
            DraftLine::Agent { author, text } => {
                let calls = card(&mut tools);
                parts.push(
                    view! {
                        <div class="turn">
                            <TurnHead author />
                            {calls}
                            {markdown_view(&text)}
                        </div>
                    }
                    .into_any(),
                );
            }
            DraftLine::User(text) => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                parts.push(view! { <div class="msg-user">{text}</div> }.into_any());
            }
            DraftLine::Note(text) => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                parts.push(view! { <p class="msg-meta">{text}</p> }.into_any());
            }
        }
    }
    let calls = card(&mut tools);
    if calls.is_some() || !live.is_empty() {
        parts.push(
            view! {
                <div class="turn live">
                    <TurnHead author=active />
                    {calls}
                    {(!live.is_empty()).then(|| markdown_view(&live))}
                </div>
            }
            .into_any(),
        );
    }
    parts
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
pub fn DraftPane(state: DraftState, refresh: Callback<()>) -> impl IntoView {
    let saving = RwSignal::new(false);
    let save = Callback::new(move |_: ()| {
        saving.set(true);
        spawn_local(async move {
            match ipc::draft_save().await {
                Ok(message) => {
                    state
                        .lines
                        .update(|lines| lines.push(DraftLine::Note(message)));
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
                state
                    .lines
                    .update(|lines| lines.push(DraftLine::Note(message)));
            }
        });
    });
    view! {
        <section class="detail-panel" aria-label="Draft pane">
            {move || {
                let network = state.network.get();
                (!network.is_empty()).then(|| view! { <NetworkPane state network save discard saving /> })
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
                            <Button variant=Variant::Primary on_click=save disabled=saving.get_untracked()>"Save"</Button>
                            <Button variant=Variant::Ghost on_click=discard>"Discard"</Button>
                        </div>
                    }
                    .into_any()
                }
            }}}
        </section>
    }
}

pub fn row_state(status: NodeStatus) -> RowState {
    match status {
        NodeStatus::Sketched => RowState::Queued,
        NodeStatus::Drafted => RowState::Drafted,
        NodeStatus::Ready => RowState::Ready,
        NodeStatus::Failed => RowState::Failed,
    }
}

pub fn heading(network: &DraftNetwork) -> (&'static str, String) {
    let total = network.nodes.iter().filter(|node| node.sketched).count();
    if network.tested {
        return ("Save network", "test passed".to_string());
    }
    if network.drafted() == 0 {
        return ("Sketch", format!("{total} nodes · not drafted"));
    }
    if network.missing() > 0 {
        return (
            "Building",
            format!("{} of {total} drafted", total - network.missing()),
        );
    }
    ("Testing", format!("{} drafted", network.drafted()))
}

#[component]
fn NetworkPane(
    state: DraftState,
    network: DraftNetwork,
    save: Callback<()>,
    discard: Callback<()>,
    saving: RwSignal<bool>,
) -> impl IntoView {
    let (title, badge) = heading(&network);
    let can_save = network.drafted() > 0 && network.missing() == 0;
    let restate = network.restate.clone();
    let nodes = network.nodes.clone();
    let edges = network.edges.clone();
    let test = network.tests.last().cloned();
    let selected_node = move || {
        let chosen = state.selected.get();
        let network = state.network.get();
        chosen
            .and_then(|name| network.nodes.iter().find(|node| node.name == name).cloned())
            .or_else(|| {
                network
                    .nodes
                    .iter()
                    .find(|node| node.yaml.is_some())
                    .cloned()
            })
    };
    view! {
        <div class="draft-network-head">
            <h2>{title}</h2>
            <span class="ds-tag">{badge}</span>
        </div>
        {restate.map(|restate| view! {
            <dl class="draft-restate">
                <dt>"Outcome"</dt><dd>{restate.outcome}</dd>
                {(!restate.success.is_empty()).then(|| view! { <dt>"Success"</dt><dd>{restate.success.clone()}</dd> })}
                {(!restate.constraint.is_empty()).then(|| view! { <dt>"Constraint"</dt><dd>{restate.constraint.clone()}</dd> })}
                {(!restate.out_of_scope.is_empty()).then(|| view! { <dt>"Out of scope"</dt><dd>{restate.out_of_scope.join(" · ")}</dd> })}
            </dl>
        })}
        <ol class="draft-nodes">
            {nodes.into_iter().map(|node| view! { <NodeRow state node /> }).collect_view()}
        </ol>
        {(!edges.is_empty()).then(|| view! {
            <ul class="draft-edges">
                {edges.into_iter().map(|edge| view! { <li>{format!("{} → {} · {}", edge.from, edge.to, edge.kind)}</li> }).collect_view()}
            </ul>
        })}
        {test.map(|test| view! {
            <div class="draft-test">
                {if test.passed {
                    view! { <StatusLabel status=Status::Ready text="test passed" /> }.into_any()
                } else {
                    view! { <StatusLabel status=Status::Failed text="test failed" /> }.into_any()
                }}
                <p class="muted">{format!("{} · ran {}", test.message, test.ran.join(", "))}</p>
                <p>{test.answer}</p>
            </div>
        })}
        {move || selected_node().and_then(|node| node.yaml.clone().map(|yaml| view! {
            <h2>{format!("{} {}", node_kind_label(node.kind), node.name)}</h2>
            {(!node.problems.is_empty()).then(|| view! {
                <ul class="problem-list">{node.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
            })}
            {node.last_run.clone().map(|run| view! {
                <h2>"Last test"</h2>
                <pre class="yaml">{serde_json::to_string_pretty(&run).unwrap_or_default()}</pre>
            })}
            <Yaml text=yaml />
        }))}
        <div class="row-actions">
            <Button variant=Variant::Primary on_click=save disabled=!can_save || saving.get_untracked()>
                {format!("Save network · {} files", network.drafted())}
            </Button>
            <Button variant=Variant::Ghost on_click=discard>"Discard"</Button>
        </div>
    }
}

fn node_kind_label(kind: DraftKind) -> &'static str {
    match kind {
        DraftKind::Agent => "agent",
        DraftKind::Plan => "plan",
        DraftKind::Tool => "tool",
    }
}

#[component]
fn NodeRow(state: DraftState, node: DraftNode) -> impl IntoView {
    let name = node.name.clone();
    let chosen = name.clone();
    let selected = move || state.selected.get().as_deref() == Some(chosen.as_str());
    let detail = [
        node.model.clone(),
        (!node.principles.is_empty()).then(|| node.principles.join(" · ")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    view! {
        <li class="draft-node" class:selected=selected class:unsketched=!node.sketched>
            <button type="button" on:click=move |_| state.selected.set(Some(name.clone()))>
                <DraftRow kind=kind_of(node.kind) name=node.name.clone() state=row_state(node.status) />
            </button>
            {(!node.job.is_empty()).then(|| view! { <p class="draft-node-job">{node.job.clone()}</p> })}
            {(!detail.is_empty()).then(|| view! { <p class="draft-node-meta">{detail}</p> })}
            {(!node.sketched).then(|| view! { <p class="draft-node-meta">"not in the sketch"</p> })}
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_lines_resolve_and_handoffs_leave_notes() {
        let mut lines = Vec::new();
        apply(
            &mut lines,
            &DraftEvent::ToolStarted {
                name: "workbench__try_artifact".into(),
            },
        );
        apply(
            &mut lines,
            &DraftEvent::ToolFinished {
                name: "workbench__try_artifact".into(),
                is_error: false,
            },
        );
        apply(
            &mut lines,
            &DraftEvent::ActiveAgent {
                name: "tool_drafter".into(),
                note: None,
            },
        );
        assert_eq!(
            lines[0],
            DraftLine::Tool {
                name: "workbench__try_artifact".into(),
                state: Some(true)
            }
        );
        assert_eq!(lines[1], DraftLine::Note("now with tool_drafter".into()));
    }

    #[test]
    fn the_pane_heading_follows_the_network_from_sketch_to_save() {
        let node = |name: &str, yaml: Option<&str>| DraftNode {
            name: name.into(),
            kind: DraftKind::Tool,
            job: String::new(),
            model: None,
            principles: Vec::new(),
            sketched: true,
            status: NodeStatus::Sketched,
            yaml: yaml.map(str::to_string),
            problems: Vec::new(),
            last_run: None,
        };
        let mut network = DraftNetwork {
            restate: Some(Default::default()),
            nodes: vec![node("a", None), node("b", None)],
            ..DraftNetwork::default()
        };
        assert_eq!(
            heading(&network),
            ("Sketch", "2 nodes · not drafted".to_string())
        );
        network.nodes[0].yaml = Some("name: a".into());
        assert_eq!(
            heading(&network),
            ("Building", "1 of 2 drafted".to_string())
        );
        network.nodes[1].yaml = Some("name: b".into());
        assert_eq!(heading(&network).0, "Testing");
        network.tested = true;
        assert_eq!(
            heading(&network),
            ("Save network", "test passed".to_string())
        );
        assert_eq!(row_state(NodeStatus::Sketched), RowState::Queued);
    }
}
