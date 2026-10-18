use super::{ago, ChatState};
use leptos::prelude::*;

#[component]
pub fn ThreadList(
    state: ChatState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    let now = js_sys::Date::now();
    view! {
        <div class="threads">
            <div class="threads-head">
                <span>"Threads"</span>
            </div>
            <div class="threads-list">
                {move || {
                    let threads = state.threads.get();
                    if threads.is_empty() {
                        return view! { <p class="threads-empty">"No threads yet."</p> }.into_any();
                    }
                    threads
                        .into_iter()
                        .map(|thread| {
                            let id = thread.id.clone();
                            let draft = is_draft(&thread.owner);
                            let selected = {
                                let id = id.clone();
                                move || state.selected.get().as_deref() == Some(id.as_str())
                            };
                            view! {
                                <button
                                    type="button"
                                    class="thread-row"
                                    class:selected=selected
                                    title=thread.title.clone()
                                    on:click=move |_| {
                                        if draft {
                                            state.selected.set(Some(id.clone()));
                                            start_draft.run(loon_dive_ipc::DraftStart { kind: None, name: None, thread: Some(id.clone()), ..Default::default() });
                                        } else {
                                            state.open(id.clone());
                                        }
                                    }
                                >
                                    <span class="thread-title">{thread.title.clone()}</span>
                                    <span class="thread-meta">
                                        {if draft {
                                            format!("draft · {} · {}", thread.active, ago(now, thread.updated_at))
                                        } else {
                                            format!("{} · {}", super::route(&thread.owner, &thread.active), ago(now, thread.updated_at))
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
    fn workbench_threads_open_as_drafts() {
        assert!(is_draft("network_drafter"));
        assert!(is_draft("front_desk"));
        assert!(!is_draft("chat"));
        assert!(!is_draft("triage"));
    }
}
