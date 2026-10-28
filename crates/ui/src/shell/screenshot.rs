use crate::ds::toast::{Action, Toasts};
use crate::ipc;
use crate::timing::{next_frame, sleep};
use leptos::prelude::*;
use leptos::task::spawn_local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Screenshot,
    Snapshot,
}

impl Capture {
    pub fn label(self) -> &'static str {
        match self {
            Capture::Screenshot => "Screenshot",
            Capture::Snapshot => "Snapshot",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Screenshots {
    toasts: Toasts,
}

impl Screenshots {
    pub fn new(toasts: Toasts) -> Self {
        Self { toasts }
    }

    pub fn take(self) {
        spawn_local(async move {
            next_frame().await;
            next_frame().await;
            sleep(50).await;
            let file = file_name(&js_sys::Date::new_0());
            self.report(Capture::Screenshot, ipc::take_screenshot(&file).await);
        });
    }

    pub fn snapshot(self, ui: loon_dive_ipc::UiState) {
        spawn_local(async move {
            let file = snapshot_name(&js_sys::Date::new_0());
            self.report(Capture::Snapshot, ipc::capture_snapshot(&file, &ui).await);
        });
    }

    fn report(self, capture: Capture, outcome: Result<String, String>) {
        match outcome {
            Ok(path) => self.toasts.success(
                format!("{} saved", capture.label()),
                Some(Action {
                    label: "Show in Finder".to_string(),
                    run: Callback::new(move |_| {
                        let path = path.clone();
                        spawn_local(async move {
                            let _ = ipc::reveal_screenshot(&path).await;
                        });
                    }),
                }),
            ),
            Err(problem) => self.toasts.error(
                format!("Couldn't save the {}", capture.label().to_lowercase()),
                problem,
            ),
        }
    }
}

pub fn file_name(now: &js_sys::Date) -> String {
    stamped(
        now.get_full_year(),
        now.get_month() + 1,
        now.get_date(),
        now.get_hours(),
        now.get_minutes(),
        now.get_seconds(),
    )
}

pub fn snapshot_name(now: &js_sys::Date) -> String {
    let png = file_name(now);
    format!(
        "Dive snapshot{}.zip",
        png.trim_start_matches("Dive").trim_end_matches(".png")
    )
}

pub fn stamped(year: u32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("Dive {year:04}-{month:02}-{day:02} at {hour:02}.{minute:02}.{second:02}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_sort_by_time_and_pad_every_field() {
        assert_eq!(
            stamped(2026, 3, 7, 9, 5, 2),
            "Dive 2026-03-07 at 09.05.02.png"
        );
        assert!(stamped(2026, 10, 15, 9, 0, 0) < stamped(2026, 10, 15, 10, 0, 0));
    }
}
