use graph_runtime::runtime::Runtime;
use graph_runtime::workbench::{
    ArtifactKind, ArtifactView, GateKind, Start, UiDecision, Workbench, WorkbenchEvent,
};
use loon_dive_ipc::{DraftEvent, DraftItem, DraftKind, DraftOpened, DraftStart};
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
        None => Start::FrontDesk,
        Some(DraftKind::Agent) => Start::Agent(spec.name.clone()),
        Some(DraftKind::Tool) => Start::Tool(spec.name.clone()),
        Some(DraftKind::Plan) => Start::Plan(spec.name.clone()),
    }
}

pub fn artifact_item(view: &ArtifactView, dirty: bool) -> DraftItem {
    DraftItem {
        kind: match view.kind {
            ArtifactKind::Agent => DraftKind::Agent,
            ArtifactKind::Tool => DraftKind::Tool,
        },
        yaml: view.yaml.clone(),
        problems: view.problems.clone(),
        tested: view.tested,
        last_run: view.last_run.clone(),
        dirty,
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
    match workbench.artifact() {
        Some(view) => Some(artifact_item(&view, workbench.is_dirty())),
        None => workbench
            .plan()
            .map(|doc| plan_item(&doc, workbench.is_dirty())),
    }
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
        WorkbenchEvent::ArtifactChanged(view) => DraftEvent::Item {
            item: view.map(|view| artifact_item(&view, true)),
        },
        WorkbenchEvent::Saved(result) => match result {
            Ok(message) => DraftEvent::Saved { ok: true, message },
            Err(message) => DraftEvent::Saved { ok: false, message },
        },
        WorkbenchEvent::GateAsk {
            kind, tool, reply, ..
        } => match kind {
            GateKind::Ask { schema, default } => {
                let id = approvals.open(reply, default.clone());
                DraftEvent::Ask {
                    id,
                    tool,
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
                name: None
            }),
            Start::FrontDesk
        ));
        assert!(matches!(
            start(&DraftStart { kind: Some(DraftKind::Tool), name: Some("greet".into()) }),
            Start::Tool(Some(name)) if name == "greet"
        ));
        assert!(matches!(
            start(&DraftStart {
                kind: Some(DraftKind::Plan),
                name: None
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
