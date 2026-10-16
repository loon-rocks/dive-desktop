use graph_config::ModelPrice;
use graph_core::agent::doc::AgentSource;
use graph_core::{EntryBody, ThreadEntry};
use graph_llm::types::ChatMessage;
use graph_runtime::ops::thread::{ThreadDetail, ThreadSummary as RuntimeSummary};
use graph_runtime::runtime::Runtime;
use loon_dive_ipc::{
    AgentSummary, AgentUsage, EntryView, ThreadSummary, ThreadView, ToolCallState,
};
use std::collections::BTreeMap;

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

pub fn roles(runtime: &Runtime) -> BTreeMap<String, String> {
    runtime
        .agent_set()
        .iter()
        .map(|doc| (doc.name.clone(), doc.model.clone()))
        .collect()
}

pub fn decision_roles(runtime: &Runtime) -> Vec<String> {
    let config = &runtime.config;
    roles(runtime)
        .into_values()
        .filter(|role| {
            config
                .models
                .resolve(role)
                .and_then(|choice| config.providers.get(&choice.provider))
                .is_some_and(|provider| {
                    provider.kind.model_kind() == graph_config::ModelKind::Decision
                })
        })
        .collect()
}

pub fn view(
    detail: &ThreadDetail,
    prices: &BTreeMap<String, ModelPrice>,
    roles: &BTreeMap<String, String>,
    decisions: &[String],
) -> ThreadView {
    let mut entries = entries(&detail.entries, prices, roles);
    for entry in &mut entries {
        if let EntryView::Model {
            role: Some(role),
            decision,
            ..
        } = entry
        {
            *decision = decisions.contains(role);
        }
    }
    ThreadView {
        summary: summary(&detail.summary),
        entries,
        usage: usage(&detail.entries, prices),
    }
}

fn cost(price: &ModelPrice, usage: &graph_core::EntryUsage) -> f64 {
    let per_million = |tokens: u64, rate: f64| (tokens as f64) * rate / 1_000_000.0;
    per_million(usage.input_tokens, price.input)
        + per_million(usage.output_tokens, price.output)
        + per_million(usage.cache_creation_input_tokens, price.cache_write_rate())
        + per_million(usage.cache_read_input_tokens, price.cache_read_rate())
}

pub fn usage(entries: &[ThreadEntry], prices: &BTreeMap<String, ModelPrice>) -> Vec<AgentUsage> {
    let mut rows: Vec<(AgentUsage, bool)> = Vec::new();
    for entry in entries {
        let Some(used) = &entry.usage else {
            continue;
        };
        let index = match rows.iter().position(|(row, _)| row.agent == entry.author) {
            Some(index) => index,
            None => {
                rows.push((
                    AgentUsage {
                        agent: entry.author.clone(),
                        calls: 0,
                        input_tokens: 0,
                        output_tokens: 0,
                        cost_usd: None,
                    },
                    true,
                ));
                rows.len() - 1
            }
        };
        let (row, all_priced) = &mut rows[index];
        row.calls += 1;
        row.input_tokens +=
            used.input_tokens + used.cache_creation_input_tokens + used.cache_read_input_tokens;
        row.output_tokens += used.output_tokens;
        match prices.get(&used.model) {
            Some(price) if *all_priced => {
                row.cost_usd = Some(row.cost_usd.unwrap_or(0.0) + cost(price, used));
            }
            _ => {
                *all_priced = false;
                row.cost_usd = None;
            }
        }
    }
    rows.into_iter().map(|(row, _)| row).collect()
}

pub fn entries(
    entries: &[ThreadEntry],
    prices: &BTreeMap<String, ModelPrice>,
    roles: &BTreeMap<String, String>,
) -> Vec<EntryView> {
    let mut views = Vec::new();
    for entry in entries {
        match &entry.body {
            EntryBody::Message { message } => {
                if let (Some(used), ChatMessage::Assistant { .. }) = (&entry.usage, message) {
                    views.push(EntryView::Model {
                        author: entry.author.clone(),
                        role: roles.get(&entry.author).cloned(),
                        decision: false,
                        model: used.model.clone(),
                        input_tokens: used.input_tokens
                            + used.cache_creation_input_tokens
                            + used.cache_read_input_tokens,
                        output_tokens: used.output_tokens,
                        ms: entry.ms,
                        cost_micros: prices
                            .get(&used.model)
                            .map(|price| (cost(price, used) * 1_000_000.0).round() as u64),
                        at: Some(entry.at),
                    });
                }
                push_message(&mut views, &entry.author, message, entry.ms, entry.at)
            }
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

const SUMMARY_VALUE: usize = 40;
const SUMMARY_TOTAL: usize = 90;

fn clip(text: &str, limit: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let cut: String = flat.chars().take(limit.saturating_sub(1)).collect();
    format!("{cut}\u{2026}")
}

pub fn summarize(arguments: &serde_json::Value) -> String {
    let Some(fields) = arguments.as_object() else {
        return String::new();
    };
    let parts: Vec<String> = fields
        .iter()
        .filter_map(|(key, value)| {
            let shown = match value {
                serde_json::Value::String(text) if !text.trim().is_empty() => text.clone(),
                serde_json::Value::Number(number) => number.to_string(),
                serde_json::Value::Bool(flag) => flag.to_string(),
                _ => return None,
            };
            Some(format!("{key} {}", clip(&shown, SUMMARY_VALUE)))
        })
        .collect();
    clip(&parts.join(" \u{b7} "), SUMMARY_TOTAL)
}

fn push_message(
    views: &mut Vec<EntryView>,
    author: &str,
    message: &ChatMessage,
    took: Option<u64>,
    at: i64,
) {
    match message {
        ChatMessage::User { content } => views.push(EntryView::User {
            text: content.clone(),
            at: Some(at),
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
                summary: summarize(&call.arguments),
                ms: None,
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
            if let Some(EntryView::Tool { state, ms, .. }) = pending {
                *state = if *is_error {
                    ToolCallState::Failed
                } else {
                    ToolCallState::Done
                };
                *ms = took;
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

pub fn is_openable_link(url: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

pub fn thread_folder(data_dir: &std::path::Path, id: &str) -> Result<std::path::PathBuf, String> {
    let plain = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !plain {
        return Err(format!("{id:?} isn't a thread id"));
    }
    let folder = data_dir.join("threads").join(id);
    if !folder.is_dir() {
        return Err(format!("{} doesn't exist", folder.display()));
    }
    Ok(folder)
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
            ms: None,
            usage: None,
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
        let views = super::entries(&entries, &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(
            views[0],
            EntryView::User {
                text: "Notes?".into(),
                at: Some(0),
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

    #[test]
    fn only_web_and_mail_links_open() {
        assert!(is_openable_link("https://steamdb.info/app/690790"));
        assert!(is_openable_link("mailto:me@example.com"));
        assert!(!is_openable_link("file:///etc/passwd"));
        assert!(!is_openable_link("javascript:alert(1)"));
        assert!(!is_openable_link("/relative"));
    }

    #[test]
    fn a_thread_folder_must_be_a_plain_id_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("threads/abc123")).unwrap();
        assert!(thread_folder(dir.path(), "abc123").is_ok());
        assert!(thread_folder(dir.path(), "../abc123").is_err());
        assert!(thread_folder(dir.path(), "missing").is_err());
    }

    #[test]
    fn tool_arguments_become_a_short_summary_of_their_plain_values() {
        let summary = super::summarize(&serde_json::json!({
            "base": "v0.15.0",
            "head": "HEAD",
            "limit": 20,
            "filters": {"skip": true}
        }));
        assert_eq!(summary, "base v0.15.0 \u{b7} head HEAD \u{b7} limit 20");
        let long = super::summarize(&serde_json::json!({"query": "x".repeat(200)}));
        assert!(long.chars().count() <= 90, "{long}");
        assert!(long.ends_with('\u{2026}'), "{long}");
        assert_eq!(super::summarize(&serde_json::json!("plain")), "");
    }

    #[test]
    fn usage_totals_each_agent_s_model_calls_and_prices_only_when_every_model_is_priced() {
        let used = |author: &str, model: &str, input: u64, output: u64| {
            let mut entry = entry(
                0,
                author,
                message(ChatMessage::Assistant {
                    content: Some("x".into()),
                    tool_calls: Vec::new(),
                    thinking: Vec::new(),
                }),
            );
            entry.usage = Some(graph_core::EntryUsage {
                model: model.into(),
                input_tokens: input,
                output_tokens: output,
                cache_creation_input_tokens: 0,
                cache_read_input_tokens: 0,
            });
            entry
        };
        let entries = vec![
            used("triage", "priced", 1_000_000, 0),
            used("triage", "priced", 0, 1_000_000),
            used("release_notes", "unpriced", 10, 5),
        ];
        let prices = std::collections::BTreeMap::from([(
            "priced".to_string(),
            graph_config::ModelPrice {
                input: 3.0,
                output: 15.0,
                cache_write: None,
                cache_read: None,
            },
        )]);
        let rows = super::usage(&entries, &prices);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].agent.as_str(), rows[0].calls), ("triage", 2));
        assert_eq!(rows[0].cost_usd, Some(18.0));
        assert_eq!((rows[1].input_tokens, rows[1].output_tokens), (10, 5));
        assert_eq!(rows[1].cost_usd, None);
    }

    #[test]
    fn a_tool_result_s_duration_lands_on_its_call() {
        let mut result = entry(
            1,
            "triage",
            message(ChatMessage::ToolResult {
                tool_call_id: "c1".into(),
                content: json!({}),
                is_error: false,
            }),
        );
        result.ms = Some(1400);
        let views = super::entries(
            &[
                entry(
                    0,
                    "triage",
                    message(ChatMessage::Assistant {
                        content: None,
                        tool_calls: vec![graph_llm::types::ToolCall {
                            id: "c1".into(),
                            name: "t".into(),
                            arguments: json!({}),
                        }],
                        thinking: Vec::new(),
                    }),
                ),
                result,
            ],
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(matches!(&views[0], EntryView::Tool { ms: Some(1400), .. }));
    }

    #[test]
    fn a_model_response_with_usage_comes_before_what_it_said_with_its_time_and_price() {
        let mut said = entry(
            0,
            "researcher",
            message(ChatMessage::Assistant {
                content: Some("Hi.".into()),
                tool_calls: Vec::new(),
                thinking: Vec::new(),
            }),
        );
        said.at = 5_000;
        said.ms = Some(1400);
        said.usage = Some(graph_core::EntryUsage {
            model: "haiku".into(),
            input_tokens: 2000,
            output_tokens: 100,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 1000,
        });
        let prices = BTreeMap::from([(
            "haiku".to_string(),
            ModelPrice {
                input: 1.0,
                output: 5.0,
                cache_write: None,
                cache_read: Some(0.0),
            },
        )]);
        let views = super::entries(
            &[said],
            &prices,
            &BTreeMap::from([("researcher".to_string(), "chat".to_string())]),
        );
        assert_eq!(
            views[0],
            EntryView::Model {
                author: "researcher".into(),
                role: Some("chat".into()),
                decision: false,
                model: "haiku".into(),
                input_tokens: 3000,
                output_tokens: 100,
                ms: Some(1400),
                cost_micros: Some(2500),
                at: Some(5_000),
            }
        );
        assert!(matches!(&views[1], EntryView::Agent { text, .. } if text == "Hi."));
        assert!(matches!(
            super::entries(
                std::slice::from_ref(&entry(
                    0,
                    "a",
                    message(ChatMessage::User {
                        content: "x".into()
                    })
                )),
                &prices,
                &BTreeMap::new()
            )[0],
            EntryView::User { at: Some(0), .. }
        ));
    }
}
