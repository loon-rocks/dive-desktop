use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::icons::TypeIcon;
use crate::ds::node::Node;
use crate::ds::state::{ItemState, Status};
use crate::ds::status::StatusLabel;
use crate::ds::tag::Tag;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{
    DraftDesign, DraftEdge, DraftFact, DraftInterview, DraftKind, DraftNetwork, DraftNode,
    DraftTest, EditRole, FactState, NodeStatus, SaveChoice, SaveScope,
};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Interview,
    Designs,
    Sketch,
    Building,
    Testing,
    Save,
}

#[derive(Clone, Copy)]
pub struct NetworkHooks {
    pub selected: RwSignal<Option<String>>,
    pub network: Signal<DraftNetwork>,
    pub send: Callback<String>,
}

impl NetworkHooks {
    fn send_text(self, text: String) {
        self.send.run(text);
    }
}

pub fn kind_of(kind: DraftKind) -> Kind {
    match kind {
        DraftKind::Agent => Kind::Agent,
        DraftKind::Plan => Kind::Plan,
        DraftKind::Tool => Kind::Tool,
    }
}

pub fn phase(network: &DraftNetwork) -> Phase {
    if network.designs.is_some() {
        return Phase::Designs;
    }
    if network.restate.is_none() {
        return Phase::Interview;
    }
    let drafted = if network.is_edit() {
        network.changed()
    } else {
        network.drafted()
    };
    let building = network
        .nodes
        .iter()
        .any(|node| matches!(node.status, NodeStatus::Drafting | NodeStatus::Question));
    if network.tested {
        return Phase::Save;
    }
    if drafted == 0 && !building {
        return Phase::Sketch;
    }
    if building || network.missing() > 0 {
        return Phase::Building;
    }
    Phase::Testing
}

pub fn reopened(network: &DraftNetwork) -> Option<&DraftInterview> {
    let interview = network.interview.as_ref()?;
    let asking = interview
        .facts
        .iter()
        .any(|fact| fact.previous.is_some() || fact.state == FactState::Asking);
    (network.restate.is_some() && interview.question.is_some() && asking).then_some(interview)
}

pub fn heading(network: &DraftNetwork) -> (&'static str, String) {
    let total = network.nodes.iter().filter(|node| node.sketched).count();
    let drafted = network
        .nodes
        .iter()
        .filter(|node| node.sketched && node.yaml.is_some())
        .count();
    if let Some(interview) = reopened(network) {
        return (
            "Sketch",
            format!("revising · {}% confident", interview.confidence),
        );
    }
    let current = phase(network);
    if network.is_edit() {
        if let Some(heading) = edit_heading(network, current) {
            return heading;
        }
    }
    match current {
        Phase::Interview => match network.interview.as_ref() {
            Some(interview) if interview.confirmed => ("Restate", "confirmed".to_string()),
            interview => (
                "Interview",
                format!(
                    "{}% confident",
                    interview.map(|i| i.confidence).unwrap_or(0)
                ),
            ),
        },
        Phase::Designs => ("Two designs", "pick one".to_string()),
        Phase::Sketch => ("Sketch", format!("{total} nodes · not drafted")),
        Phase::Building => ("Building", format!("{drafted} of {total} drafted")),
        Phase::Testing => (
            "Testing",
            match &network.testing {
                Some(_) => format!("test {} running", network.tests.len() + 1),
                None => format!("{drafted} drafted"),
            },
        ),
        Phase::Save => ("Save network", "test passed".to_string()),
    }
}

fn edit_heading(network: &DraftNetwork, current: Phase) -> Option<(&'static str, String)> {
    let sketched = || network.nodes.iter().filter(|node| node.sketched);
    let count = |role: EditRole| sketched().filter(|node| node.role == role).count();
    let as_is = count(EditRole::AsIs);
    let context = if as_is == 0 {
        String::new()
    } else {
        format!(" \u{b7} {as_is} as is")
    };
    match current {
        Phase::Sketch => {
            let parts: Vec<String> = [
                (EditRole::Edit, "edit", "edits"),
                (EditRole::New, "new", "new"),
            ]
            .into_iter()
            .map(|(role, one, many)| (count(role), if count(role) == 1 { one } else { many }))
            .filter(|(n, _)| *n > 0)
            .map(|(n, label)| format!("{n} {label}"))
            .collect();
            Some(("Sketch", format!("{}{context}", parts.join(" \u{b7} "))))
        }
        Phase::Building => {
            let total = sketched()
                .filter(|node| node.role != EditRole::AsIs)
                .count();
            let done = sketched()
                .filter(|node| {
                    node.role != EditRole::AsIs && node.yaml.is_some() && !node.edit_pending()
                })
                .count();
            Some(("Building", format!("{done} of {total} built{context}")))
        }
        Phase::Save => Some(("Sketch", "test passed".to_string())),
        _ => None,
    }
}

pub fn shown_status(node: &DraftNode) -> NodeStatus {
    if node.edit_pending() && node.status == NodeStatus::Drafted {
        NodeStatus::Sketched
    } else {
        node.status
    }
}

fn role_tag(node: &DraftNode) -> AnyView {
    let class = match node.role {
        EditRole::Edit => "role-tag edit",
        EditRole::New => "role-tag new",
        EditRole::AsIs => "role-tag as-is",
    };
    view! { <span class=class>{node.role.label()}</span> }.into_any()
}

pub fn node_state(status: NodeStatus, testing: bool) -> ItemState {
    if testing {
        return ItemState::Testing;
    }
    match status {
        NodeStatus::Sketched | NodeStatus::Proposed | NodeStatus::Changed => ItemState::Queued,
        NodeStatus::Drafting => ItemState::Running,
        NodeStatus::Question => ItemState::Default,
        NodeStatus::Drafted => ItemState::Draft,
        NodeStatus::Ready => ItemState::Ready,
        NodeStatus::Failed => ItemState::Failed,
    }
}

pub fn status_view(status: NodeStatus) -> AnyView {
    match status {
        NodeStatus::Sketched => view! { <span class="ds-tag dashed">"sketched"</span> }.into_any(),
        NodeStatus::Proposed => {
            view! { <StatusLabel status=Status::Missing text="proposed" /> }.into_any()
        }
        NodeStatus::Changed => {
            view! { <StatusLabel status=Status::Neutral text="changed" /> }.into_any()
        }
        NodeStatus::Drafting => {
            view! { <StatusLabel status=Status::Running text="drafting" /> }.into_any()
        }
        NodeStatus::Question => {
            view! { <StatusLabel status=Status::Missing text="question" /> }.into_any()
        }
        NodeStatus::Drafted => view! { <Tag text="drafted" /> }.into_any(),
        NodeStatus::Ready => view! { <StatusLabel status=Status::Ready /> }.into_any(),
        NodeStatus::Failed => view! { <StatusLabel status=Status::Failed /> }.into_any(),
    }
}

fn fact_tag(state: FactState) -> AnyView {
    match state {
        FactState::Known => view! { <span class="fact-state known">"known"</span> }.into_any(),
        FactState::Guess => view! { <span class="fact-state guess">"my guess"</span> }.into_any(),
        FactState::Asking => {
            view! { <span class="fact-state asking">"asking now"</span> }.into_any()
        }
        FactState::Missing => {
            view! { <span class="fact-state missing">"not yet"</span> }.into_any()
        }
    }
}

#[component]
pub fn ConfidenceMeter(
    confidence: u8,
    #[prop(optional, into)] missing: Option<String>,
) -> impl IntoView {
    view! {
        <div class="confidence">
            <span class="confidence-bar" role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow=confidence.to_string() aria-label="Confidence">
                <span class="confidence-fill" style=format!("width: {}%", confidence.min(100))></span>
            </span>
            <span><b>{format!("{confidence}%")}</b>" confident"</span>
            {missing.filter(|m| !m.is_empty()).map(|missing| view! { <span class="muted">{format!("· missing: {missing}")}</span> })}
        </div>
    }
}

#[component]
fn Facts(facts: Vec<DraftFact>) -> impl IntoView {
    view! {
        <div class="facts">
            {facts.into_iter().map(|fact| {
                let missing = fact.state == FactState::Missing;
                view! {
                    <div class="fact" class:missing=missing>
                        <span class="fact-head"><b>{fact.label.clone()}</b>{fact_tag(fact.state)}</span>
                        <span class="fact-text">
                            {fact.previous.clone().map(|previous| view! { <s>{previous}</s>" · " })}
                            {if fact.text.is_empty() { "—".to_string() } else { fact.text.clone() }}
                        </span>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
fn InterviewView(interview: DraftInterview) -> impl IntoView {
    view! {
        <ConfidenceMeter confidence=interview.confidence />
        <h3 class="pane-label">"What we know"</h3>
        <Facts facts=interview.facts.clone() />
        <p class="pane-note">"The sketch starts once the restate is confirmed. Nothing is drafted during the interview."</p>
    }
}

#[component]
fn DesignCard(design: DraftDesign, suggested: bool) -> impl IntoView {
    view! {
        <div class="design-card" class:suggested=suggested>
            <div class="design-title">
                <b>{design.title.clone()}</b>
                {design.model.clone().map(|model| view! { <span class="mono muted">{model}</span> })}
            </div>
            <div class="chips">
                {design.nodes.iter().map(|(kind, name)| view! { <Chip kind=kind_of(*kind) name=name.clone() /> }).collect_view()}
            </div>
            {design.lines.iter().map(|line| view! { <p>{line.clone()}</p> }).collect_view()}
            {(!design.principles.is_empty()).then(|| view! {
                <div class="principles">{design.principles.iter().map(|p| view! { <span class="principle">{p.clone()}</span> }).collect_view()}</div>
            })}
        </div>
    }
}

#[component]
fn DesignsView(state: NetworkHooks, network: DraftNetwork) -> impl IntoView {
    let designs = network.designs.clone().unwrap_or_default();
    view! {
        <h3 class="pane-label">"Yours"</h3>
        <DesignCard design=designs.yours suggested=false />
        <h3 class="pane-label">"Suggested"</h3>
        <DesignCard design=designs.suggested suggested=true />
        <div class="pane-actions">
            <Button variant=Variant::Primary on_click=Callback::new(move |_| state.send_text("Use your suggested design.".to_string()))>"Use suggested"</Button>
            <Button on_click=Callback::new(move |_| state.send_text("Keep my design.".to_string()))>"Keep mine"</Button>
        </div>
    }
}

pub struct Layout {
    pub nodes: Vec<(String, DraftKind, f64, f64)>,
    pub width: f64,
    pub height: f64,
}

pub const NODE_W: f64 = 132.0;
pub const NODE_H: f64 = 56.0;
const GAP_X: f64 = 24.0;
const PER_ROW: usize = 2;
const GAP_Y: f64 = 48.0;
const PAD: f64 = 16.0;

pub fn layout(nodes: &[DraftNode], edges: &[DraftEdge]) -> Layout {
    let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
    let mut depth: BTreeMap<&str, usize> = BTreeMap::new();
    let targets: Vec<&str> = edges
        .iter()
        .filter(|edge| names.contains(&edge.to.as_str()) && edge.from != edge.to)
        .map(|edge| edge.to.as_str())
        .collect();
    let mut queue: VecDeque<(&str, usize)> = names
        .iter()
        .filter(|name| !targets.contains(name))
        .map(|name| (*name, 0))
        .collect();
    if queue.is_empty() {
        queue.extend(names.first().map(|name| (*name, 0)));
    }
    while let Some((name, level)) = queue.pop_front() {
        if depth.get(name).is_some_and(|seen| *seen >= level) || level > names.len() {
            continue;
        }
        depth.insert(name, level);
        for edge in edges.iter().filter(|edge| edge.from == name) {
            if names.contains(&edge.to.as_str()) {
                queue.push_back((edge.to.as_str(), level + 1));
            }
        }
    }
    for name in &names {
        depth.entry(name).or_insert(0);
    }
    let mut levels: BTreeMap<usize, Vec<&DraftNode>> = BTreeMap::new();
    for node in nodes {
        levels
            .entry(depth[node.name.as_str()])
            .or_default()
            .push(node);
    }
    let mut placed = Vec::new();
    let mut row = 0usize;
    for members in levels.values() {
        for chunk in members.chunks(PER_ROW) {
            for (column, node) in chunk.iter().enumerate() {
                let x = PAD + 10.0 + column as f64 * (NODE_W + GAP_X);
                let y = PAD + row as f64 * (NODE_H + GAP_Y);
                placed.push((node.name.clone(), node.kind, x, y));
            }
            row += 1;
        }
    }
    let columns = levels
        .values()
        .map(|members| members.len().min(PER_ROW))
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    let rows = row.max(1) as f64;
    Layout {
        nodes: placed,
        width: PAD * 2.0 + 10.0 + columns * NODE_W + (columns - 1.0) * GAP_X,
        height: PAD * 2.0 + rows * NODE_H + (rows - 1.0) * GAP_Y,
    }
}

fn edge_class(kind: &str) -> &'static str {
    match kind {
        "handoff" => "edge-handoff",
        "subagent" => "edge-subagent",
        _ => "edge-calls",
    }
}

#[component]
pub fn Diagram(network: DraftNetwork) -> impl IntoView {
    let edit = network.is_edit();
    let sketched = network.restate.is_some();
    let nodes: Vec<DraftNode> = network
        .nodes
        .iter()
        .filter(|node| node.sketched || (edit && !sketched))
        .cloned()
        .collect();
    let placed = layout(&nodes, &network.edges);
    let at = |name: &str| {
        placed
            .nodes
            .iter()
            .find(|(n, ..)| n == name)
            .map(|(_, _, x, y)| (*x, *y))
    };
    let testing = network.testing.clone();
    let edges = network
        .edges
        .iter()
        .filter_map(|edge| {
            let (fx, fy) = at(&edge.from)?;
            let (tx, ty) = at(&edge.to)?;
            let same_row = (ty - fy).abs() < 1.0;
            let (x1, y1, x2, y2) = if same_row {
                if tx > fx {
                    (fx + NODE_W, fy + NODE_H / 2.0, tx, ty + NODE_H / 2.0)
                } else {
                    (fx, fy + NODE_H / 2.0, tx + NODE_W, ty + NODE_H / 2.0)
                }
            } else {
                (fx + NODE_W / 2.0, fy + NODE_H, tx + NODE_W / 2.0, ty)
            };
            let mid = (x1 + x2) / 2.0;
            let midy = (y1 + y2) / 2.0;
            let path = if same_row {
                let end = if x2 > x1 { x2 - 4.0 } else { x2 + 4.0 };
                format!("M {x1} {y1} L {end} {y2}")
            } else {
                format!(
                    "M {x1} {y1} L {x1} {midy} L {x2} {midy} L {x2} {}",
                    y2 - 4.0
                )
            };
            Some((path, edge.kind.clone(), mid, midy))
        })
        .collect::<Vec<_>>();
    view! {
        <div class="sketch-diagram" style=format!("height: {}px", placed.height)>
            <svg width=placed.width height=placed.height viewBox=format!("0 0 {} {}", placed.width, placed.height) aria-hidden="true">
                <defs>
                    <marker id="sketch-arrow" orient="auto" markerWidth="6" markerHeight="6" refX="3" refY="3"><path d="M0 0 L6 3 L0 6 Z" class="edge-arrow" /></marker>
                </defs>
                {edges.iter().map(|(path, kind, _, _)| view! {
                    <path d=path.clone() class=format!("sketch-edge {}", edge_class(kind)) marker-end="url(#sketch-arrow)" />
                }).collect_view()}
            </svg>
            {edges.into_iter().map(|(_, kind, x, y)| {
                let class = format!("edge-label {}", edge_class(&kind));
                view! {
                    <span class=class style=format!("left: {}px; top: {}px", x + 4.0, y - 17.0)>{kind}</span>
                }
            }).collect_view()}
            {nodes.into_iter().map(|node| {
                let (x, y) = at(&node.name).unwrap_or((0.0, 0.0));
                let tested = testing.as_deref() == Some(node.name.as_str());
                view! {
                    <div class="sketch-slot" style=format!("left: {x}px; top: {y}px; width: {NODE_W}px; height: {NODE_H}px")>
                        <Node
                            kind=kind_of(node.kind)
                            name=node.name.clone()
                            sub=if tested { "testing" } else if edit && sketched { sketch_label(&node, network.tested) } else if edit { edit_label(&node, network.tested) } else { node.status.label() }
                            state=if edit && sketched && is_waiting(&node) { ItemState::Queued } else if edit { edit_state(&node, network.tested, tested) } else { node_state(node.status, tested) }
                            trail=false
                        />
                    </div>
                }
            }).collect_view()}
        </div>
    }
}

fn secrets_badge(node: &DraftNode) -> Option<AnyView> {
    let missing = node.secrets.iter().filter(|secret| !secret.set).count();
    (missing > 0).then(|| {
        let label = format!("{missing} {}", if missing == 1 { "secret" } else { "secrets" });
        view! {
            <span class="secret-count" title="Secrets this tool needs before it can be tested">
                <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="15" r="4"></circle><path d="M11 12l9-9M17 6l3 3M15 8l2 2"></path></svg>
                {label}
            </span>
        }
        .into_any()
    })
}

#[component]
fn NodeItem(state: NetworkHooks, node: DraftNode, index: usize, detail: bool) -> impl IntoView {
    let name = node.name.clone();
    let chosen = name.clone();
    let selected = move || state.selected.get().as_deref() == Some(chosen.as_str());
    let status = shown_status(&node);
    let as_is = node.role == EditRole::AsIs && node.base.is_some() && node.sketched;
    let edit = state.network.with_untracked(DraftNetwork::is_edit);
    let tone = match node.status {
        NodeStatus::Question | NodeStatus::Proposed => "note warn",
        NodeStatus::Changed => "note info",
        NodeStatus::Failed => "note bad",
        _ => "note",
    };
    view! {
        <li class="sketch-item" class:selected=selected class:dashed=matches!(status, NodeStatus::Sketched | NodeStatus::Proposed)
            class:active=node.status == NodeStatus::Question>
            <button type="button" class="sketch-item-head" on:click=move |_| state.selected.set(Some(name.clone()))>
                <span class="muted">{index.to_string()}</span>
                <TypeIcon kind=kind_of(node.kind) size=15 />
                <b class="mono">{node.name.clone()}</b>
                <span class="ds-spacer"></span>
                {secrets_badge(&node)}
                {(edit && node.sketched).then(|| role_tag(&node))}
                {(!as_is).then(|| status_view(status))}
            </button>
            {(!node.change.is_empty()).then(|| view! { <p class="sketch-change">{node.change.clone()}</p> })}
            {(detail && !as_is && !node.job.is_empty()).then(|| view! { <p class="sketch-job">{node.job.clone()}</p> })}
            {(detail && (node.model.is_some() || !node.principles.is_empty())).then(|| view! {
                <div class="principles">
                    {node.model.clone().map(|model| view! { <span class="mono muted">{model}</span> })}
                    {node.principles.iter().map(|p| view! { <span class="principle">{p.clone()}</span> }).collect_view()}
                </div>
            })}
            {node.note.clone().map(|note| view! { <p class=tone>{note}</p> })}
            {node.secrets.iter().filter(|secret| !secret.set).map(|secret| view! { <p class="note warn">{format!("needs {}", secret.name)}</p> }).collect_view()}
            {(!node.sketched).then(|| view! { <p class="note">"not in the sketch"</p> })}
        </li>
    }
}

#[component]
fn Tests(tests: Vec<DraftTest>, testing: Option<String>) -> impl IntoView {
    let running = testing.map(|entry| (tests.len() + 1, entry));
    view! {
        <h3 class="pane-label">"Test runs"</h3>
        <div class="test-runs">
            {tests.into_iter().enumerate().map(|(i, test)| view! {
                <div class="test-run">
                    <span class="test-run-head">
                        <b>{format!("Test {}", i + 1)}</b>
                        <span class="ds-spacer"></span>
                        {if test.passed {
                            view! { <StatusLabel status=Status::Ready text="passed" /> }.into_any()
                        } else {
                            view! { <StatusLabel status=Status::Failed text="failed" /> }.into_any()
                        }}
                    </span>
                    <p class="muted">{format!("{} · ran {}", test.message, test.ran.join(", "))}</p>
                    <p class="test-answer">{test.answer.chars().take(240).collect::<String>()}</p>
                </div>
            }).collect_view()}
            {running.map(|(n, entry)| view! {
                <div class="test-run running">
                    <span class="test-run-head">
                        <b>{format!("Test {n}")}</b>
                        <span class="ds-spacer"></span>
                        <StatusLabel status=Status::Testing />
                    </span>
                    <p class="muted">{format!("starting at {entry}")}</p>
                </div>
            })}
        </div>
        <h3 class="pane-label">"Every agent runs on its own model"</h3>
        <p class="pane-note">"Tests use each agent's own model role, never a cheaper one, so the result says how the network will behave."</p>
    }
}

fn is_waiting(node: &DraftNode) -> bool {
    node.edit_pending() || (node.role == EditRole::New && node.yaml.is_none())
}

pub fn sketch_label(node: &DraftNode, tested: bool) -> &'static str {
    match node.status {
        NodeStatus::Drafting | NodeStatus::Question | NodeStatus::Failed => {
            edit_label(node, tested)
        }
        _ if is_waiting(node) || node.role == EditRole::AsIs => node.role.label(),
        _ => edit_label(node, tested),
    }
}

pub fn edit_label(node: &DraftNode, tested: bool) -> &'static str {
    match node.status {
        NodeStatus::Drafting => "drafting",
        NodeStatus::Question => "question",
        NodeStatus::Failed => "failed",
        _ if !node.changed => "unchanged",
        _ if tested => "ready",
        _ => "edited",
    }
}

pub fn edit_state(node: &DraftNode, tested: bool, testing: bool) -> ItemState {
    if testing {
        return ItemState::Testing;
    }
    match edit_label(node, tested) {
        "drafting" => ItemState::Running,
        "failed" => ItemState::Failed,
        "ready" => ItemState::Ready,
        "edited" => ItemState::Draft,
        _ => ItemState::Default,
    }
}

pub fn save_path(node: &DraftNode, scope: Option<SaveScope>) -> String {
    if let Some(path) = &node.path {
        return path.clone();
    }
    let dir = match node.kind {
        DraftKind::Tool if node.origin == "builtin" => "tools/builtin",
        DraftKind::Tool => "tools",
        DraftKind::Plan => "plans",
        DraftKind::Agent => "agents",
    };
    let root = match scope {
        Some(SaveScope::Everywhere) => "~/.config/dive",
        _ => "./.dive",
    };
    let name = node.name.strip_prefix("builtin__").unwrap_or(&node.name);
    format!("{root}/{dir}/{name}.yaml")
}

pub fn write_tag(node: &DraftNode) -> &'static str {
    match node.origin.as_str() {
        "file" => "overwrite",
        "pack" => "pack copy",
        "builtin" => "override",
        _ => "new",
    }
}

pub fn needs_scope(nodes: &[DraftNode]) -> bool {
    nodes
        .iter()
        .any(|node| node.path.is_none() && matches!(node.origin.as_str(), "builtin" | "new" | ""))
}

pub fn save_order(nodes: &[DraftNode], edit: bool) -> Vec<DraftNode> {
    let rank = |kind: DraftKind| match kind {
        DraftKind::Tool => 0,
        DraftKind::Plan => 1,
        DraftKind::Agent => 2,
    };
    let mut drafted: Vec<DraftNode> = nodes
        .iter()
        .filter(|n| if edit { n.changed } else { n.yaml.is_some() })
        .cloned()
        .collect();
    drafted.sort_by_key(|node| rank(node.kind));
    drafted
}

#[component]
pub fn SaveView(
    network: DraftNetwork,
    save: Callback<SaveChoice>,
    discard: Callback<()>,
    saving: RwSignal<bool>,
    #[prop(optional)] edit: bool,
) -> impl IntoView {
    let scope = RwSignal::new(SaveScope::Project);
    let skip = RwSignal::new(Vec::<String>::new());
    let nodes = save_order(&network.nodes, edit);
    let scoped = !edit || needs_scope(&nodes);
    let total = nodes.len();
    let count = move || total - skip.get().len();
    let noun = if edit { "edits" } else { "network" };
    view! {
        <h3 class="pane-label">"Writes, in order"</h3>
        <div class="writes">
            {nodes.into_iter().map(|node| {
                let name = node.name.clone();
                let toggle = name.clone();
                let path_node = node.clone();
                let tag = if edit { write_tag(&node) } else { "new" };
                let replaced = (edit && node.origin == "pack").then(|| view! {
                    <span class="write-note">"dive pack update would replace it"</span>
                });
                view! {
                    <label class="write">
                        <input type="checkbox" prop:checked=move || !skip.get().contains(&name)
                            on:change=move |_| skip.update(|skip| if let Some(i) = skip.iter().position(|n| *n == toggle) { skip.remove(i); } else { skip.push(toggle.clone()); }) />
                        <TypeIcon kind=kind_of(node.kind) size=12 />
                        <span class="write-where">
                            <span class="mono write-path">{move || save_path(&path_node, Some(scope.get()))}</span>
                            {replaced}
                        </span>
                        <span class="write-tag">{tag}</span>
                    </label>
                }
            }).collect_view()}
        </div>
        {scoped.then(|| view! {
        <h3 class="pane-label">"Save to"</h3>
        <div class="save-scope" role="radiogroup" aria-label="Save to">
            <label class="scope" class:chosen=move || scope.get() == SaveScope::Project>
                <input type="radio" name="draft-scope" prop:checked=move || scope.get() == SaveScope::Project on:change=move |_| scope.set(SaveScope::Project) />
                "This project"
            </label>
            <label class="scope" class:chosen=move || scope.get() == SaveScope::Everywhere>
                <input type="radio" name="draft-scope" prop:checked=move || scope.get() == SaveScope::Everywhere on:change=move |_| scope.set(SaveScope::Everywhere) />
                "Everywhere"
            </label>
        </div>
        })}
        <div class="pane-actions">
            <button type="button" class="ds-button primary" disabled=move || count() == 0 || saving.get()
                on:click=move |_| save.run(SaveChoice { scope: scoped.then(|| scope.get_untracked()), skip: skip.get_untracked() })>
                {move || format!("Save {noun} · {} files", count())}
            </button>
            <Button variant=Variant::Ghost on_click=discard>"Discard"</Button>
        </div>
    }
}

pub fn needed_secrets(nodes: &[DraftNode]) -> Vec<(String, Vec<String>)> {
    let mut needs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in nodes {
        for secret in node.secrets.iter().filter(|secret| !secret.set) {
            needs
                .entry(secret.name.clone())
                .or_default()
                .push(node.name.clone());
        }
    }
    needs.into_iter().collect()
}

#[component]
fn SecretsNeeded(
    needs: Vec<(String, Vec<String>)>,
    set_secret: Callback<(String, String)>,
) -> impl IntoView {
    let count = needs.len();
    view! {
        <div class="secrets-needed" role="status">
            <p class="secrets-needed-head">
                {if count == 1 { "1 secret to set before this network can run".to_string() } else { format!("{count} secrets to set before this network can run") }}
            </p>
            <ul>
                {needs.into_iter().map(|(name, users)| {
                    let target = name.clone();
                    let tools = users.join(", ");
                    let why = format!("{tools} reads {name} from its environment.");
                    view! {
                        <li>
                            <span class="mono">{name.clone()}</span>
                            <span class="muted">{format!("used by {tools}")}</span>
                            <span class="ds-spacer"></span>
                            <button type="button" class="link-button" on:click=move |_| set_secret.run((target.clone(), why.clone()))>"Set it"</button>
                        </li>
                    }
                }).collect_view()}
            </ul>
        </div>
    }
}

#[component]
pub fn NetworkPane(
    state: NetworkHooks,
    network: DraftNetwork,
    save: Callback<SaveChoice>,
    discard: Callback<()>,
    saving: RwSignal<bool>,
    set_secret: Callback<(String, String)>,
) -> impl IntoView {
    let (title, badge) = heading(&network);
    let needs = needed_secrets(&network.nodes);
    let current = phase(&network);
    let detail = matches!(current, Phase::Sketch | Phase::Designs);
    let editing = network.is_edit();
    let saving_here = current == Phase::Save && !editing;
    let revising = reopened(&network).cloned();
    let nodes = network.nodes.clone();
    let selected_node = move || {
        let chosen = state.selected.get();
        let network = state.network.get();
        chosen.and_then(|name| network.nodes.iter().find(|node| node.name == name).cloned())
    };
    let body = match current {
        Phase::Interview => network
            .interview
            .clone()
            .map(|interview| view! { <InterviewView interview /> }.into_any())
            .unwrap_or_else(|| ().into_any()),
        Phase::Designs => view! { <DesignsView state network=network.clone() /> }.into_any(),
        _ => {
            let restate = network.restate.clone();
            let show_tests = !network.tests.is_empty() || network.testing.is_some();
            view! {
                {revising.map(|interview| {
                    let reopened: Vec<DraftFact> = interview
                        .facts
                        .into_iter()
                        .filter(|f| f.previous.is_some() || f.state == FactState::Asking)
                        .collect();
                    view! {
                        <h3 class="pane-label">"Restate"</h3>
                        <Facts facts=reopened />
                    }
                })}
                {restate.filter(|_| !saving_here).map(|restate| view! {
                    <div class="draft-restate-frame">
                    <dl class="draft-restate">
                        {if restate.is_edit() {
                            view! {
                                <dt>"Problem"</dt><dd>{restate.problem.clone()}</dd>
                                <dt>"Change"</dt><dd>{restate.change.clone()}</dd>
                            }.into_any()
                        } else {
                            view! { <dt>"Outcome"</dt><dd>{restate.outcome.clone()}</dd> }.into_any()
                        }}
                        {(!restate.success.is_empty()).then(|| view! { <dt>"Success"</dt><dd>{restate.success.clone()}</dd> })}
                        {(!restate.constraint.is_empty()).then(|| view! { <dt>"Constraint"</dt><dd>{restate.constraint.clone()}</dd> })}
                        {(!restate.out_of_scope.is_empty()).then(|| view! { <dt>"Out of scope"</dt><dd>{restate.out_of_scope.join(" · ")}</dd> })}
                    </dl>
                    </div>
                })}
                {(!needs.is_empty()).then(|| view! { <SecretsNeeded needs=needs.clone() set_secret /> })}
                <Diagram network=network.clone() />
                {(!saving_here).then(|| view! {
                    <ol class="sketch-list">
                        {nodes.into_iter().enumerate().map(|(i, node)| view! { <NodeItem state node index=i + 1 detail /> }).collect_view()}
                    </ol>
                })}
                {(show_tests && !saving_here).then(|| view! { <Tests tests=network.tests.clone() testing=network.testing.clone() /> })}
                {saving_here.then(|| view! { <SaveView network=network.clone() save discard saving /> })}
                {(current == Phase::Sketch).then(|| view! {
                    <div class="pane-actions">
                        <Button variant=Variant::Primary on_click=Callback::new(move |_| state.send_text("Build it.".to_string()))>{if editing { "Build edits" } else { "Build network" }}</Button>
                    </div>
                })}
                {move || selected_node().and_then(|node| node.yaml.clone().map(|yaml| view! {
                    <h3 class="pane-label">{format!("{} {}", node.kind_label(), node.name)}</h3>
                    {(!node.problems.is_empty()).then(|| view! {
                        <ul class="problem-list">{node.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
                    })}
                    {node.last_run.clone().map(|run| view! {
                        <pre class="yaml">{serde_json::to_string_pretty(&run).unwrap_or_default()}</pre>
                    })}
                    <Yaml text=yaml />
                }))}
            }
            .into_any()
        }
    };
    view! {
        <div class="draft-network-head">
            <h2>{title}</h2>
            <span class="ds-tag">{badge}</span>
        </div>
        {body}
    }
}

#[component]
pub fn InterviewCard(
    intro: String,
    confidence: u8,
    missing: String,
    question: String,
    guess: String,
) -> impl IntoView {
    view! {
        {(!intro.trim().is_empty()).then(|| super::turn::markdown_view(&intro))}
        <ConfidenceMeter confidence missing=missing />
        <div class="interview-card">
            <div class="interview-row"><b>"Question"</b><span>{question}</span></div>
            <div class="interview-row guess"><b>"My guess"</b><span>{guess}</span></div>
        </div>
    }
}

#[component]
pub fn RestateCard(intro: String, facts: Vec<DraftFact>) -> impl IntoView {
    view! {
        {(!intro.trim().is_empty()).then(|| super::turn::markdown_view(&intro))}
        <dl class="restate-card">
            {facts.into_iter().map(|fact| view! { <dt>{fact.label}</dt><dd>{fact.text}</dd> }).collect_view()}
        </dl>
        <p>"Yes, no, or refine?"</p>
    }
}

fn calls(n: usize) -> String {
    if n == 1 {
        "1 tool call".to_string()
    } else {
        format!("{n} tool calls")
    }
}

#[component]
pub fn SubagentBlock(
    agent: String,
    node: Option<String>,
    node_kind: Option<DraftKind>,
    tools: Vec<(String, Option<bool>)>,
    status: Option<String>,
    summary: Option<String>,
    is_error: bool,
    seconds: Option<f64>,
) -> impl IntoView {
    let failed = is_error || status.as_deref() == Some("failed");
    let question = status.as_deref() == Some("question");
    let state = match (seconds.is_some(), failed, question) {
        (false, _, _) => view! { <StatusLabel status=Status::Running text="running" /> }.into_any(),
        (true, true, _) => view! { <StatusLabel status=Status::Failed text="failed" /> }.into_any(),
        (true, false, true) => {
            view! { <StatusLabel status=Status::Missing text="has a question" /> }.into_any()
        }
        (true, false, false) => {
            view! { <StatusLabel status=Status::Done text="done" /> }.into_any()
        }
    };
    let current = tools
        .iter()
        .rev()
        .find(|(_, done)| done.is_none())
        .map(|(name, _)| name.clone());
    let progress = match (seconds, current) {
        (Some(seconds), _) if seconds > 0.0 => {
            format!("{} \u{b7} {seconds:.1}s", calls(tools.len()))
        }
        (Some(_), _) => calls(tools.len()),
        (None, Some(current)) => format!("{} \u{b7} now {current}", calls(tools.len())),
        (None, None) => calls(tools.len()),
    };
    let verb = match (seconds.is_some(), failed, question) {
        (false, _, _) => "Drafting the ",
        (true, true, _) => "Couldn't draft the ",
        (true, false, true) => "Has a question about the ",
        (true, false, false) => "Drafted the ",
    };
    let job = node.map(|node| {
        let kind = node_kind.map(kind_of).unwrap_or(Kind::Tool);
        let label = match kind {
            Kind::Agent => "agent",
            Kind::Plan => "plan",
            Kind::Tool => "tool",
        };
        view! {
            <p class="subagent-job">
                {verb}
                <TypeIcon kind size=12 />
                <span class="mono">{node}</span>
                {format!(" {label}")}
            </p>
        }
    });
    let finished = seconds.is_some();
    view! {
        <div class="subagent-block">
            <div class="subagent-head">
                <TypeIcon kind=Kind::Agent size=13 />
                <b class="mono">{agent}</b>
                <span class="muted">"subagent"</span>
                <span class="ds-spacer"></span>
                {state}
            </div>
            {job}
            <span class="subagent-progress">{progress}</span>
            {summary.filter(|_| finished).map(|summary| view! {
                <p class="subagent-result" class:bad=failed>{summary}</p>
            })}
        </div>
    }
}

#[component]
pub fn TestAnswerCard(entry: String, passed: bool, answer: String) -> impl IntoView {
    view! {
        <div class="test-answer-card" class:failed=!passed>
            <b>{format!("Test answer from {entry}")}</b>
            {super::turn::markdown_view(&answer)}
        </div>
    }
}

trait KindLabel {
    fn kind_label(&self) -> &'static str;
}

impl KindLabel for DraftNode {
    fn kind_label(&self) -> &'static str {
        match self.kind {
            DraftKind::Agent => "agent",
            DraftKind::Plan => "plan",
            DraftKind::Tool => "tool",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::DraftRestate;

    fn node(name: &str, kind: DraftKind, yaml: Option<&str>, status: NodeStatus) -> DraftNode {
        DraftNode {
            name: name.into(),
            kind,
            job: String::new(),
            model: None,
            principles: Vec::new(),
            takes: String::new(),
            returns: String::new(),
            change: String::new(),
            role: loon_dive_ipc::EditRole::New,
            sketched: true,
            status,
            yaml: yaml.map(str::to_string),
            problems: Vec::new(),
            last_run: None,
            builder: None,
            note: None,
            secrets: Vec::new(),
            origin: String::new(),
            pack: None,
            path: None,
            base: None,
            changed: false,
        }
    }

    #[test]
    fn an_edit_sketch_counts_edits_new_items_and_context() {
        let item = |name: &str, role: EditRole, base: bool, yaml: bool, changed: bool| {
            let mut node = node(
                name,
                DraftKind::Plan,
                yaml.then_some("x"),
                NodeStatus::Drafted,
            );
            node.role = role;
            node.base = base.then(|| "x".to_string());
            node.changed = changed;
            node
        };
        let mut network = DraftNetwork {
            restate: Some(DraftRestate {
                problem: "p".into(),
                change: "c".into(),
                ..DraftRestate::default()
            }),
            nodes: vec![
                item("agent", EditRole::Edit, true, true, false),
                item("round", EditRole::New, false, false, false),
                item("ranked", EditRole::AsIs, true, true, false),
            ],
            ..DraftNetwork::default()
        };
        assert!(network.is_edit());
        assert_eq!(phase(&network), Phase::Sketch);
        assert_eq!(heading(&network).1, "1 edit \u{b7} 1 new \u{b7} 1 as is");
        assert_eq!(shown_status(&network.nodes[0]), NodeStatus::Sketched);
        assert_eq!(sketch_label(&network.nodes[2], false), "as is");

        network.nodes[1].yaml = Some("x".into());
        network.nodes[1].changed = true;
        assert_eq!(phase(&network), Phase::Building);
        assert_eq!(heading(&network).1, "1 of 2 built \u{b7} 1 as is");

        network.nodes[0].changed = true;
        assert_eq!(phase(&network), Phase::Testing);
        assert_eq!(shown_status(&network.nodes[0]), NodeStatus::Drafted);
    }

    #[test]
    fn the_pane_follows_the_flow_from_interview_to_save() {
        let mut network = DraftNetwork {
            interview: Some(DraftInterview {
                confidence: 55,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(phase(&network), Phase::Interview);
        assert_eq!(
            heading(&network),
            ("Interview", "55% confident".to_string())
        );
        network.restate = Some(DraftRestate::default());
        network.nodes = vec![
            node("a", DraftKind::Tool, None, NodeStatus::Sketched),
            node("b", DraftKind::Agent, None, NodeStatus::Sketched),
        ];
        assert_eq!(phase(&network), Phase::Sketch);
        network.nodes[0].status = NodeStatus::Drafting;
        assert_eq!(
            heading(&network),
            ("Building", "0 of 2 drafted".to_string())
        );
        network.nodes[0] = node("a", DraftKind::Tool, Some("x"), NodeStatus::Drafted);
        network.nodes[1] = node("b", DraftKind::Agent, Some("y"), NodeStatus::Drafted);
        network.testing = Some("b".into());
        assert_eq!(heading(&network), ("Testing", "test 1 running".to_string()));
        network.testing = None;
        network.tested = true;
        assert_eq!(phase(&network), Phase::Save);
    }

    #[test]
    fn a_reopened_restate_shows_the_sketch_as_revising() {
        let network = DraftNetwork {
            restate: Some(DraftRestate::default()),
            interview: Some(DraftInterview {
                confidence: 70,
                question: Some("When does it post?".into()),
                facts: vec![DraftFact {
                    label: "Out of scope".into(),
                    text: "reopened".into(),
                    state: FactState::Asking,
                    previous: Some("Posting to Slack".into()),
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            heading(&network),
            ("Sketch", "revising · 70% confident".to_string())
        );
    }

    #[test]
    fn nodes_lay_out_by_depth_and_save_tools_first() {
        let nodes = vec![
            node("desk", DraftKind::Agent, Some("a"), NodeStatus::Drafted),
            node("digest", DraftKind::Plan, Some("p"), NodeStatus::Drafted),
            node("section", DraftKind::Tool, Some("t"), NodeStatus::Drafted),
        ];
        let edges = vec![
            DraftEdge {
                from: "desk".into(),
                to: "digest".into(),
                kind: "calls".into(),
            },
            DraftEdge {
                from: "digest".into(),
                to: "section".into(),
                kind: "calls".into(),
            },
        ];
        let placed = layout(&nodes, &edges);
        let y = |name: &str| placed.nodes.iter().find(|(n, ..)| n == name).unwrap().3;
        assert!(y("desk") < y("digest") && y("digest") < y("section"));
        assert!(placed.width <= 330.0, "{}", placed.width);
        let order: Vec<String> = save_order(&nodes, false)
            .into_iter()
            .map(|n| n.name)
            .collect();
        assert_eq!(order, ["section", "digest", "desk"]);
        assert_eq!(
            save_path(&nodes[2], Some(SaveScope::Everywhere)),
            "~/.config/dive/tools/section.yaml"
        );
    }
}
