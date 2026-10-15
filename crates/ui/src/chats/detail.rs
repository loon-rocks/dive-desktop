use super::ChatState;
use crate::ds::chip::Chip;
use crate::ds::Kind;
use crate::shell::activity::ActivityPanel;
use leptos::prelude::*;
use loon_dive_ipc::{EntryView, ThreadView};

pub fn participants(view: &ThreadView) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !name.is_empty() && name != "user" && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    add(&view.summary.owner);
    for entry in &view.entries {
        match entry {
            EntryView::Agent { author, .. } | EntryView::Tool { author, .. } => add(author),
            EntryView::Handoff { from, to, .. } => {
                add(from);
                add(to);
            }
            EntryView::Subagent { caller, agent, .. } => {
                add(caller);
                add(agent);
            }
            EntryView::User { .. } => {}
        }
    }
    names
}

#[component]
pub fn ChatDetail(state: ChatState) -> impl IntoView {
    view! {
        {move || state.view.get().map(|view| {
            let agents = participants(&view);
            view! {
                <section class="detail-panel" aria-label="Thread details">
                    <h2>"Thread"</h2>
                    <dl class="facts">
                        <dt>"owner"</dt>
                        <dd><Chip kind=Kind::Agent name=view.summary.owner.clone() /></dd>
                        <dt>"active"</dt>
                        <dd><Chip kind=Kind::Agent name=view.summary.active.clone() /></dd>
                        <dt>"agents"</dt>
                        <dd class="chips">{agents.into_iter().map(|name| view! { <Chip kind=Kind::Agent name /> }).collect_view()}</dd>
                        <dt>"messages"</dt>
                        <dd>{view.summary.message_count}</dd>
                        <dt>"id"</dt>
                        <dd><code>{view.summary.id.clone()}</code></dd>
                    </dl>
                    <p class="hint">"Continue it in a terminal with "<code>{format!("graph chat --thread {}", view.summary.id)}</code></p>
                </section>
            }
        })}
        {cfg!(debug_assertions).then(|| view! { <ActivityPanel /> })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::{ThreadSummary, ToolCallState};

    #[test]
    fn participants_come_from_authors_handoffs_and_subagents_in_order() {
        let view = ThreadView {
            summary: ThreadSummary {
                id: "t".into(),
                title: "t".into(),
                message_count: 3,
                updated_at: 0,
                owner: "triage".into(),
                active: "release_notes".into(),
            },
            entries: vec![
                EntryView::User { text: "hi".into() },
                EntryView::Tool {
                    id: "c".into(),
                    author: "triage".into(),
                    name: "x".into(),
                    state: ToolCallState::Done,
                },
                EntryView::Handoff {
                    from: "triage".into(),
                    to: "release_notes".into(),
                    message: String::new(),
                    back: false,
                },
                EntryView::Subagent {
                    caller: "release_notes".into(),
                    agent: "reviewer".into(),
                    finished: true,
                    steps: 1,
                },
            ],
        };
        assert_eq!(
            participants(&view),
            vec!["triage", "release_notes", "reviewer"]
        );
    }
}
