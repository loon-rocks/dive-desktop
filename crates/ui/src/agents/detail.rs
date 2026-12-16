use super::AgentsState;
use crate::chats::ChatState;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::SessionSummary;

pub fn kind_of(tool: &str) -> Kind {
    if tool.starts_with("plan__") {
        Kind::Plan
    } else if tool.starts_with("agent__") {
        Kind::Agent
    } else {
        Kind::Tool
    }
}

pub fn sessions_with(name: &str, sessions: &[SessionSummary]) -> Vec<SessionSummary> {
    sessions
        .iter()
        .filter(|session| session.owner == name || session.active == name)
        .cloned()
        .collect()
}

#[component]
pub fn AgentDetail(
    state: AgentsState,
    chats: ChatState,
    open_session: Callback<String>,
) -> impl IntoView {
    view! {
        {move || state.current().map(|agent| {
            let sessions = sessions_with(&agent.name, &chats.sessions.get());
            view! {
                <section class="detail-panel agent-detail" aria-label="Agent sessions">
                    <div class="step-detail-head">
                        <span class="detail-sub">"Sessions"</span>
                        <h2 class="detail-title">{agent.name.clone()}</h2>
                    </div>
                    <dl class="detail-facts">
                        <dt>"sessions"</dt>
                        <dd class="session-links">
                            {if sessions.is_empty() {
                                view! { <span class="muted">"none"</span> }.into_any()
                            } else {
                                sessions.into_iter().map(|session| {
                                    let id = session.id.clone();
                                    view! {
                                        <button type="button" class="link-button" on:click=move |_| open_session.run(id.clone())>{session.title.clone()}</button>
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
    fn an_agent_s_sessions_are_the_ones_it_started_or_holds() {
        let session = |id: &str, owner: &str, active: &str| SessionSummary {
            id: id.into(),
            title: id.into(),
            message_count: 1,
            updated_at: 0,
            owner: owner.into(),
            active: active.into(),
            ..SessionSummary::default()
        };
        let sessions = vec![
            session("a", "triage", "release_notes"),
            session("b", "chat", "chat"),
            session("c", "release_notes", "release_notes"),
        ];
        let ids: Vec<String> = sessions_with("release_notes", &sessions)
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, ["a", "c"]);
    }
}
