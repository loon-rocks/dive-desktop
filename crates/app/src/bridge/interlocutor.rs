use super::Emit;
use async_trait::async_trait;
use dive_core::pipeline::{AskOutcome, AskRequest, Interlocutor, Notice};
use loon_dive_ipc::RunEvent;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Asks {
    next: AtomicU64,
    pending: Mutex<HashMap<u64, oneshot::Sender<Option<Value>>>>,
}

impl Asks {
    fn open(&self) -> (u64, oneshot::Receiver<Option<Value>>) {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        (id, rx)
    }

    pub fn answer(&self, id: u64, value: Option<Value>) -> bool {
        match self.pending.lock().unwrap().remove(&id) {
            Some(tx) => tx.send(value).is_ok(),
            None => false,
        }
    }

    fn forget(&self, id: u64) {
        self.pending.lock().unwrap().remove(&id);
    }
}

pub type OnWait = Arc<dyn Fn(bool) + Send + Sync>;

pub struct UiInterlocutor {
    emit: Emit,
    asks: Arc<Asks>,
    on_wait: OnWait,
    turn: tokio::sync::Mutex<()>,
}

impl UiInterlocutor {
    pub fn new(emit: Emit, asks: Arc<Asks>, on_wait: OnWait) -> Self {
        Self {
            emit,
            asks,
            on_wait,
            turn: tokio::sync::Mutex::new(()),
        }
    }
}

#[async_trait]
impl Interlocutor for UiInterlocutor {
    async fn notify(&self, notice: Notice) {
        let detail = serde_json::to_value(&notice.detail)
            .ok()
            .and_then(|detail| serde_json::from_value::<loon_dive_ipc::AskDetail>(detail).ok());
        let approval = serde_json::to_value(notice.approval)
            .ok()
            .and_then(|approval| serde_json::from_value(approval).ok());
        if let (Some(loon_dive_ipc::AskDetail::TestRun(detail)), Some(approval)) =
            (detail, approval)
        {
            (self.emit)(RunEvent::Tested {
                step: notice.path.to_string(),
                detail,
                approval,
            });
        }
    }

    async fn ask(&self, request: AskRequest) -> AskOutcome {
        let _turn = self.turn.lock().await;
        let (id, rx) = self.asks.open();
        (self.on_wait)(true);
        (self.emit)(RunEvent::Ask {
            id,
            step: request.path.to_string(),
            prompt: request.prompt,
            schema: request.schema,
            default: request.default,
            detail: request
                .detail
                .and_then(|detail| serde_json::to_value(detail).ok())
                .and_then(|detail| serde_json::from_value(detail).ok()),
        });
        let outcome = match rx.await {
            Ok(Some(value)) => AskOutcome::Answered(value),
            Ok(None) => AskOutcome::Declined,
            Err(_) => AskOutcome::Unavailable("the question was dropped".to_string()),
        };
        self.asks.forget(id);
        (self.on_wait)(false);
        outcome
    }
}
