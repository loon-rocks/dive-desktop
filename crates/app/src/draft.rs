use graph_runtime::runtime::Runtime;
use graph_runtime::workbench::{
    ArtifactKind, GateKind, NetworkView, Start, UiDecision, Workbench, WorkbenchEvent,
};
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftEvent, DraftFact, DraftHistory, DraftInterview,
    DraftItem, DraftKind, DraftNetwork, DraftNode, DraftOpened, DraftRestate, DraftStart,
    DraftTest, FactState, NodeStatus,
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

pub fn history(entries: &[graph_core::NewEntry]) -> Vec<DraftHistory> {
    use graph_core::store::EntryBody;
    use graph_llm::types::ChatMessage;
    entries
        .iter()
        .filter_map(|entry| match &entry.body {
            EntryBody::Message {
                message: ChatMessage::User { content },
            } if entry.author == "user" => Some(DraftHistory::User {
                text: content.clone(),
            }),
            EntryBody::Message {
                message:
                    ChatMessage::Assistant {
                        content: Some(text),
                        ..
                    },
            } if !text.trim().is_empty() => Some(DraftHistory::Agent {
                author: entry.author.clone(),
                text: text.clone(),
            }),
            EntryBody::Message {
                message: ChatMessage::Assistant { tool_calls, .. },
            } => tool_calls
                .iter()
                .find_map(|call| call.arguments["reply"].as_str().map(str::to_string))
                .map(|text| DraftHistory::Agent {
                    author: entry.author.clone(),
                    text,
                }),
            _ => None,
        })
        .collect()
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

pub fn translate(event: WorkbenchEvent, approvals: &Approvals) -> Option<DraftEvent> {
    Some(match event {
        WorkbenchEvent::AgentDelta(text) => DraftEvent::Delta { text },
        WorkbenchEvent::AgentToolStarted(name) => DraftEvent::ToolStarted { name },
        WorkbenchEvent::AgentToolFinished { name, is_error } => {
            DraftEvent::ToolFinished { name, is_error }
        }
        WorkbenchEvent::TurnFinished(result) => DraftEvent::TurnFinished {
            error: result.err(),
        },
        WorkbenchEvent::ActiveAgent { name, note } => DraftEvent::ActiveAgent { name, note },
        WorkbenchEvent::AgentNotice(text) | WorkbenchEvent::Status(text) => {
            DraftEvent::Notice { text }
        }
        WorkbenchEvent::DraftReplaced { doc, dirty } => DraftEvent::Item {
            item: Some(plan_item(&doc, dirty)),
        },
        WorkbenchEvent::NetworkChanged(view) => DraftEvent::Network {
            network: Box::new(network(&view)),
        },
        WorkbenchEvent::SubagentStarted { run, agent, input } => DraftEvent::SubagentStarted {
            run,
            agent,
            node: input["node"].as_str().map(str::to_string),
        },
        WorkbenchEvent::SubagentTool {
            run,
            name,
            finished,
        } => DraftEvent::SubagentTool {
            run,
            name,
            finished,
        },
        WorkbenchEvent::SubagentFinished {
            run,
            agent,
            output,
            is_error,
            seconds,
        } => DraftEvent::SubagentFinished {
            run,
            agent,
            status: output["status"].as_str().map(str::to_string),
            summary: output["summary"]
                .as_str()
                .or_else(|| output["error"].as_str())
                .map(str::to_string),
            is_error,
            seconds,
        },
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
            GateKind::BeforeCall => {
                let _ = reply.send(UiDecision::Proceed {
                    continue_mode: true,
                });
                return None;
            }
            GateKind::OnError { .. } => {
                let _ = reply.send(UiDecision::Proceed {
                    continue_mode: true,
                });
                return None;
            }
        },
        _ => return None,
    })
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
    let workbench = Arc::new(Workbench::open(runtime, start(spec), root, tx).await?);
    let approvals = Arc::new(Approvals::default());
    let forward_approvals = approvals.clone();
    let forwarder = tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            if let Some(event) = translate(event, &forward_approvals) {
                emit(event);
            }
        }
    });
    let opened = DraftOpened {
        active: workbench.active_agent(),
        item: current_item(&workbench),
        network: network(&workbench.network()),
        history: history(&workbench.history.lock().await),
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
        assert!(translate(event, &approvals).is_none());
        assert!(matches!(rx.await.unwrap(), UiDecision::Proceed { .. }));
    }
}
