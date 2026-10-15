use graph_runtime::cancel::CancelHandle;
use loon_dive_ipc::{ActivityItem, RunState};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::Notify;

struct Run {
    item: ActivityItem,
    cancel: CancelHandle,
}

#[derive(Default)]
pub struct Runs {
    inner: Mutex<(u64, BTreeMap<u64, Run>)>,
    finished: Notify,
}

impl Runs {
    pub fn start(&self, label: &str, cancel: CancelHandle) -> u64 {
        let mut inner = self.inner.lock().unwrap();
        inner.0 += 1;
        let id = inner.0;
        inner.1.insert(
            id,
            Run {
                item: ActivityItem {
                    id,
                    label: label.to_string(),
                    state: RunState::Running,
                },
                cancel,
            },
        );
        id
    }

    pub fn waiting(&self, id: u64, waiting: bool) {
        if let Some(run) = self.inner.lock().unwrap().1.get_mut(&id) {
            run.item.state = if waiting {
                RunState::WaitingOnUser
            } else {
                RunState::Running
            };
        }
    }

    pub fn finish(&self, id: u64) {
        self.inner.lock().unwrap().1.remove(&id);
        self.finished.notify_waiters();
    }

    pub fn cancel(&self, id: u64) -> bool {
        match self.inner.lock().unwrap().1.get(&id) {
            Some(run) => {
                run.cancel.cancel();
                true
            }
            None => false,
        }
    }

    pub fn cancel_all(&self) {
        for run in self.inner.lock().unwrap().1.values() {
            run.cancel.cancel();
        }
    }

    pub fn is_idle(&self) -> bool {
        self.inner.lock().unwrap().1.is_empty()
    }

    pub async fn wait_idle(&self, limit: Duration) -> bool {
        let wait = async {
            loop {
                let finished = self.finished.notified();
                if self.is_idle() {
                    return;
                }
                finished.await;
            }
        };
        tokio::time::timeout(limit, wait).await.is_ok()
    }

    pub fn snapshot(&self) -> Vec<ActivityItem> {
        self.inner
            .lock()
            .unwrap()
            .1
            .values()
            .map(|run| run.item.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn runs_track_waiting_and_leave_when_finished() {
        let runs = Runs::default();
        let a = runs.start("first", CancelHandle::new());
        let b = runs.start("second", CancelHandle::new());
        runs.waiting(b, true);
        let snapshot = runs.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].state, RunState::Running);
        assert_eq!(snapshot[1].state, RunState::WaitingOnUser);
        runs.finish(a);
        assert_eq!(
            runs.snapshot().iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![b]
        );
    }

    #[test]
    fn cancelling_reaches_the_run_handles() {
        let runs = Runs::default();
        let first = CancelHandle::new();
        let second = CancelHandle::new();
        let a = runs.start("first", first.clone());
        runs.start("second", second.clone());
        assert!(runs.cancel(a));
        assert!(first.is_cancelled() && !second.is_cancelled());
        assert!(!runs.cancel(99));
        runs.cancel_all();
        assert!(second.is_cancelled());
    }

    #[tokio::test]
    async fn waiting_for_idle_returns_when_the_last_run_finishes_or_times_out() {
        let runs = Arc::new(Runs::default());
        assert!(runs.wait_idle(Duration::from_millis(10)).await);
        let id = runs.start("slow", CancelHandle::new());
        assert!(!runs.wait_idle(Duration::from_millis(50)).await);
        let finisher = runs.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            finisher.finish(id);
        });
        assert!(runs.wait_idle(Duration::from_secs(1)).await);
    }
}
