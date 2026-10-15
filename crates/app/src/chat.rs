use graph_core::agent::doc::AgentSource;
use graph_core::{EntryBody, ThreadEntry};
use graph_llm::types::ChatMessage;
use graph_runtime::ops::thread::{ThreadDetail, ThreadSummary as RuntimeSummary};
use graph_runtime::runtime::Runtime;
use loon_dive_ipc::{AgentSummary, EntryView, ThreadSummary, ThreadView, ToolCallState};

pub fn summary(thread: &RuntimeSummary) -> ThreadSummary {
    ThreadSummary {
        id: thread.id.clone(),
        title: thread.title.clone(),
        message_count: thread.message_count,
        updated_at: thread.updated_at,
        owner: thread.owner.clone(),
        active: thread.active.clone(),
    }
}

pub fn view(detail: &ThreadDetail) -> ThreadView {
    ThreadView {
        summary: summary(&detail.summary),
        entries: entries(&detail.entries),
    }
}

pub fn entries(entries: &[ThreadEntry]) -> Vec<EntryView> {
    let mut views = Vec::new();
    for entry in entries {
        match &entry.body {
            EntryBody::Message { message } => push_message(&mut views, &entry.author, message),
            EntryBody::Handoff {
                from,
                to,
                message,
                via,
            } => views.push(EntryView::Handoff {
                from: from.clone(),
                to: to.clone(),
                message: message.clone(),
                back: via.as_deref() == Some("transfer_back"),
            }),
            EntryBody::SubagentRun {
                agent,
                caller,
                messages,
                final_,
                ..
            } => views.push(EntryView::Subagent {
                caller: caller.clone(),
                agent: agent.clone(),
                finished: *final_,
                steps: messages.len(),
            }),
        }
    }
    views
}

fn push_message(views: &mut Vec<EntryView>, author: &str, message: &ChatMessage) {
    match message {
        ChatMessage::User { content } => views.push(EntryView::User {
            text: content.clone(),
        }),
        ChatMessage::Assistant {
            content,
            tool_calls,
            ..
        } => {
            if let Some(text) = content.as_ref().filter(|text| !text.trim().is_empty()) {
                views.push(EntryView::Agent {
                    author: author.to_string(),
                    text: text.clone(),
                });
            }
            views.extend(tool_calls.iter().map(|call| EntryView::Tool {
                id: call.id.clone(),
                author: author.to_string(),
                name: call.name.clone(),
                state: ToolCallState::Pending,
            }));
        }
        ChatMessage::ToolResult {
            tool_call_id,
            is_error,
            ..
        } => {
            let pending = views
                .iter_mut()
                .rev()
                .find(|view| matches!(view, EntryView::Tool { id, .. } if id == tool_call_id));
            if let Some(EntryView::Tool { state, .. }) = pending {
                *state = if *is_error {
                    ToolCallState::Failed
                } else {
                    ToolCallState::Done
                };
            }
        }
    }
}

pub fn agents(runtime: &Runtime) -> Vec<AgentSummary> {
    let mut agents: Vec<AgentSummary> = runtime
        .agent_set()
        .iter()
        .map(|doc| AgentSummary {
            name: doc.name.clone(),
            description: doc.description.clone(),
            source: match &doc.source {
                AgentSource::Builtin => "Built-in".to_string(),
                AgentSource::File(path) => crate::workspace::abbreviate(path),
                AgentSource::Pack { source, .. } => format!("{} pack", source.name),
            },
        })
        .collect();
    agents.sort_by(|a, b| a.name.cmp(&b.name));
    agents
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph_llm::types::ToolCall;
    use serde_json::json;

    fn entry(seq: u64, author: &str, body: EntryBody) -> ThreadEntry {
        ThreadEntry {
            seq,
            at: 0,
            author: author.to_string(),
            body,
        }
    }

    fn message(message: ChatMessage) -> EntryBody {
        EntryBody::Message { message }
    }

    #[test]
    fn persisted_entries_become_messages_tool_calls_handoffs_and_subagent_runs() {
        let entries = vec![
            entry(
                1,
                "user",
                message(ChatMessage::User {
                    content: "Notes?".into(),
                }),
            ),
            entry(
                2,
                "triage",
                message(ChatMessage::Assistant {
                    content: Some("  ".into()),
                    tool_calls: vec![
                        ToolCall {
                            id: "c1".into(),
                            name: "github__tool__git_log".into(),
                            arguments: json!({}),
                        },
                        ToolCall {
                            id: "c2".into(),
                            name: "github__tool__gh_release".into(),
                            arguments: json!({}),
                        },
                    ],
                    thinking: Vec::new(),
                }),
            ),
            entry(
                3,
                "triage",
                message(ChatMessage::ToolResult {
                    tool_call_id: "c1".into(),
                    content: json!({}),
                    is_error: false,
                }),
            ),
            entry(
                4,
                "triage",
                message(ChatMessage::ToolResult {
                    tool_call_id: "c2".into(),
                    content: json!("boom"),
                    is_error: true,
                }),
            ),
            entry(
                5,
                "triage",
                EntryBody::Handoff {
                    from: "triage".into(),
                    to: "release_notes".into(),
                    message: "yours".into(),
                    via: None,
                },
            ),
            entry(
                6,
                "release_notes",
                EntryBody::SubagentRun {
                    agent: "reviewer".into(),
                    caller: "release_notes".into(),
                    input: json!({}),
                    messages: vec![ChatMessage::User {
                        content: "check".into(),
                    }],
                    output: json!("ok"),
                    final_: true,
                },
            ),
            entry(
                7,
                "release_notes",
                message(ChatMessage::Assistant {
                    content: Some("Done.".into()),
                    tool_calls: Vec::new(),
                    thinking: Vec::new(),
                }),
            ),
            entry(
                8,
                "release_notes",
                EntryBody::Handoff {
                    from: "release_notes".into(),
                    to: "triage".into(),
                    message: String::new(),
                    via: Some("transfer_back".into()),
                },
            ),
        ];
        let views = super::entries(&entries);
        assert_eq!(
            views[0],
            EntryView::User {
                text: "Notes?".into()
            }
        );
        assert!(
            matches!(&views[1], EntryView::Tool { name, state: ToolCallState::Done, .. } if name == "github__tool__git_log")
        );
        assert!(matches!(
            &views[2],
            EntryView::Tool {
                state: ToolCallState::Failed,
                ..
            }
        ));
        assert!(matches!(&views[3], EntryView::Handoff { back: false, .. }));
        assert!(matches!(
            &views[4],
            EntryView::Subagent {
                finished: true,
                steps: 1,
                ..
            }
        ));
        assert_eq!(
            views[5],
            EntryView::Agent {
                author: "release_notes".into(),
                text: "Done.".into()
            }
        );
        assert!(matches!(&views[6], EntryView::Handoff { back: true, .. }));
        assert_eq!(views.len(), 7, "blank assistant text is not shown");
    }
}
