use super::AgentsState;
use crate::chats::ChatState;
use crate::ds::chip::Chip;
use crate::ds::identity::TypeTile;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, Origin, ThreadSummary};

pub fn kind_of(tool: &str) -> Kind {
    if tool.starts_with("plan__") {
        Kind::Plan
    } else if tool.starts_with("agent__") {
        Kind::Agent
    } else {
        Kind::Tool
    }
}

pub fn origin_label(agent: &AgentInfo) -> String {
    match agent.origin {
        Origin::User => "Agent \u{b7} User".to_string(),
        Origin::Pack => format!("Agent \u{b7} {}", agent.source),
        Origin::Builtin => "Agent \u{b7} Built-in".to_string(),
    }
}

pub fn threads_with(name: &str, threads: &[ThreadSummary]) -> Vec<ThreadSummary> {
    threads
        .iter()
        .filter(|thread| thread.owner == name || thread.active == name)
        .cloned()
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Overview,
    Yaml,
}

#[component]
pub fn AgentDetail(
    state: AgentsState,
    chats: ChatState,
    open_thread: Callback<String>,
) -> impl IntoView {
    let tab = RwSignal::new(View::Overview);
    view! {
        {move || state.current().map(|agent| {
            let threads = threads_with(&agent.name, &chats.threads.get());
            view! {
                <section class="detail-panel agent-detail" aria-label="Agent detail">
                    <div class="detail-head">
                        <TypeTile kind=Kind::Agent size=40 />
                        <span class="detail-head-text">
                            <h2 class="detail-title" title=agent.name.clone()>{agent.name.clone()}</h2>
                            <span class="detail-sub">{origin_label(&agent)}</span>
                        </span>
                        <div class="segmented" role="tablist" aria-label="Detail view">
                            <button type="button" role="tab" aria-selected=move || (tab.get() == View::Overview).to_string() on:click=move |_| tab.set(View::Overview)>"Overview"</button>
                            <button type="button" role="tab" aria-selected=move || (tab.get() == View::Yaml).to_string() on:click=move |_| tab.set(View::Yaml)>"YAML"</button>
                        </div>
                    </div>
                    {move || match tab.get() {
                        View::Yaml => view! { <Yaml text=agent.yaml.clone() /> }.into_any(),
                        View::Overview => {
                            let agent = agent.clone();
                            let threads = threads.clone();
                            view! {
                                {(!agent.description.is_empty()).then(|| view! { <p class="detail-description">{agent.description.clone()}</p> })}
                                <dl class="detail-facts">
                                    {agent.path.clone().map(|_| view! {
                                        <dt>"file"</dt>
                                        <dd class="mono" title=agent.path.clone().unwrap_or_default()>{agent.source.clone()}</dd>
                                    })}
                                    <dt>"model"</dt>
                                    <dd class="mono">{agent.model.clone()}</dd>
                                    <dt>"tools"</dt>
                                    <dd class="chips">
                                        {if agent.tools.is_empty() {
                                            view! { <span class="muted">"none"</span> }.into_any()
                                        } else {
                                            agent.tools.iter().map(|tool| view! { <Chip kind=kind_of(tool) name=tool.clone() /> }).collect_view().into_any()
                                        }}
                                    </dd>
                                    <dt>"handoffs"</dt>
                                    <dd class="chips">{chips(&agent.handoffs)}</dd>
                                    <dt>"subagents"</dt>
                                    <dd class="chips">{chips(&agent.subagents)}</dd>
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
                                {(!agent.system_prompt.trim().is_empty()).then(|| view! {
                                    <section class="detail-block">
                                        <h3>"System prompt"</h3>
                                        <pre class="prompt">{agent.system_prompt.trim_end().to_string()}</pre>
                                    </section>
                                })}
                            }
                            .into_any()
                        }
                    }}
                </section>
            }
        })}
    }
}

fn chips(names: &[String]) -> AnyView {
    if names.is_empty() {
        return view! { <span class="muted">"none"</span> }.into_any();
    }
    names
        .iter()
        .map(|name| view! { <Chip kind=Kind::Agent name=name.clone() /> })
        .collect_view()
        .into_any()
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
