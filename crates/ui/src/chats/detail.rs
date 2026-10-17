use super::ChatState;
use crate::ds::button::Button;
use crate::ds::icons::TypeIcon;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{AgentUsage, EntryView, ThreadView};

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
            EntryView::Agent { author, .. }
            | EntryView::Tool { author, .. }
            | EntryView::Model { author, .. } => add(author),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Started { handed_off: bool },
    Active,
    HandedOff,
    Subagent { runs: usize },
}

pub fn roles(view: &ThreadView) -> Vec<(String, Role)> {
    let handed_away = |name: &str| {
        view.entries
            .iter()
            .any(|entry| matches!(entry, EntryView::Handoff { from, .. } if from == name))
    };
    let runs = |name: &str| {
        view.entries
            .iter()
            .filter(|entry| matches!(entry, EntryView::Subagent { agent, .. } if agent == name))
            .count()
    };
    let speaks = |name: &str| {
        name == view.summary.owner
            || view.entries.iter().any(|entry| match entry {
                EntryView::Agent { author, .. } | EntryView::Tool { author, .. } => author == name,
                EntryView::Handoff { to, .. } => to == name,
                _ => false,
            })
    };
    participants(view)
        .into_iter()
        .map(|name| {
            let role = if name == view.summary.active && name != view.summary.owner {
                Role::Active
            } else if name == view.summary.owner {
                Role::Started {
                    handed_off: handed_away(&name),
                }
            } else if !speaks(&name) {
                Role::Subagent { runs: runs(&name) }
            } else {
                Role::HandedOff
            };
            (name, role)
        })
        .collect()
}

pub fn tokens(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => format!("{:.1}k", count as f64 / 1_000.0),
        _ => format!("{:.2}M", count as f64 / 1_000_000.0),
    }
}

pub fn dollars(cost: f64) -> String {
    if cost < 0.01 {
        "<$0.01".to_string()
    } else {
        format!("${cost:.2}")
    }
}

pub fn totals(rows: &[AgentUsage]) -> (u64, u64, u64, Option<f64>) {
    let cost = rows
        .iter()
        .map(|row| row.cost_usd)
        .try_fold(0.0, |sum, cost| cost.map(|cost| sum + cost));
    (
        rows.iter().map(|row| row.calls).sum(),
        rows.iter().map(|row| row.input_tokens).sum(),
        rows.iter().map(|row| row.output_tokens).sum(),
        cost,
    )
}

#[component]
fn ThreadUsage(rows: Vec<AgentUsage>) -> impl IntoView {
    let (calls, input, output, cost) = totals(&rows);
    let several = rows.len() > 1;
    view! {
        <section class="detail-panel thread-usage" aria-labelledby="thread-usage-title">
            <h2 id="thread-usage-title">"Usage"</h2>
            {if rows.is_empty() {
                view! { <p class="hint">"No usage recorded yet. graph records it for turns from this version on."</p> }.into_any()
            } else {
                view! {
                    <dl class="usage-facts">
                        <dt>"Model calls"</dt><dd>{calls}</dd>
                        <dt>"Tokens in / out"</dt><dd>{format!("{} / {}", tokens(input), tokens(output))}</dd>
                        <dt>"Cost"</dt><dd>{cost.map(dollars).unwrap_or_else(|| "not priced".to_string())}</dd>
                    </dl>
                    {several.then(|| view! {
                        <ul class="usage-agents">
                            {rows.into_iter().map(|row| view! {
                                <li>
                                    <span class="usage-agent">{row.agent}</span>
                                    <span>{format!("{} {} \u{b7} {} / {}", row.calls, if row.calls == 1 { "call" } else { "calls" }, tokens(row.input_tokens), tokens(row.output_tokens))}</span>
                                </li>
                            }).collect_view()}
                        </ul>
                    })}
                }
                .into_any()
            }}
        </section>
    }
}

#[component]
pub fn ChatDetail(state: ChatState, open_agent: Callback<String>) -> impl IntoView {
    view! {
        {move || state.view.get().map(|view| {
            let id = view.summary.id.clone();
            let reveal = id.clone();
            let rows = roles(&view);
            view! {
                <section class="detail-panel thread-agents" aria-labelledby="thread-agents-title">
                    <h2 id="thread-agents-title">"Agents in this thread"</h2>
                    <ul class="agent-rows">
                        {rows.into_iter().map(|(name, role)| {
                            let class = match role {
                                Role::Active => "agent-row active",
                                Role::Subagent { .. } => "agent-row subagent",
                                _ => "agent-row",
                            };
                            let open = name.clone();
                            let title = name.clone();
                            let status = match role {
                                Role::Started { handed_off: true } => view! { <span class="agent-row-status">"started \u{b7} handed off"</span> }.into_any(),
                                Role::Started { handed_off: false } => view! { <span class="agent-row-status">"started"</span> }.into_any(),
                                Role::HandedOff => view! { <span class="agent-row-status">"handed off"</span> }.into_any(),
                                Role::Subagent { runs } => view! {
                                    <span class="agent-row-status">{format!("subagent \u{b7} {runs} {}", if runs == 1 { "run" } else { "runs" })}</span>
                                }
                                .into_any(),
                                Role::Active => view! { <StatusLabel status=Status::Running text="active" /> }.into_any(),
                            };
                            view! {
                                <li class=class>
                                    <TypeIcon kind=Kind::Agent size=15 />
                                    <button type="button" class="agent-row-name" title=title on:click=move |_| open_agent.run(open.clone())>{name}</button>
                                    {status}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                </section>
                <ThreadUsage rows=view.usage.clone() />
                <section class="detail-panel thread-storage">
                    <p class="hint">
                        "Stored as entries.jsonl in the data directory, so "
                        <code>{format!("graph chat --thread {id}")}</code>
                        " resumes it too."
                    </p>
                    <Button on_click=Callback::new(move |_| {
                        let id = reveal.clone();
                        spawn_local(async move {
                            let _ = ipc::reveal_thread(&id).await;
                        });
                    })>"Reveal in Finder"</Button>
                </section>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_counts_and_costs_read_compactly() {
        assert_eq!(tokens(950), "950");
        assert_eq!(tokens(12_400), "12.4k");
        assert_eq!(tokens(3_250_000), "3.25M");
        assert_eq!(dollars(0.004), "<$0.01");
        assert_eq!(dollars(1.5), "$1.50");
    }

    #[test]
    fn a_thread_costs_something_only_when_every_agent_is_priced() {
        let row = |agent: &str, cost: Option<f64>| AgentUsage {
            agent: agent.into(),
            calls: 2,
            input_tokens: 100,
            output_tokens: 10,
            cost_usd: cost,
        };
        assert_eq!(
            totals(&[row("a", Some(1.0)), row("b", Some(0.5))]),
            (4, 200, 20, Some(1.5))
        );
        assert_eq!(totals(&[row("a", Some(1.0)), row("b", None)]).3, None);
    }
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
            usage: Vec::new(),
            entries: vec![
                EntryView::User {
                    text: "hi".into(),
                    at: None,
                },
                EntryView::Tool {
                    id: "c".into(),
                    author: "triage".into(),
                    name: "x".into(),
                    state: ToolCallState::Done,
                    summary: String::new(),
                    ms: None,
                    card: None,
                    nested: Vec::new(),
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
                    node: None,
                    tools: Vec::new(),
                    status: None,
                    summary: None,
                    is_error: false,
                    seconds: None,
                },
            ],
        };
        assert_eq!(
            participants(&view),
            vec!["triage", "release_notes", "reviewer"]
        );
        assert_eq!(
            roles(&view),
            vec![
                ("triage".to_string(), Role::Started { handed_off: true }),
                ("release_notes".to_string(), Role::Active),
                ("reviewer".to_string(), Role::Subagent { runs: 1 }),
            ]
        );
    }
}
