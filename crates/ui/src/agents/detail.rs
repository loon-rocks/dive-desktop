use super::AgentsState;
use crate::chats::ChatState;
use crate::ds::chip::Chip;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, ThreadSummary};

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

pub fn agents_reaching(name: &str, agents: &[AgentInfo]) -> Vec<String> {
    let call = format!("agent__{name}");
    agents
        .iter()
        .filter(|agent| {
            agent.name != name
                && (agent.handoffs.iter().any(|h| h == name)
                    || agent.subagents.iter().any(|s| s == name)
                    || agent.tools.contains(&call))
        })
        .map(|agent| agent.name.clone())
        .collect()
}

pub fn plans_calling(name: &str, plans: &[loon_dive_ipc::PlanItem]) -> Vec<String> {
    let call = format!("agent__{name}");
    plans
        .iter()
        .filter(|plan| plan.step_items.iter().any(|step| step.tool == call))
        .map(|plan| plan.identifier.clone())
        .collect()
}

#[component]
pub fn AgentDetail(
    state: AgentsState,
    plans: crate::plans::PlansState,
    chats: ChatState,
    open_thread: Callback<String>,
) -> impl IntoView {
    view! {
        {move || state.current().map(|agent| {
            let threads = threads_with(&agent.name, &chats.threads.get());
            let reaching = agents_reaching(&agent.name, &state.agents.get());
            let callers = plans_calling(&agent.name, &plans.browse.get().plans);
            view! {
                <section class="detail-panel agent-detail" aria-label="Agent usage">
                    <div class="step-detail-head">
                        <span class="detail-sub">"Used by"</span>
                        <h2 class="detail-title">{agent.name.clone()}</h2>
                    </div>
                    <dl class="detail-facts">
                        <dt>"agents"</dt>
                        <dd class="chips">{chips(&reaching, Kind::Agent)}</dd>
                        <dt>"plans"</dt>
                        <dd class="chips">{chips(&callers, Kind::Plan)}</dd>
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

fn chips(names: &[String], kind: Kind) -> AnyView {
    if names.is_empty() {
        return view! { <span class="muted">"none"</span> }.into_any();
    }
    names
        .iter()
        .map(|name| view! { <Chip kind name=name.clone() /> })
        .collect_view()
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::Origin;

    #[test]
    fn agents_reach_an_agent_by_handoff_subagent_or_tool() {
        let agent = |name: &str, handoffs: &[&str], subagents: &[&str], tools: &[&str]| AgentInfo {
            name: name.into(),
            description: String::new(),
            model: "chat".into(),
            tools: tools.iter().map(|s| s.to_string()).collect(),
            subagents: subagents.iter().map(|s| s.to_string()).collect(),
            handoffs: handoffs.iter().map(|s| s.to_string()).collect(),
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        };
        let agents = vec![
            agent("triage", &["release_notes"], &[], &[]),
            agent("lead", &[], &["release_notes"], &[]),
            agent("planner", &[], &[], &["agent__release_notes"]),
            agent("chat", &[], &[], &[]),
            agent("release_notes", &["release_notes"], &[], &[]),
        ];
        assert_eq!(
            agents_reaching("release_notes", &agents),
            ["triage", "lead", "planner"]
        );
    }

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
