use super::AgentsState;
use crate::ds::group::{origin_key, GroupHead};
use crate::ds::icons::OfficialBadge;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, DraftKind, DraftStart, Origin};

pub fn matches(agent: &AgentInfo, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || agent.name.to_lowercase().contains(&filter)
        || agent.description.to_lowercase().contains(&filter)
}

pub fn group_label(origin: Origin, agents: &[AgentInfo]) -> String {
    match origin {
        Origin::User => {
            let folder = agents
                .iter()
                .find(|agent| agent.origin == Origin::User)
                .and_then(|agent| {
                    agent
                        .source
                        .rsplit_once('/')
                        .map(|(dir, _)| dir.to_string())
                });
            match folder {
                Some(folder) => format!("User \u{b7} {folder}"),
                None => "User".to_string(),
            }
        }
        Origin::Pack => "Packs".to_string(),
        Origin::Builtin => "Built-in".to_string(),
    }
}

#[component]
pub fn AgentList(state: AgentsState, start_draft: Callback<DraftStart>) -> impl IntoView {
    let filter = RwSignal::new(String::new());
    view! {
        <div class="side-section">
            <div class="side-head">
                <label for="agent-filter">"Agents"</label>
                <span class="ds-spacer"></span>
                <button
                    type="button"
                    class="icon-button"
                    aria-label="Draft a new agent"
                    title="Draft a new agent"
                    on:click=move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Agent), name: None, thread: None })
                >
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
            </div>
            <input
                id="agent-filter"
                class="side-filter"
                type="search"
                placeholder="Filter agents"
                prop:value=move || filter.get()
                on:input=move |event| filter.set(event_target_value(&event))
            />
            <div class="side-list">
                {[Origin::User, Origin::Pack, Origin::Builtin]
                    .into_iter()
                    .map(|origin| {
                        let key = origin_key(origin);
                        let open = move || !filter.get().trim().is_empty() || !state.groups.collapsed(key);
                        let members = move || {
                            let text = filter.get();
                            let open = open();
                            let selected = state.selected.get();
                            state
                                .agents
                                .get()
                                .into_iter()
                                .filter(|agent| agent.origin == origin && matches(agent, &text))
                                .filter(|agent| open || selected.as_deref() == Some(agent.name.as_str()))
                                .collect::<Vec<_>>()
                        };
                        view! {
                            <Show when=move || {
                                let text = filter.get();
                                state.agents.get().iter().any(|agent| agent.origin == origin && matches(agent, &text))
                            }>
                                <GroupHead
                                    groups=state.groups
                                    key
                                    label=Signal::derive(move || group_label(origin, &state.agents.get()))
                                    open=Signal::derive(open)
                                />
                                {move || members()
                                    .into_iter()
                                    .map(|agent| {
                                        let name = agent.name.clone();
                                        let selected = {
                                            let name = name.clone();
                                            move || state.selected.get().as_deref() == Some(name.as_str())
                                        };
                                        let current = selected.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class="side-row kind-agent"
                                                class:builtin=origin == Origin::Builtin
                                                class:selected=selected
                                                aria-current=move || current().then_some("true")
                                                title=agent.description.clone()
                                                on:click=move |_| state.selected.set(Some(name.clone()))
                                            >
                                                <span class="side-name">{agent.name.clone()}</span>
                                                {agent.official.then(|| view! { <OfficialBadge /> })}
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </Show>
                        }
                    })
                    .collect_view()}
                <Show when=move || {
                    let text = filter.get();
                    !text.trim().is_empty() && !state.agents.get().iter().any(|agent| matches(agent, &text))
                }>
                    <p class="threads-empty">"No agents match."</p>
                </Show>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str, origin: Origin, source: &str) -> AgentInfo {
        AgentInfo {
            name: name.into(),
            description: format!("{name} does things"),
            model: "chat".into(),
            tools: Vec::new(),
            subagents: Vec::new(),
            handoffs: Vec::new(),
            origin,
            source: source.into(),
            official: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        }
    }

    #[test]
    fn the_filter_matches_names_and_descriptions_case_blind() {
        let triage = agent("triage", Origin::User, "./.graph/agents/triage.yaml");
        assert!(matches(&triage, "TRI"));
        assert!(matches(&triage, "does"));
        assert!(matches(&triage, "  "));
        assert!(!matches(&triage, "review"));
    }

    #[test]
    fn the_user_group_names_the_folder_its_agents_live_in() {
        let agents = vec![agent("triage", Origin::User, "./.graph/agents/triage.yaml")];
        assert_eq!(
            group_label(Origin::User, &agents),
            "User \u{b7} ./.graph/agents"
        );
        assert_eq!(group_label(Origin::User, &[]), "User");
        assert_eq!(group_label(Origin::Builtin, &agents), "Built-in");
    }
}
