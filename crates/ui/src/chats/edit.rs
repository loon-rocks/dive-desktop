use super::network::{edit_label, kind_of, Diagram, SaveView};
use super::ChatState;
use crate::ds::button::{Button, Variant};
use crate::ds::diff::Diff;
use crate::ds::icons::{PackName, TypeIcon};
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::tag::Tag;
use crate::shell::transcript::Question;
use leptos::prelude::*;
use loon_dive_ipc::{
    DraftKind, DraftNetwork, DraftNode, DraftTest, EditItem, EvidenceView, SaveChoice, SaveScope,
};

pub const ATTACH_STEP: &str = "load_artifact";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachRequest {
    pub item: EditItem,
    pub reason: String,
}

pub fn attach_request(step: &str, prompt: &str) -> Option<AttachRequest> {
    if step != ATTACH_STEP {
        return None;
    }
    let rest = prompt.strip_prefix("Attach the ")?;
    let (kind, rest) = rest.split_once(' ')?;
    let kind = match kind {
        "agent" => DraftKind::Agent,
        "plan" => DraftKind::Plan,
        "tool" => DraftKind::Tool,
        _ => return None,
    };
    let (name, reason) = rest.split_once(" to this edit?")?;
    Some(AttachRequest {
        item: EditItem {
            kind,
            name: name.to_string(),
        },
        reason: reason.trim().to_string(),
    })
}

pub fn pack_of(name: &str) -> Option<&str> {
    let (pack, rest) = name.split_once("__")?;
    let (kind, item) = rest.split_once("__")?;
    (matches!(kind, "tool" | "plan" | "agent") && !pack.is_empty() && !item.is_empty())
        .then_some(pack)
}

pub fn destination(node: &DraftNode) -> (String, Option<&'static str>) {
    match node.origin.as_str() {
        "file" => (
            format!(
                "Its own file \u{b7} {}",
                node.path.clone().unwrap_or_default()
            ),
            None,
        ),
        "pack" => (
            format!(
                "{} pack copy",
                node.pack.clone().unwrap_or_else(|| "The".to_string())
            ),
            Some("dive pack update would replace it"),
        ),
        "builtin" => (
            "Built-in \u{b7} saving writes a project override".to_string(),
            None,
        ),
        _ => ("A new file".to_string(), None),
    }
}

pub fn items_summary(network: &DraftNetwork, asking: bool) -> String {
    let changed = network.changed();
    let attached = network.nodes.len();
    let mut parts = Vec::new();
    if changed == 0 {
        parts.push(format!("{attached} attached"));
    } else {
        parts.push(format!("{changed} edited"));
        parts.push(
            if network.tested {
                "test passed"
            } else {
                "untested"
            }
            .to_string(),
        );
    }
    if asking {
        parts.push("1 waiting on you".to_string());
    }
    parts.join(" \u{b7} ")
}

pub fn gate(network: &DraftNetwork, busy: bool) -> Option<usize> {
    let building = network.nodes.iter().any(|node| {
        matches!(
            node.status,
            loon_dive_ipc::NodeStatus::Drafting | loon_dive_ipc::NodeStatus::Question
        )
    });
    let changed = network.changed();
    (network.is_edit()
        && changed > 0
        && !network.tested
        && network.testing.is_none()
        && !building
        && !busy)
        .then_some(changed)
}

pub fn gate_text(changed: usize, evidence: Option<&EvidenceView>) -> String {
    let edited = if changed == 1 {
        "1 item edited.".to_string()
    } else {
        format!("{changed} items edited.")
    };
    let against = match changed {
        1 => "it",
        2 => "both",
        _ => "them",
    };
    let rerun = match evidence {
        Some(evidence) if evidence.error.is_some() => {
            format!("Test reruns the failed call against {against}.")
        }
        Some(_) => format!("Test reruns the call against {against}."),
        None => "Test runs them on an input you give or the editor suggests.".to_string(),
    };
    format!("{edited} {rerun}")
}

fn status_badge(label: &'static str) -> AnyView {
    match label {
        "drafting" => view! { <StatusLabel status=Status::Running text="drafting" /> }.into_any(),
        "question" => view! { <StatusLabel status=Status::Missing text="question" /> }.into_any(),
        "failed" => view! { <StatusLabel status=Status::Failed text="failed" /> }.into_any(),
        "ready" => view! { <StatusLabel status=Status::Ready text="ready" /> }.into_any(),
        "edited" => view! { <StatusLabel status=Status::Neutral text="edited" /> }.into_any(),
        _ => view! { <Tag text="unchanged" /> }.into_any(),
    }
}

fn kind_class(kind: DraftKind) -> &'static str {
    match kind {
        DraftKind::Agent => "edit-item agent",
        DraftKind::Plan => "edit-item plan",
        DraftKind::Tool => "edit-item tool",
    }
}

#[component]
fn ItemCard(node: DraftNode, tested: bool) -> impl IntoView {
    let label = edit_label(&node, tested);
    let (line, note) = destination(&node);
    let diff = node
        .base
        .clone()
        .zip(node.yaml.clone())
        .filter(|_| node.changed);
    let file = node
        .path
        .as_deref()
        .and_then(|path| path.rsplit('/').next())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}.yaml", node.name));
    view! {
        <li class=kind_class(node.kind)>
            <div class="edit-item-head">
                <TypeIcon kind=kind_of(node.kind) size=14 />
                <b class="mono edit-item-name" title=node.name.clone()>{node.name.clone()}</b>
                <span class="ds-spacer"></span>
                {status_badge(label)}
            </div>
            <span class="edit-item-where">
                {line}
                {note.map(|note| view! { <span>{format!(" \u{b7} {note}")}</span> })}
            </span>
            {(!node.problems.is_empty()).then(|| view! {
                <ul class="problem-list">{node.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
            })}
            {diff.map(|(before, after)| view! { <Diff before after label=file /> })}
        </li>
    }
}

#[component]
fn AskingCard(request: AttachRequest) -> impl IntoView {
    let pack = pack_of(&request.item.name).map(str::to_string);
    view! {
        <li class=kind_class(request.item.kind)>
            <div class="edit-item-head">
                <TypeIcon kind=kind_of(request.item.kind) size=14 />
                <b class="mono edit-item-name" title=request.item.name.clone()>{request.item.name.clone()}</b>
                <span class="ds-spacer"></span>
                <StatusLabel status=Status::Testing text="asking to attach" />
            </div>
            <span class="edit-item-where">
                {match pack {
                    Some(pack) => view! { <PackName name=pack official=false />" pack copy" }.into_any(),
                    None => view! { "Waiting on your answer in the chat" }.into_any(),
                }}
            </span>
        </li>
    }
}

pub fn asking(state: ChatState) -> Option<AttachRequest> {
    state.live.with(|live| {
        live.as_ref()
            .and_then(|live| live.question.as_ref())
            .and_then(|question: &Question| attach_request(&question.step, &question.prompt))
    })
}

#[component]
pub fn ItemsView(state: ChatState, refresh: Callback<()>) -> impl IntoView {
    let saving = state.acting;
    let save = Callback::new(move |choice: SaveChoice| {
        let scope = choice.scope.map(|scope| match scope {
            SaveScope::Project => "project",
            SaveScope::Everywhere => "everywhere",
        });
        state.act(
            "network",
            "save",
            serde_json::json!({ "scope": scope, "skip": choice.skip }),
            refresh,
        );
    });
    let discard = Callback::new(move |_: ()| {
        state.act(
            "network",
            "discard",
            serde_json::json!({}),
            Callback::new(|_| {}),
        )
    });
    view! {
        <section class="detail-panel edit-items-panel" aria-label="Items">
            {move || {
                let network = state.network().map(|attached| attached.network).unwrap_or_default();
                let request = asking(state);
                if state.save_shown() {
                    let tested = network.tested;
                    return view! {
                        <div class="draft-network-head">
                            <h2>"Save edits"</h2>
                            <span class="ds-tag">{if tested { "test passed" } else { "untested" }}</span>
                        </div>
                        <Diagram network=network.clone() />
                        <SaveView network save discard saving edit=true />
                    }
                    .into_any();
                }
                let summary = items_summary(&network, request.is_some());
                let tested = network.tested;
                let saved = state.saved.get().filter(|_| network.changed() == 0);
                let empty = network.nodes.is_empty() && request.is_none();
                view! {
                    <div class="draft-network-head">
                        <h2>"Items"</h2>
                        {(!empty).then(|| view! { <span class="ds-tag">{summary}</span> })}
                    </div>
                    {saved.map(|saved| view! { <SavedNote saved /> })}
                    {empty.then(|| view! { <StatusLabel status=Status::Running text="Opening the items" /> })}
                    <ul class="edit-items">
                        {network.nodes.into_iter().map(|node| view! { <ItemCard node tested /> }).collect_view()}
                        {request.map(|request| view! { <AskingCard request /> })}
                    </ul>
                }
                .into_any()
            }}
        </section>
    }
}

#[component]
fn SavedNote(saved: loon_dive_ipc::SaveResult) -> impl IntoView {
    view! {
        <div class="edit-saved" role="status">
            <b>{if saved.untested { "Saved untested" } else { "Saved" }}</b>
            <ul>
                {saved.files.into_iter().map(|file| {
                    let tag = match file.destination.as_str() {
                        "file" => "overwrote",
                        "pack" => "pack copy",
                        "override" => "override",
                        _ => "new",
                    };
                    view! {
                        <li>
                            <TypeIcon kind=kind_of(file.kind) size=12 />
                            <span class="mono write-path">{file.path}</span>
                            <span class="write-tag">{tag}</span>
                        </li>
                    }
                }).collect_view()}
            </ul>
        </div>
    }
}

pub fn before_text(evidence: &EvidenceView) -> String {
    match (&evidence.error, &evidence.output) {
        (Some(error), _) => error.clone(),
        (None, Some(serde_json::Value::String(text))) => text.clone(),
        (None, Some(output)) => serde_json::to_string_pretty(output).unwrap_or_default(),
        (None, None) => "No output was recorded".to_string(),
    }
}

#[component]
fn BeforeAfter(evidence: EvidenceView, test: DraftTest) -> impl IntoView {
    let failed = evidence.error.is_some();
    view! {
        <div class="edit-compare">
            <div class="edit-compare-head">
                {if test.passed {
                    view! { <StatusLabel status=Status::Ready text="Test passed" /> }.into_any()
                } else {
                    view! { <StatusLabel status=Status::Failed text="Test failed" /> }.into_any()
                }}
                <span class="hint">{test.entry.clone()}</span>
            </div>
            <div class="edit-compare-row" class:bad=failed>
                <span class="edit-compare-label">"Before"</span>
                <pre class="edit-compare-text">{before_text(&evidence)}</pre>
            </div>
            <div class="edit-compare-row" class:bad=!test.passed>
                <span class="edit-compare-label">"After"</span>
                <div class="edit-compare-text">{super::turn::markdown_view(&test.answer)}</div>
            </div>
        </div>
    }
}

#[component]
pub fn EvidencePane(state: ChatState) -> impl IntoView {
    view! {
        <section class="detail-panel call-detail" aria-label="Evidence">
            {move || state.evidence().map(|evidence| {
                let test = state
                    .network()
                    .and_then(|attached| attached.network.tests.last().cloned());
                let source = state.source();
                let session = evidence.session.clone();
                let error = evidence.error.clone();
                view! {
                    <header class="call-detail-head">
                        <div class="call-detail-title">
                            <h2>"Evidence"</h2>
                        </div>
                        {match source {
                            Some((_, title)) => view! {
                                <button type="button" class="link-button edit-source" on:click=move |_| state.open(session.clone())>
                                    {format!("From \u{201c}{title}\u{201d}")}
                                </button>
                            }
                            .into_any(),
                            None => view! { <p class="hint">"From a chat that's no longer here"</p> }.into_any(),
                        }}
                        <p class="edit-call">
                            <TypeIcon kind=kind_of(evidence.item.kind) size=13 />
                            <span class="mono">{evidence.item.name.clone()}</span>
                            {evidence.call.clone().map(|call| view! { <span class="hint mono">{call}</span> })}
                        </p>
                    </header>
                    {test.map(|test| view! { <BeforeAfter evidence=evidence.clone() test /> })}
                    <super::detail::FieldsPart title="Input" fields=evidence.input_fields.clone() />
                    <super::detail::FieldsPart title="Output" fields=evidence.output_fields.clone() />
                    {error.map(|error| view! {
                        <div class="call-detail-part">
                            <h3>"Error"</h3>
                            <pre class="yaml call-detail-error">{error}</pre>
                        </div>
                    })}
                }
            })}
        </section>
    }
}

#[component]
pub fn GateStrip(state: ChatState) -> impl IntoView {
    let shown = move || {
        if state.save_shown() {
            return None;
        }
        let busy = state.sending.get() || state.testing.get();
        state
            .network()
            .and_then(|attached| gate(&attached.network, busy))
    };
    let testing = move || state.testing.get() && !state.save_shown();
    view! {
        {move || testing().then(|| view! {
            <section class="gate-strip" aria-label="Testing" aria-live="polite">
                <span class="gate-strip-text"><b>"Testing."</b>" Rerunning the evidence’s input against the edits, then checking the answer."</span>
            </section>
        })}
        {move || shown().map(|changed| {
            let text = gate_text(changed, state.evidence().as_ref());
            let (lead, rest) = text.split_once(". ").map(|(a, b)| (format!("{a}."), b.to_string())).unwrap_or((text.clone(), String::new()));
            view! {
                <section class="gate-strip" aria-label="Edits ready">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 3h6M10 3v6L4.5 19a1.5 1.5 0 0 0 1.3 2h12.4a1.5 1.5 0 0 0 1.3-2L14 9V3"></path></svg>
                    <span class="gate-strip-text"><b>{lead}</b>" "{rest}</span>
                    <Button on_click=Callback::new(move |_| state.skip_test())>"Skip & Save"</Button>
                    <Button variant=Variant::Primary on_click=Callback::new(move |_| state.test_edits())>"Test"</Button>
                </section>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::NodeStatus;

    fn node(name: &str, origin: &str, changed: bool, status: NodeStatus) -> DraftNode {
        DraftNode {
            name: name.into(),
            kind: DraftKind::Plan,
            job: String::new(),
            model: None,
            principles: Vec::new(),
            takes: String::new(),
            returns: String::new(),
            change: String::new(),
            role: loon_dive_ipc::EditRole::AsIs,
            sketched: false,
            status,
            yaml: Some("b".into()),
            problems: Vec::new(),
            last_run: None,
            builder: None,
            note: None,
            secrets: Vec::new(),
            origin: origin.into(),
            pack: (origin == "pack").then(|| "web".into()),
            path: (origin != "builtin").then(|| "~/.config/dive/plans/x.yaml".into()),
            base: Some(if changed { "a" } else { "b" }.into()),
            changed,
        }
    }

    #[test]
    fn the_attach_ask_names_the_item_and_why() {
        let request = attach_request(
            "load_artifact",
            "Attach the tool web__tool__search to this edit? The empty time_range reaches SearXNG through this tool.",
        )
        .unwrap();
        assert_eq!(request.item.kind, DraftKind::Tool);
        assert_eq!(request.item.name, "web__tool__search");
        assert!(request.reason.starts_with("The empty time_range"));
        assert_eq!(pack_of(&request.item.name), Some("web"));
        assert_eq!(pack_of("scored_search"), None);
        assert!(attach_request("test_network", "Attach the tool x to this edit? y").is_none());
        assert!(attach_request("load_artifact", "Run the test?").is_none());
    }

    #[test]
    fn the_gate_opens_once_every_changed_item_is_drafted_and_untested() {
        let mut network = DraftNetwork {
            nodes: vec![
                node("scored_search", "file", true, NodeStatus::Drafted),
                node("search", "pack", false, NodeStatus::Drafted),
            ],
            ..DraftNetwork::default()
        };
        assert_eq!(gate(&network, false), Some(1));
        assert_eq!(gate(&network, true), None);
        network.nodes[1].status = NodeStatus::Drafting;
        assert_eq!(gate(&network, false), None);
        network.nodes[1].status = NodeStatus::Drafted;
        network.nodes[1].changed = true;
        assert_eq!(gate(&network, false), Some(2));
        network.tested = true;
        assert_eq!(gate(&network, false), None);
        network.tested = false;
        network
            .nodes
            .iter_mut()
            .for_each(|node| node.changed = false);
        assert_eq!(gate(&network, false), None);
    }

    #[test]
    fn the_gate_says_what_the_test_reruns() {
        let failed = EvidenceView {
            session: "t".into(),
            call: None,
            item: EditItem {
                kind: DraftKind::Plan,
                name: "p".into(),
            },
            input: serde_json::Value::Null,
            output: None,
            error: Some("boom".into()),
            input_fields: Vec::new(),
            output_fields: Vec::new(),
        };
        assert_eq!(
            gate_text(2, Some(&failed)),
            "2 items edited. Test reruns the failed call against both."
        );
        assert_eq!(
            gate_text(3, Some(&failed)),
            "3 items edited. Test reruns the failed call against them."
        );
        let fine = EvidenceView {
            error: None,
            ..failed
        };
        assert_eq!(
            gate_text(1, Some(&fine)),
            "1 item edited. Test reruns the call against it."
        );
        assert!(gate_text(1, None).starts_with("1 item edited. Test runs them"));
    }

    #[test]
    fn each_item_says_where_it_saves() {
        let file = node("scored_search", "file", true, NodeStatus::Drafted);
        assert_eq!(
            destination(&file).0,
            "Its own file \u{b7} ~/.config/dive/plans/x.yaml"
        );
        let pack = node("search", "pack", true, NodeStatus::Drafted);
        assert_eq!(
            destination(&pack),
            (
                "web pack copy".to_string(),
                Some("dive pack update would replace it")
            )
        );
        let builtin = node("infer", "builtin", true, NodeStatus::Drafted);
        assert!(destination(&builtin).0.contains("project override"));
        assert_eq!(edit_label(&file, false), "edited");
        assert_eq!(edit_label(&file, true), "ready");
        let same = node("x", "file", false, NodeStatus::Drafted);
        assert_eq!(edit_label(&same, false), "unchanged");
        let network = DraftNetwork {
            nodes: vec![file, same],
            ..DraftNetwork::default()
        };
        assert_eq!(
            items_summary(&network, true),
            "1 edited \u{b7} untested \u{b7} 1 waiting on you"
        );
    }
}
