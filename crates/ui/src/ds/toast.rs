use crate::timing::sleep;
use leptos::prelude::*;
use leptos::task::spawn_local;

const SUCCESS_MS: u32 = 4000;
const LONG_DETAIL: usize = 140;
const MOST_SHOWN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Error,
    Success,
}

#[derive(Clone)]
pub struct Action {
    pub label: String,
    pub run: Callback<()>,
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub tone: Tone,
    pub title: String,
    pub detail: Option<String>,
    pub action: Option<Action>,
}

#[derive(Clone, Copy)]
pub struct Toasts {
    shown: RwSignal<Vec<Toast>>,
    next: RwSignal<u64>,
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            shown: RwSignal::new(Vec::new()),
            next: RwSignal::new(0),
        }
    }

    pub fn error(self, title: impl Into<String>, detail: impl Into<String>) {
        let detail = detail.into();
        self.push(
            Tone::Error,
            title.into(),
            Some(detail).filter(|d| !d.trim().is_empty()),
            None,
        );
    }

    pub fn success(self, title: impl Into<String>, action: Option<Action>) {
        let id = self.push(Tone::Success, title.into(), None, action);
        spawn_local(async move {
            sleep(SUCCESS_MS).await;
            self.dismiss(id);
        });
    }

    pub fn errors(self) -> Vec<String> {
        self.shown
            .get_untracked()
            .into_iter()
            .filter(|toast| toast.tone == Tone::Error)
            .map(|toast| match toast.detail {
                Some(detail) => format!("{}: {detail}", toast.title),
                None => toast.title,
            })
            .collect()
    }

    pub fn dismiss(self, id: u64) {
        self.shown.update(|all| all.retain(|toast| toast.id != id));
    }

    fn push(
        self,
        tone: Tone,
        title: String,
        detail: Option<String>,
        action: Option<Action>,
    ) -> u64 {
        let id = self.next.get_untracked() + 1;
        self.next.set(id);
        self.shown.update(|all| {
            all.retain(|toast| !(toast.title == title && toast.detail == detail));
            all.push(Toast {
                id,
                tone,
                title,
                detail,
                action,
            });
            let extra = all.len().saturating_sub(MOST_SHOWN);
            all.drain(..extra);
        });
        id
    }
}

#[component]
pub fn ToastStack(toasts: Toasts) -> impl IntoView {
    view! {
        <div class="ds-toasts" aria-live="polite">
            <ToastCards toasts />
        </div>
    }
}

#[component]
pub fn ToastCards(toasts: Toasts) -> impl IntoView {
    view! {
        <For
            each=move || toasts.shown.get()
            key=|toast| toast.id
            children=move |toast| view! { <ToastCard toasts toast /> }
        />
    }
}

pub fn preview() -> Toasts {
    let toasts = Toasts::new();
    toasts.error(
        "Couldn't remove playwright",
        "playwright isn't defined in this workspace's config files",
    );
    toasts.error(
        "Couldn't connect to playwright",
        "tool transport failed: connection closed: initialize response (server stderr: npm warn exec The following package was not found and will be installed: @executeautomation/playwright-mcp-server | env: node: No such file or directory)",
    );
    toasts.push(
        Tone::Success,
        "Screenshot saved".to_string(),
        None,
        Some(Action {
            label: "Show in Finder".to_string(),
            run: Callback::new(|_| {}),
        }),
    );
    toasts
}

#[component]
fn ToastCard(toasts: Toasts, toast: Toast) -> impl IntoView {
    let id = toast.id;
    let expanded = RwSignal::new(false);
    let long = toast
        .detail
        .as_ref()
        .is_some_and(|detail| detail.chars().count() > LONG_DETAIL);
    let copied = toast
        .detail
        .clone()
        .map(|detail| format!("{}: {detail}", toast.title))
        .unwrap_or_else(|| toast.title.clone());
    let dismiss = move |_| toasts.dismiss(id);
    match toast.tone {
        Tone::Error => view! {
            <div class="ds-toast error" role="alert">
                <AlertIcon />
                <div class="ds-toast-body">
                    <strong class="ds-toast-title">{toast.title.clone()}</strong>
                    {toast.detail.clone().map(|detail| view! {
                        <span class="ds-toast-detail" class:clamped=move || long && !expanded.get()>{detail}</span>
                    })}
                    <span class="ds-toast-actions">
                        {long.then(|| view! {
                            <button type="button" class="ds-toast-link strong" on:click=move |_| expanded.update(|open| *open = !*open)>
                                {move || if expanded.get() { "Show less" } else { "Show all" }}
                            </button>
                        })}
                        <button type="button" class="ds-toast-link" on:click=move |_| copy(&copied)>"Copy error"</button>
                    </span>
                </div>
                <button type="button" class="ds-toast-close" aria-label="Dismiss" on:click=dismiss>
                    <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M3 3l6 6M9 3l-6 6" /></svg>
                </button>
            </div>
        }
        .into_any(),
        Tone::Success => view! {
            <div class="ds-toast success" role="status">
                <svg class="ds-toast-icon" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="6.25" /><path d="M5.5 8.2l1.7 1.7 3.3-3.6" /></svg>
                <span class="ds-toast-text">{toast.title.clone()}</span>
                {toast.action.clone().map(|action| view! {
                    <button type="button" class="ds-button secondary" on:click=move |_| action.run.run(())>{action.label.clone()}</button>
                })}
            </div>
        }
        .into_any(),
    }
}

#[component]
fn AlertIcon() -> impl IntoView {
    view! {
        <svg class="ds-toast-icon" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><circle cx="8" cy="8" r="6.25" /><path d="M8 4.75v3.75M8 11.1v.15" /></svg>
    }
}

fn copy(text: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(text);
    }
}
