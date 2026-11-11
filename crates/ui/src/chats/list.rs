use super::{ago, ChatState};
use leptos::prelude::*;

#[component]
pub fn SessionList(
    state: ChatState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    let now = js_sys::Date::now();
    view! {
        <div class="sessions">
            <div class="sessions-head">
                <span>"Sessions"</span>
            </div>
            <div class="sessions-list">
                {move || {
                    let sessions = state.sessions.get();
                    if sessions.is_empty() {
                        return view! { <p class="sessions-empty">"No sessions yet."</p> }.into_any();
                    }
                    sessions
                        .into_iter()
                        .map(|session| {
                            let id = session.id.clone();
                            let draft = is_draft(&session.owner);
                            let selected = {
                                let id = id.clone();
                                move || state.selected.get().as_deref() == Some(id.as_str())
                            };
                            view! {
                                <button
                                    type="button"
                                    class="session-row"
                                    class:selected=selected
                                    title=session.title.clone()
                                    on:click=move |_| {
                                        if draft {
                                            state.selected.set(Some(id.clone()));
                                            start_draft.run(loon_dive_ipc::DraftStart { kind: None, name: None, session: Some(id.clone()), ..Default::default() });
                                        } else {
                                            state.open(id.clone());
                                        }
                                    }
                                >
                                    <span class="session-title">{session.title.clone()}</span>
                                    <span class="session-meta">
                                        {if draft {
                                            format!("draft · {} · {}", session.active, ago(now, session.updated_at))
                                        } else {
                                            format!("{} · {}", super::route(&session.owner, &session.active), ago(now, session.updated_at))
                                        }}
                                    </span>
                                </button>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
        </div>
    }
}

pub fn is_draft(owner: &str) -> bool {
    loon_dive_ipc::WORKBENCH_AGENTS.contains(&owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workbench_sessions_open_as_drafts() {
        assert!(is_draft("network_drafter"));
        assert!(is_draft("front_desk"));
        assert!(!is_draft("chat"));
        assert!(!is_draft("triage"));
    }
}
