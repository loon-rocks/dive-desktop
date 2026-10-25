use super::AgentsState;
use crate::chats::ChatState;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::ThreadSummary;

pub fn kind_of(tool: &str) -> Kind {
    if tool.starts_with("plan__") {
        Kind::Plan
    } else if tool.starts_with("agent__") {
        Kind::Agent
    } else {
        Kind::Tool
    }
}

pub fn threads_with(name: &str, threads: &[ThreadSummary]) -> Vec<ThreadSummary> {
    threads
        .iter()
        .filter(|thread| thread.owner == name || thread.active == name)
        .cloned()
        .collect()
}

#[component]
pub fn AgentDetail(
    state: AgentsState,
    chats: ChatState,
    open_thread: Callback<String>,
) -> impl IntoView {
    view! {
        {move || state.current().map(|agent| {
            let threads = threads_with(&agent.name, &chats.threads.get());
            view! {
                <section class="detail-panel agent-detail" aria-label="Agent threads">
                    <div class="step-detail-head">
                        <span class="detail-sub">"Threads"</span>
                        <h2 class="detail-title">{agent.name.clone()}</h2>
                    </div>
                    <dl class="detail-facts">
                        <dt>"threads"</dt>
                        <dd class="thread-links">
                            {if threads.is_empty() {
                                view! { <span class="muted">"none"</span> }.into_any()
                            } else {
                                threads.into_iter().map(|thread| {
                                    let id = thread.id.clone();
                                    view! {
                                        <button type="button" class="link-button" on:click=move |_| open_thread.run(id.clone())>{thread.title.clone()}</button>
                                    }
                                }).collect_view().into_any()
                            }}
                        </dd>
                    </dl>
                </section>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_pick_their_chip_kind() {
        assert_eq!(kind_of("plan__unreleased_changes"), Kind::Plan);
        assert_eq!(kind_of("agent__reviewer"), Kind::Agent);
        assert_eq!(kind_of("github__tool__git_log"), Kind::Tool);
    }

    #[test]
    fn an_agent_s_threads_are_the_ones_it_started_or_holds() {
        let thread = |id: &str, owner: &str, active: &str| ThreadSummary {
            id: id.into(),
            title: id.into(),
            message_count: 1,
            updated_at: 0,
            owner: owner.into(),
            active: active.into(),
        };
        let threads = vec![
            thread("a", "triage", "release_notes"),
            thread("b", "chat", "chat"),
            thread("c", "release_notes", "release_notes"),
        ];
        let ids: Vec<String> = threads_with("release_notes", &threads)
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, ["a", "c"]);
    }
}
