use crate::ds::button::Button;
use crate::ipc;
use crate::timing::{next_frame, sleep};
use leptos::prelude::*;
use leptos::task::spawn_local;

const SHOWN_MS: u32 = 6000;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Saved(Capture, String),
    Failed(Capture, String),
}

#[derive(Clone, Copy)]
pub struct Screenshots {
    pub outcome: RwSignal<Option<Outcome>>,
    shown: RwSignal<u64>,
}

impl Screenshots {
    pub fn new() -> Self {
        Self {
            outcome: RwSignal::new(None),
            shown: RwSignal::new(0),
        }
    }

    pub fn take(self) {
        self.outcome.set(None);
        spawn_local(async move {
            next_frame().await;
            next_frame().await;
            sleep(50).await;
            let file = file_name(&js_sys::Date::new_0());
            let outcome = match ipc::take_screenshot(&file).await {
                Ok(path) => Outcome::Saved(Capture::Screenshot, path),
                Err(problem) => Outcome::Failed(Capture::Screenshot, problem),
            };
            self.show(outcome);
        });
    }

    pub fn snapshot(self, ui: loon_dive_ipc::UiState) {
        self.outcome.set(None);
        spawn_local(async move {
            let file = snapshot_name(&js_sys::Date::new_0());
            let outcome = match ipc::capture_snapshot(&file, &ui).await {
                Ok(path) => Outcome::Saved(Capture::Snapshot, path),
                Err(problem) => Outcome::Failed(Capture::Snapshot, problem),
            };
            self.show(outcome);
        });
    }

    fn show(self, outcome: Outcome) {
        let generation = self.shown.get_untracked() + 1;
        self.shown.set(generation);
        self.outcome.set(Some(outcome));
        spawn_local(async move {
            sleep(SHOWN_MS).await;
            if self.shown.get_untracked() == generation {
                self.outcome.set(None);
            }
        });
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

#[component]
pub fn ScreenshotNotice(screenshots: Screenshots) -> impl IntoView {
    move || {
        screenshots.outcome.get().map(|outcome| match outcome {
            Outcome::Saved(capture, path) => {
                let reveal = path.clone();
                view! {
                    <div class="screenshot-notice" role="status">
                        <span class="screenshot-notice-text">{format!("{} saved", capture.label())}</span>
                        <Button on_click=Callback::new(move |_| {
                            let path = reveal.clone();
                            spawn_local(async move {
                                let _ = ipc::reveal_screenshot(&path).await;
                            });
                        })>"Show in Finder"</Button>
                    </div>
                }
                .into_any()
            }
            Outcome::Failed(capture, problem) => view! {
                <div class="screenshot-notice failed" role="alert">
                    <span class="screenshot-notice-text">{format!("{} failed: {problem}", capture.label())}</span>
                </div>
            }
            .into_any(),
        })
    }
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
