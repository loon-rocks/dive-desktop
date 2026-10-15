use loon_dive_ipc::{ActivityItem, RunState};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct Runs {
    inner: Mutex<(u64, BTreeMap<u64, ActivityItem>)>,
}

impl Runs {
    pub fn start(&self, label: &str) -> u64 {
        let mut inner = self.inner.lock().unwrap();
        inner.0 += 1;
        let id = inner.0;
        inner.1.insert(
            id,
            ActivityItem {
                id,
                label: label.to_string(),
                state: RunState::Running,
            },
        );
        id
    }

    pub fn waiting(&self, id: u64, waiting: bool) {
        if let Some(item) = self.inner.lock().unwrap().1.get_mut(&id) {
            item.state = if waiting {
                RunState::WaitingOnUser
            } else {
                RunState::Running
            };
        }
    }

    pub fn finish(&self, id: u64) {
        self.inner.lock().unwrap().1.remove(&id);
    }

    pub fn snapshot(&self) -> Vec<ActivityItem> {
        self.inner.lock().unwrap().1.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_track_waiting_and_leave_when_finished() {
        let runs = Runs::default();
        let a = runs.start("first");
        let b = runs.start("second");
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
}
