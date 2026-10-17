use graph_runtime::runtime::Runtime;
use graph_runtime::workbench::{
    ArtifactKind, GateKind, NetworkView, Start, UiDecision, Workbench, WorkbenchEvent,
};
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftEvent, DraftFact, DraftInterview, DraftItem,
    DraftKind, DraftNetwork, DraftNode, DraftOpened, DraftRestate, DraftStart, DraftTest,
    FactState, NodeSecret, NodeStatus, RunEvent,
};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

pub type Emit = Arc<dyn Fn(DraftEvent) + Send + Sync>;

type Pending = (oneshot::Sender<UiDecision>, Option<Value>);

#[derive(Default)]
pub struct Approvals {
    next: AtomicU64,
    pending: Mutex<HashMap<u64, Pending>>,
}

impl Approvals {
    fn open(&self, reply: oneshot::Sender<UiDecision>, default: Option<Value>) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.pending.lock().unwrap().insert(id, (reply, default));
        id
    }

    pub fn answer(&self, id: u64, approve: bool, value: Option<Value>) -> bool {
        let Some((reply, default)) = self.pending.lock().unwrap().remove(&id) else {
            return false;
        };
        let decision = if approve {
            UiDecision::Skip {
                result: value.or(default).unwrap_or(Value::Null),
            }
        } else {
            UiDecision::Abort
        };
        reply.send(decision).is_ok()
    }
}

pub fn start(spec: &DraftStart) -> Start {
    match spec.kind {
        None if spec.thread.is_some() => Start::Resume(spec.thread.clone().unwrap_or_default()),
        None => Start::FrontDesk,
        Some(DraftKind::Agent) => Start::Agent(spec.name.clone()),
        Some(DraftKind::Tool) => Start::Tool(spec.name.clone()),
        Some(DraftKind::Plan) => Start::Plan(spec.name.clone()),
    }
}

fn kind(kind: ArtifactKind) -> DraftKind {
    match kind {
        ArtifactKind::Agent => DraftKind::Agent,
        ArtifactKind::Plan => DraftKind::Plan,
        ArtifactKind::Tool => DraftKind::Tool,
    }
}

pub fn needed_secrets(yaml: &str) -> Vec<String> {
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(yaml) else {
        return Vec::new();
    };
    let Some(env) = doc.get("env").and_then(|env| env.as_mapping()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = env
        .values()
        .filter_map(|value| value.as_str())
        .flat_map(graph_core::secrets::env_references)
        .filter(|reference| {
            reference.default.is_none() && graph_core::secrets::is_secret_name(reference.name)
        })
        .map(|reference| reference.name.to_string())
        .collect();
    names.sort();
    names.dedup();
    names
}

pub fn mark_secrets(network: &mut DraftNetwork, root: &std::path::Path) {
    let workspace = graph_runtime::runtime::Workspace::new(root);
    let system = graph_runtime::secrets::Secrets::system();
    for secret in network
        .nodes
        .iter_mut()
        .flat_map(|node| node.secrets.iter_mut())
    {
        secret.set = graph_runtime::secrets::reveal(&system, &workspace, &secret.name).is_some();
    }
}

pub fn network(view: &NetworkView) -> DraftNetwork {
    use graph_runtime::workbench::NodeStatus as Status;
    DraftNetwork {
        restate: view.restate.as_ref().map(|restate| DraftRestate {
            outcome: restate.outcome.clone(),
            success: restate.success.clone(),
            constraint: restate.constraint.clone(),
            out_of_scope: restate.out_of_scope.clone(),
        }),
        nodes: view
            .nodes
            .iter()
            .map(|node| DraftNode {
                name: node.name.clone(),
                kind: kind(node.kind),
                job: node.job.clone(),
                model: node.model.clone(),
                principles: node.principles.clone(),
                takes: node.takes.clone(),
                returns: node.returns.clone(),
                sketched: node.sketched,
                status: match node.status {
                    Status::Sketched => NodeStatus::Sketched,
                    Status::Proposed => NodeStatus::Proposed,
                    Status::Changed => NodeStatus::Changed,
                    Status::Drafting => NodeStatus::Drafting,
                    Status::Question => NodeStatus::Question,
                    Status::Drafted => NodeStatus::Drafted,
                    Status::Ready => NodeStatus::Ready,
                    Status::Failed => NodeStatus::Failed,
                },
                yaml: node.yaml.clone(),
                problems: node.problems.clone(),
                last_run: node.last_run.clone(),
                builder: node.builder.clone(),
                note: node.note.clone(),
                secrets: node
                    .yaml
                    .as_deref()
                    .filter(|_| node.kind == ArtifactKind::Tool)
                    .map(needed_secrets)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|name| NodeSecret { name, set: false })
                    .collect(),
            })
            .collect(),
        edges: view
            .edges
            .iter()
            .map(|edge| DraftEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
                kind: edge.kind.label().to_string(),
            })
            .collect(),
        tests: view
            .tests
            .iter()
            .map(|test| DraftTest {
                entry: test.entry.clone(),
                message: test.message.clone(),
                passed: test.passed,
                ran: test.ran.clone(),
                answer: test.answer.clone(),
            })
            .collect(),
        tested: view.tested,
        interview: view.interview.as_ref().map(|interview| DraftInterview {
            reply: interview.reply.clone(),
            confidence: interview.confidence,
            missing: interview.missing.clone(),
            question: interview.question.clone(),
            guess: interview.guess.clone(),
            facts: interview
                .facts
                .iter()
                .map(|fact| DraftFact {
                    label: fact.label.clone(),
                    text: fact.text.clone(),
                    state: match fact.state {
                        graph_runtime::workbench::FactState::Known => FactState::Known,
                        graph_runtime::workbench::FactState::Guess => FactState::Guess,
                        graph_runtime::workbench::FactState::Asking => FactState::Asking,
                        graph_runtime::workbench::FactState::Missing => FactState::Missing,
                    },
                    previous: fact.previous.clone(),
                })
                .collect(),
            confirmed: interview.confirmed,
        }),
        designs: view.designs.as_ref().map(|designs| {
            let design = |design: &graph_runtime::workbench::Design| DraftDesign {
                title: design.title.clone(),
                model: design.model.clone(),
                nodes: design
                    .nodes
                    .iter()
                    .map(|(node_kind, name)| (kind(*node_kind), name.clone()))
                    .collect(),
                lines: design.lines.clone(),
                principles: design.principles.clone(),
            };
            DraftDesigns {
                yours: design(&designs.yours),
                suggested: design(&designs.suggested),
            }
        }),
        testing: view.testing.clone(),
    }
}

pub fn plan_item(doc: &graph_core::pipeline::doc::PlanDoc, dirty: bool) -> DraftItem {
    DraftItem {
        kind: DraftKind::Plan,
        yaml: graph_core::pipeline::authoring::to_yaml(doc).unwrap_or_default(),
        problems: graph_core::pipeline::authoring::static_problems(doc),
        tested: false,
        last_run: None,
        dirty,
    }
}

pub fn current_item(workbench: &Workbench) -> Option<DraftItem> {
    workbench
        .plan()
        .map(|doc| plan_item(&doc, workbench.is_dirty()))
}

fn run(event: RunEvent) -> DraftEvent {
    DraftEvent::Run { event }
}

fn millis(elapsed: std::time::Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

pub fn handoff_note(note: &str, to: &str) -> Option<(String, bool)> {
    let rest = note.trim_start_matches('\u{21e2}').trim();
    let rest = rest.strip_suffix(to)?.trim_end();
    if let Some(from) = rest.strip_suffix("handed back to") {
        Some((from.trim().to_string(), true))
    } else {
        rest.strip_suffix("handed off to")
            .map(|from| (from.trim().to_string(), false))
    }
    .filter(|(from, _)| !from.is_empty())
}

pub fn translate(event: WorkbenchEvent, approvals: &Approvals) -> Vec<DraftEvent> {
    let one = match event {
        WorkbenchEvent::AgentDelta(text) => run(RunEvent::TextDelta { text }),
        WorkbenchEvent::AgentToolStarted(name) => run(RunEvent::ToolStarted {
            name,
            args: Value::Null,
        }),
        WorkbenchEvent::AgentToolFinished {
            name,
            is_error,
            elapsed,
        } => run(RunEvent::ToolFinished {
            name,
            millis: millis(elapsed),
            is_error,
        }),
        WorkbenchEvent::AgentModelCall(call) => run(crate::bridge::sink::model_call_event(&call)),
        WorkbenchEvent::TurnFinished(result) => run(match result {
            Ok(text) => RunEvent::Finished {
                output: Value::String(text),
                is_error: false,
            },
            Err(error) => RunEvent::Finished {
                output: serde_json::json!({ "error": error }),
                is_error: true,
            },
        }),
        WorkbenchEvent::ActiveAgent { name, note } => {
            let mut events = Vec::new();
            if let Some((from, back)) = note.as_deref().and_then(|note| handoff_note(note, &name)) {
                events.push(run(RunEvent::Handoff {
                    from,
                    to: name.clone(),
                    back,
                }));
            }
            events.push(DraftEvent::ActiveAgent { name, note });
            return events;
        }
        WorkbenchEvent::AgentNotice(text) | WorkbenchEvent::Status(text) => {
            DraftEvent::Notice { text }
        }
        WorkbenchEvent::DraftReplaced { doc, dirty } => DraftEvent::Item {
            item: Some(plan_item(&doc, dirty)),
        },
        WorkbenchEvent::NetworkChanged(view) => DraftEvent::Network {
            network: Box::new(network(&view)),
        },
        WorkbenchEvent::SubagentStarted {
            run: id,
            agent,
            input,
        } => run(RunEvent::SubagentStarted {
            run: id,
            agent,
            node: input["node"].as_str().map(str::to_string),
        }),
        WorkbenchEvent::SubagentTool {
            run: id,
            name,
            finished,
        } => run(RunEvent::SubagentTool {
            run: id,
            name,
            finished,
        }),
        WorkbenchEvent::SubagentFinished {
            run: id,
            output,
            is_error,
            seconds,
            ..
        } => run(RunEvent::SubagentFinished {
            run: id,
            status: output["status"].as_str().map(str::to_string),
            summary: crate::chat::outcome_summary(&output),
            is_error,
            seconds,
        }),
        WorkbenchEvent::Saved(result) => match result {
            Ok(message) => DraftEvent::Saved { ok: true, message },
            Err(message) => DraftEvent::Saved { ok: false, message },
        },
        WorkbenchEvent::GateAsk {
            kind,
            tool,
            reply,
            input,
            ..
        } => match kind {
            GateKind::Ask { schema, default } => {
                let id = approvals.open(reply, default.clone());
                DraftEvent::Ask {
                    id,
                    tool,
                    prompt: input["prompt"].as_str().map(str::to_string),
                    schema,
                    default,
                }
            }
            GateKind::BeforeCall | GateKind::OnError { .. } => {
                let _ = reply.send(UiDecision::Proceed {
                    continue_mode: true,
                });
                return Vec::new();
            }
        },
        _ => return Vec::new(),
    };
    vec![one]
}

pub struct DraftSession {
    pub workbench: Arc<Workbench>,
    pub approvals: Arc<Approvals>,
    forwarder: tauri::async_runtime::JoinHandle<()>,
}

impl Drop for DraftSession {
    fn drop(&mut self) {
        self.forwarder.abort();
    }
}

pub async fn open(
    runtime: &Runtime,
    spec: &DraftStart,
    root: PathBuf,
    emit: Emit,
) -> anyhow::Result<(DraftSession, DraftOpened)> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let workbench = Arc::new(Workbench::open(runtime, start(spec), root.clone(), tx).await?);
    let approvals = Arc::new(Approvals::default());
    let forward_approvals = approvals.clone();
    let forward_root = root.clone();
    let forwarder = tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            for mut event in translate(event, &forward_approvals) {
                if let DraftEvent::Network { network } = &mut event {
                    mark_secrets(network, &forward_root);
                }
                emit(event);
            }
        }
    });
    let opened = DraftOpened {
        active: workbench.active_agent(),
        item: current_item(&workbench),
        network: {
            let mut opened = network(&workbench.network());
            mark_secrets(&mut opened, &root);
            opened
        },
        thread: workbench.thread_id(),
    };
    Ok((
        DraftSession {
            workbench,
            approvals,
            forwarder,
        },
        opened,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_needs_the_secrets_its_env_reads_without_a_default() {
        let yaml = "name: crawl\nenv:\n  KEY: ${CRAWL4AI_API_KEY}\n  URL: ${CRAWL4AI_URL:-http://x}\n  BOTH: \"${CRAWL4AI_API_KEY}:${OTHER_TOKEN}\"\n";
        assert_eq!(
            needed_secrets(yaml),
            vec!["CRAWL4AI_API_KEY".to_string(), "OTHER_TOKEN".to_string()]
        );
        assert!(needed_secrets("name: plain\n").is_empty());
    }

    #[test]
    fn workbench_turn_events_reach_the_ui_as_run_events() {
        let approvals = Approvals::default();
        let events = translate(
            WorkbenchEvent::ActiveAgent {
                name: "network_drafter".into(),
                note: Some("\u{21e2} front_desk handed off to network_drafter".into()),
            },
            &approvals,
        );
        assert_eq!(
            events,
            vec![
                DraftEvent::Run {
                    event: RunEvent::Handoff {
                        from: "front_desk".into(),
                        to: "network_drafter".into(),
                        back: false,
                    },
                },
                DraftEvent::ActiveAgent {
                    name: "network_drafter".into(),
                    note: Some("\u{21e2} front_desk handed off to network_drafter".into()),
                },
            ]
        );
        let finished = translate(
            WorkbenchEvent::AgentToolFinished {
                name: "workbench__set_sketch".into(),
                is_error: false,
                elapsed: std::time::Duration::from_millis(40),
            },
            &approvals,
        );
        assert_eq!(
            finished,
            vec![DraftEvent::Run {
                event: RunEvent::ToolFinished {
                    name: "workbench__set_sketch".into(),
                    millis: 40,
                    is_error: false,
                },
            }]
        );
        let call = |site: &str| graph_core::usage::ModelCallEvent {
            kind: graph_config::ModelKind::Chat,
            site: site.into(),
            role: "chat".into(),
            provider: "anthropic".into(),
            model: "haiku".into(),
            usage: Default::default(),
            elapsed: std::time::Duration::from_millis(900),
            cost_usd: Some(0.002),
            input: None,
            output: None,
        };
        let own = translate(
            WorkbenchEvent::AgentModelCall(Box::new(call("agent:network_drafter"))),
            &approvals,
        );
        assert!(matches!(
            own.as_slice(),
            [DraftEvent::Run {
                event: RunEvent::ModelCall { millis: 900, .. }
            }]
        ));
        let nested = translate(
            WorkbenchEvent::AgentModelCall(Box::new(call(
                "agent:network_drafter/agent__tool_drafter",
            ))),
            &approvals,
        );
        assert!(matches!(
            nested.as_slice(),
            [DraftEvent::Run {
                event: RunEvent::ModelCall { nested: true, .. }
            }]
        ));
        let done = translate(WorkbenchEvent::TurnFinished(Err("boom".into())), &approvals);
        assert!(matches!(
            done.as_slice(),
            [DraftEvent::Run {
                event: RunEvent::Finished { is_error: true, .. }
            }]
        ));
    }

    #[test]
    fn starts_map_to_workbench_modes() {
        assert!(matches!(
            start(&DraftStart {
                kind: None,
                name: None,
                thread: None
            }),
            Start::FrontDesk
        ));
        assert!(matches!(
            start(&DraftStart { kind: None, name: None, thread: Some("t1".into()) }),
            Start::Resume(id) if id == "t1"
        ));
        assert!(matches!(
            start(&DraftStart { kind: Some(DraftKind::Tool), name: Some("greet".into()), thread: None }),
            Start::Tool(Some(name)) if name == "greet"
        ));
        assert!(matches!(
            start(&DraftStart {
                kind: Some(DraftKind::Plan),
                name: None,
                thread: None
            }),
            Start::Plan(None)
        ));
    }

    #[tokio::test]
    async fn approvals_answer_once_with_the_value_or_the_default() {
        let approvals = Approvals::default();
        let (tx, rx) = oneshot::channel();
        let id = approvals.open(tx, Some(serde_json::json!({"approved": true})));
        assert!(approvals.answer(id, true, None));
        assert!(!approvals.answer(id, true, None));
        match rx.await.unwrap() {
            UiDecision::Skip { result } => assert_eq!(result["approved"], true),
            _ => panic!("expected the default to be injected"),
        }
        let (tx, rx) = oneshot::channel();
        let id = approvals.open(tx, None);
        assert!(approvals.answer(id, false, None));
        assert!(matches!(rx.await.unwrap(), UiDecision::Abort));
    }

    #[tokio::test]
    async fn debugger_pauses_never_reach_the_ui() {
        let approvals = Approvals::default();
        let (tx, rx) = oneshot::channel();
        let event = WorkbenchEvent::GateAsk {
            kind: GateKind::BeforeCall,
            path: "E1".into(),
            tool: "user__x".into(),
            input: Value::Null,
            call_stack: Vec::new(),
            scope: serde_json::Map::new(),
            reply: tx,
        };
        assert!(translate(event, &approvals).is_empty());
        assert!(matches!(rx.await.unwrap(), UiDecision::Proceed { .. }));
    }
}
