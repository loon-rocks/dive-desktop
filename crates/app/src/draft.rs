use graph_runtime::runtime::Runtime;
use graph_runtime::workbench::{
    ArtifactKind, GateKind, NetworkView, Start, UiDecision, Workbench, WorkbenchEvent,
};
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftEvent, DraftFact, DraftHistory, DraftInterview,
    DraftItem, DraftKind, DraftNetwork, DraftNode, DraftOpened, DraftRestate, DraftStart,
    DraftTest, FactState, NodeSecret, NodeStatus,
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

const REPLAYED_RUNS: u64 = 1 << 40;

pub fn history(entries: &[graph_core::NewEntry]) -> Vec<DraftHistory> {
    use graph_core::store::EntryBody;
    use graph_llm::types::ChatMessage;
    let mut out = Vec::new();
    let mut calls: HashMap<String, String> = HashMap::new();
    let mut runs = 0u64;
    for entry in entries {
        match &entry.body {
            EntryBody::Message {
                message: ChatMessage::User { content },
            } if entry.author == "user" => out.push(DraftHistory::User {
                text: content.clone(),
            }),
            EntryBody::Message {
                message:
                    ChatMessage::Assistant {
                        content,
                        tool_calls,
                        ..
                    },
            } => {
                let text = content
                    .as_ref()
                    .filter(|text| !text.trim().is_empty())
                    .cloned()
                    .or_else(|| {
                        tool_calls
                            .iter()
                            .find_map(|call| call.arguments["reply"].as_str().map(str::to_string))
                    });
                for call in tool_calls {
                    calls.insert(call.id.clone(), call.name.clone());
                    out.push(DraftHistory::Event {
                        event: DraftEvent::ToolStarted {
                            name: call.name.clone(),
                        },
                    });
                }
                if let Some(text) = text {
                    out.push(DraftHistory::Agent {
                        author: entry.author.clone(),
                        text,
                    });
                }
            }
            EntryBody::Message {
                message:
                    ChatMessage::ToolResult {
                        tool_call_id,
                        is_error,
                        ..
                    },
            } => {
                if let Some(name) = calls.get(tool_call_id) {
                    out.push(DraftHistory::Event {
                        event: DraftEvent::ToolFinished {
                            name: name.clone(),
                            is_error: *is_error,
                        },
                    });
                }
            }
            EntryBody::Message { .. } => {}
            EntryBody::Handoff { from, to, via, .. } => out.push(DraftHistory::Event {
                event: DraftEvent::ActiveAgent {
                    name: to.clone(),
                    note: Some(format!(
                        "\u{21e2} {from} handed {} to {to}",
                        if via.as_deref() == Some("transfer_back") {
                            "back"
                        } else {
                            "off"
                        }
                    )),
                },
            }),
            EntryBody::SubagentRun {
                agent,
                input,
                messages,
                output,
                final_,
                ..
            } => {
                runs += 1;
                let run = REPLAYED_RUNS + runs;
                out.push(DraftHistory::Event {
                    event: DraftEvent::SubagentStarted {
                        run,
                        agent: agent.clone(),
                        node: input["node"].as_str().map(str::to_string),
                    },
                });
                let mut inner: HashMap<&str, &str> = HashMap::new();
                for message in messages {
                    match message {
                        ChatMessage::Assistant { tool_calls, .. } => {
                            for call in tool_calls {
                                inner.insert(&call.id, &call.name);
                                out.push(DraftHistory::Event {
                                    event: DraftEvent::SubagentTool {
                                        run,
                                        name: call.name.clone(),
                                        finished: None,
                                    },
                                });
                            }
                        }
                        ChatMessage::ToolResult {
                            tool_call_id,
                            is_error,
                            ..
                        } => {
                            if let Some(name) = inner.get(tool_call_id.as_str()) {
                                out.push(DraftHistory::Event {
                                    event: DraftEvent::SubagentTool {
                                        run,
                                        name: name.to_string(),
                                        finished: Some(!*is_error),
                                    },
                                });
                            }
                        }
                        _ => {}
                    }
                }
                out.push(DraftHistory::Event {
                    event: DraftEvent::SubagentFinished {
                        run,
                        agent: agent.clone(),
                        status: output["status"].as_str().map(str::to_string),
                        summary: output["summary"]
                            .as_str()
                            .or_else(|| output["error"].as_str())
                            .map(str::to_string),
                        is_error: !*final_ || output["status"].as_str() == Some("failed"),
                        seconds: entry.ms.unwrap_or(0) as f64 / 1000.0,
                    },
                });
            }
        }
    }
    out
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
    let workbench = Arc::new(Workbench::open(runtime, start(spec), root.clone(), tx).await?);
    let approvals = Arc::new(Approvals::default());
    let forward_approvals = approvals.clone();
    let forward_root = root.clone();
    let forwarder = tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            if let Some(mut event) = translate(event, &forward_approvals) {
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
    fn a_tool_needs_the_secrets_its_env_reads_without_a_default() {
        let yaml = "name: crawl\nenv:\n  KEY: ${CRAWL4AI_API_KEY}\n  URL: ${CRAWL4AI_URL:-http://x}\n  BOTH: \"${CRAWL4AI_API_KEY}:${OTHER_TOKEN}\"\n";
        assert_eq!(
            needed_secrets(yaml),
            vec!["CRAWL4AI_API_KEY".to_string(), "OTHER_TOKEN".to_string()]
        );
        assert!(needed_secrets("name: plain\n").is_empty());
    }

    #[test]
    fn history_replays_tool_calls_handoffs_and_subagent_runs() {
        use graph_core::store::EntryBody;
        use graph_core::NewEntry;
        use graph_llm::types::{ChatMessage, ToolCall};
        let call = |id: &str, name: &str| ToolCall {
            id: id.into(),
            name: name.into(),
            arguments: serde_json::json!({}),
        };
        let result = |id: &str, is_error: bool| ChatMessage::ToolResult {
            tool_call_id: id.into(),
            content: Value::Null,
            is_error,
        };
        let entries = vec![
            NewEntry::new(
                "user",
                EntryBody::Message {
                    message: ChatMessage::User {
                        content: "hi".into(),
                    },
                },
            ),
            NewEntry::new(
                "front_desk",
                EntryBody::Handoff {
                    from: "front_desk".into(),
                    to: "network_drafter".into(),
                    message: String::new(),
                    via: None,
                },
            ),
            NewEntry::new(
                "network_drafter",
                EntryBody::Message {
                    message: ChatMessage::Assistant {
                        content: Some("Sketching.".into()),
                        tool_calls: vec![call("a", "workbench__set_sketch")],
                        thinking: Default::default(),
                    },
                },
            ),
            NewEntry::new(
                "network_drafter",
                EntryBody::Message {
                    message: result("a", true),
                },
            ),
            NewEntry::new(
                "tool_drafter",
                EntryBody::SubagentRun {
                    agent: "tool_drafter".into(),
                    caller: "network_drafter".into(),
                    input: serde_json::json!({"node": "crawl"}),
                    messages: vec![
                        ChatMessage::Assistant {
                            content: None,
                            tool_calls: vec![call("b", "builtin__try_tool")],
                            thinking: Default::default(),
                        },
                        result("b", false),
                    ],
                    output: serde_json::json!({"status": "drafted", "summary": "done"}),
                    final_: true,
                },
            ),
        ];
        let replayed = history(&entries);
        assert!(replayed.iter().all(|entry| match entry {
            DraftHistory::Event {
                event: DraftEvent::SubagentStarted { run, .. },
            } => *run < (1 << 53),
            _ => true,
        }));
        let kinds: Vec<String> = replayed
            .iter()
            .map(|entry| match entry {
                DraftHistory::User { text } => format!("user {text}"),
                DraftHistory::Agent { author, text } => format!("{author} {text}"),
                DraftHistory::Event { event } => match event {
                    DraftEvent::ToolStarted { name } => format!("start {name}"),
                    DraftEvent::ToolFinished { name, is_error } => {
                        format!("finish {name} {is_error}")
                    }
                    DraftEvent::ActiveAgent { note, .. } => note.clone().unwrap_or_default(),
                    DraftEvent::SubagentStarted { agent, node, .. } => {
                        format!("sub {agent} {}", node.clone().unwrap_or_default())
                    }
                    DraftEvent::SubagentTool { name, finished, .. } => {
                        format!("subtool {name} {finished:?}")
                    }
                    DraftEvent::SubagentFinished {
                        status, is_error, ..
                    } => {
                        format!("subdone {} {is_error}", status.clone().unwrap_or_default())
                    }
                    other => format!("{other:?}"),
                },
            })
            .collect();
        assert_eq!(
            kinds,
            vec![
                "user hi",
                "\u{21e2} front_desk handed off to network_drafter",
                "start workbench__set_sketch",
                "network_drafter Sketching.",
                "finish workbench__set_sketch true",
                "sub tool_drafter crawl",
                "subtool builtin__try_tool None",
                "subtool builtin__try_tool Some(true)",
                "subdone drafted false",
            ]
        );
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
        assert!(translate(event, &approvals).is_none());
        assert!(matches!(rx.await.unwrap(), UiDecision::Proceed { .. }));
    }
}
