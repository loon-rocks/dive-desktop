use super::blocks::is_handoff_tool;
use super::turn::{call_group, handoff_view, markdown_view, tool_row, GroupRow, TurnHead};
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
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
    DraftEvent, DraftFact, DraftHistory, DraftItem, DraftKind, DraftNetwork, DraftStart, FactState,
    SaveChoice,
};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum DraftLine {
    User(String),
    Agent {
        author: String,
        text: String,
    },
    Tool {
        name: String,
        state: Option<bool>,
    },
    Note(String),
    Handoff {
        from: Option<String>,
        to: String,
        back: bool,
    },
    Divider(String),
    Subagent {
        run: u64,
        agent: String,
        node: Option<String>,
        tools: Vec<(String, Option<bool>)>,
        status: Option<String>,
        summary: Option<String>,
        is_error: bool,
        seconds: Option<f64>,
    },
    Interview {
        author: String,
        intro: String,
        confidence: u8,
        missing: String,
        question: String,
        guess: String,
    },
    Restate {
        author: String,
        intro: String,
        facts: Vec<DraftFact>,
    },
    TestAnswer {
        entry: String,
        passed: bool,
        answer: String,
    },
}

pub fn classify(author: String, text: String, network: &DraftNetwork) -> DraftLine {
    let Some(interview) = network
        .interview
        .as_ref()
        .filter(|_| network.restate.is_none())
    else {
        return DraftLine::Agent { author, text };
    };
    if let (Some(question), Some(guess)) = (&interview.question, &interview.guess) {
        let intro = text
            .split("Question:")
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        return DraftLine::Interview {
            author,
            intro,
            confidence: interview.confidence,
            missing: interview.missing.clone(),
            question: question.clone(),
            guess: guess.clone(),
        };
    }
    let all_known = !interview.facts.is_empty()
        && interview
            .facts
            .iter()
            .all(|fact| fact.state == FactState::Known);
    if all_known && text.to_lowercase().contains("yes, no, or refine") {
        let intro = text.lines().next().unwrap_or_default().to_string();
        return DraftLine::Restate {
            author,
            intro: if intro.starts_with('-') || intro.starts_with('*') {
                String::new()
            } else {
                intro
            },
            facts: interview.facts.clone(),
        };
    }
    DraftLine::Agent { author, text }
}

pub fn milestones(before: &DraftNetwork, after: &DraftNetwork) -> Vec<DraftLine> {
    let mut lines = Vec::new();
    if before.restate.is_none() && after.restate.is_some() {
        let confidence = after
            .interview
            .as_ref()
            .map(|interview| format!(" · {}% confident", interview.confidence))
            .unwrap_or_default();
        lines.push(DraftLine::Divider(format!(
            "You confirmed the restate{confidence}"
        )));
    }
    if after.tests.len() > before.tests.len() {
        if let Some(test) = after.tests.last() {
            lines.push(DraftLine::TestAnswer {
                entry: test.entry.clone(),
                passed: test.passed,
                answer: test.answer.clone(),
            });
        }
    }
    lines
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
        DraftEvent::ToolStarted { name } | DraftEvent::ToolFinished { name, .. }
            if is_handoff_tool(name) => {}
        DraftEvent::ToolStarted { name } if name.starts_with("agent__") => {}
        DraftEvent::ToolFinished { name, .. } if name.starts_with("agent__") => {}
        DraftEvent::SubagentStarted { run, agent, node } => lines.push(DraftLine::Subagent {
            run: *run,
            agent: agent.clone(),
            node: node.clone(),
            tools: Vec::new(),
            status: None,
            summary: None,
            is_error: false,
            seconds: None,
        }),
        DraftEvent::SubagentTool {
            run,
            name,
            finished,
        } => {
            if let Some(DraftLine::Subagent { tools, .. }) = lines
                .iter_mut()
                .rev()
                .find(|line| matches!(line, DraftLine::Subagent { run: r, .. } if r == run))
            {
                match finished {
                    None => tools.push((name.clone(), None)),
                    Some(ok) => {
                        if let Some(entry) = tools
                            .iter_mut()
                            .rev()
                            .find(|(n, done)| n == name && done.is_none())
                        {
                            entry.1 = Some(*ok);
                        }
                    }
                }
            }
        }
        DraftEvent::SubagentFinished {
            run,
            status: done_status,
            summary: done_summary,
            is_error: failed,
            seconds: took,
            ..
        } => {
            if let Some(DraftLine::Subagent {
                status,
                summary,
                is_error,
                seconds,
                ..
            }) = lines
                .iter_mut()
                .rev()
                .find(|line| matches!(line, DraftLine::Subagent { run: r, .. } if r == run))
            {
                *status = done_status.clone();
                *summary = done_summary.clone();
                *is_error = *failed;
                *seconds = Some(*took);
            }
        }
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
        DraftEvent::ActiveAgent { name, note } => {
            let said = note.as_deref().and_then(|note| handoff_note(note, name));
            let back = said.as_ref().is_some_and(|(_, back)| *back);
            let from = said.map(|(from, _)| from).or_else(|| speaker(lines));
            if from.as_deref() != Some(name.as_str()) {
                lines.push(DraftLine::Handoff {
                    from,
                    to: name.clone(),
                    back,
                });
            }
        }
        DraftEvent::Notice { text } => lines.push(DraftLine::Note(text.clone())),
        DraftEvent::Saved { message, .. } => lines.push(DraftLine::Note(message.clone())),
        _ => {}
    }
}

pub fn replay(history: Vec<DraftHistory>) -> Vec<DraftLine> {
    let mut lines = Vec::new();
    for entry in history {
        match entry {
            DraftHistory::User { text } => lines.push(DraftLine::User(text)),
            DraftHistory::Agent { author, text } => lines.push(DraftLine::Agent { author, text }),
            DraftHistory::Event { event } => apply(&mut lines, &event),
        }
    }
    lines
}

fn handoff_note(note: &str, to: &str) -> Option<(String, bool)> {
    let rest = note.trim_start_matches('⇢').trim();
    let rest = rest.strip_suffix(to)?.trim_end();
    if let Some(from) = rest.strip_suffix("handed back to") {
        Some((from.trim().to_string(), true))
    } else {
        rest.strip_suffix("handed off to")
            .map(|from| (from.trim().to_string(), false))
    }
    .filter(|(from, _)| !from.is_empty())
}

fn speaker(lines: &[DraftLine]) -> Option<String> {
    lines.iter().rev().find_map(|line| match line {
        DraftLine::Agent { author, .. }
        | DraftLine::Interview { author, .. }
        | DraftLine::Restate { author, .. } => Some(author.clone()),
        DraftLine::Handoff { to, .. } => Some(to.clone()),
        _ => None,
    })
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
                    self.lines.set(replay(opened.history));
                }
                Err(problem) => self.error.set(Some(problem)),
            }
            self.busy.set(false);
        });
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
        match &event {
            DraftEvent::Delta { text } => self.live.update(|live| live.push_str(text)),
            DraftEvent::Item { item } => self.item.set(item.clone()),
            DraftEvent::Network { network } => {
                let before = self.network.get_untracked();
                let added = milestones(&before, network);
                self.network.set((**network).clone());
                if !added.is_empty() {
                    self.lines.update(|lines| lines.extend(added));
                }
            }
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

    pub fn show(self, network: DraftNetwork, lines: Vec<DraftLine>, busy: bool) {
        self.open.set(true);
        self.active.set("network_drafter".to_string());
        self.item.set(None);
        self.approvals.set(Vec::new());
        self.error.set(None);
        self.live.set(String::new());
        self.network.set(network);
        self.lines.set(lines);
        self.busy.set(busy);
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
                        let line = classify(author, text, &self.network.get_untracked());
                        self.lines.update(|lines| lines.push(line));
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
        state.lines.track();
        state.live.track();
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
                <h1>"Draft"</h1>
                {move || (!state.active.get().is_empty()).then(|| view! { <Chip kind=Kind::Agent name=state.active.get() /> })}
                <span class="ds-spacer"></span>
                <Button variant=Variant::Ghost on_click=on_delete>"Delete"</Button>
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

fn render_lines(lines: Vec<DraftLine>, live: String, active: String) -> Vec<AnyView> {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut tools: Vec<GroupRow> = Vec::new();
    let mut groups = 0usize;
    let mut card = |tools: &mut Vec<GroupRow>| {
        (!tools.is_empty()).then(|| {
            groups += 1;
            call_group(format!("draft/{groups}"), std::mem::take(tools))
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
                tools.push(GroupRow {
                    view: tool_row(name, Some(glyph), class, label, String::new(), None),
                    running: state.is_none(),
                    failed: state == Some(false),
                    ms: None,
                });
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
            DraftLine::Handoff { from, to, back } => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                parts.push(handoff_view(from, to, String::new(), back));
            }
            DraftLine::Divider(text) => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                parts.push(view! { <div class="msg-divider"><span>{text}</span></div> }.into_any());
            }
            DraftLine::Subagent {
                agent,
                node,
                tools: used,
                status,
                summary,
                is_error,
                seconds,
                ..
            } => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                let node_kind = match agent.as_str() {
                    "tool_drafter" => Some(DraftKind::Tool),
                    "plan_drafter" => Some(DraftKind::Plan),
                    "agent_drafter" => Some(DraftKind::Agent),
                    _ => None,
                };
                parts.push(
                    view! {
                        <super::network::SubagentBlock agent node node_kind tools=used status summary is_error seconds />
                    }
                    .into_any(),
                );
            }
            DraftLine::Interview {
                author,
                intro,
                confidence,
                missing,
                question,
                guess,
            } => {
                let calls = card(&mut tools);
                parts.push(
                    view! {
                        <div class="turn">
                            <TurnHead author />
                            {calls}
                            <super::network::InterviewCard intro confidence missing question guess />
                        </div>
                    }
                    .into_any(),
                );
            }
            DraftLine::Restate {
                author,
                intro,
                facts,
            } => {
                let calls = card(&mut tools);
                parts.push(
                    view! {
                        <div class="turn">
                            <TurnHead author />
                            {calls}
                            <super::network::RestateCard intro facts />
                        </div>
                    }
                    .into_any(),
                );
            }
            DraftLine::TestAnswer {
                entry,
                passed,
                answer,
            } => {
                if let Some(calls) = card(&mut tools) {
                    parts.push(calls);
                }
                parts.push(
                    view! { <super::network::TestAnswerCard entry passed answer /> }.into_any(),
                );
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
            &DraftEvent::ToolStarted {
                name: "transfer_to_tool_drafter".into(),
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
        assert_eq!(
            lines[1],
            DraftLine::Handoff {
                from: None,
                to: "tool_drafter".into(),
                back: false
            }
        );
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn reopened_history_replays_into_the_same_lines_as_the_live_view() {
        let lines = replay(vec![
            DraftHistory::User { text: "hi".into() },
            DraftHistory::Event {
                event: DraftEvent::ActiveAgent {
                    name: "network_drafter".into(),
                    note: Some("\u{21e2} front_desk handed off to network_drafter".into()),
                },
            },
            DraftHistory::Event {
                event: DraftEvent::ToolStarted {
                    name: "transfer_to_network_drafter".into(),
                },
            },
            DraftHistory::Event {
                event: DraftEvent::ToolStarted {
                    name: "workbench__set_sketch".into(),
                },
            },
            DraftHistory::Event {
                event: DraftEvent::ToolFinished {
                    name: "workbench__set_sketch".into(),
                    is_error: false,
                },
            },
            DraftHistory::Agent {
                author: "network_drafter".into(),
                text: "Sketched.".into(),
            },
        ]);
        assert_eq!(
            lines,
            vec![
                DraftLine::User("hi".into()),
                DraftLine::Handoff {
                    from: Some("front_desk".into()),
                    to: "network_drafter".into(),
                    back: false,
                },
                DraftLine::Tool {
                    name: "workbench__set_sketch".into(),
                    state: Some(true),
                },
                DraftLine::Agent {
                    author: "network_drafter".into(),
                    text: "Sketched.".into(),
                },
            ]
        );
    }

    #[test]
    fn handoff_notes_name_who_handed_off_and_which_way() {
        let mut lines = Vec::new();
        apply(
            &mut lines,
            &DraftEvent::ActiveAgent {
                name: "network_drafter".into(),
                note: Some("⇢ front_desk handed off to network_drafter".into()),
            },
        );
        apply(
            &mut lines,
            &DraftEvent::ActiveAgent {
                name: "network_drafter".into(),
                note: None,
            },
        );
        apply(
            &mut lines,
            &DraftEvent::ActiveAgent {
                name: "plan_editor".into(),
                note: Some("⇢ network_drafter handed back to plan_editor".into()),
            },
        );
        assert_eq!(
            lines,
            vec![
                DraftLine::Handoff {
                    from: Some("front_desk".into()),
                    to: "network_drafter".into(),
                    back: false
                },
                DraftLine::Handoff {
                    from: Some("network_drafter".into()),
                    to: "plan_editor".into(),
                    back: true
                },
            ]
        );
    }
}
