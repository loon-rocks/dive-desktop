use super::AgentsState;
use crate::ds::group::{scope_key, scope_label, GroupHead, SCOPES};
use crate::ds::icons::{GlyphIcon, OfficialBadge, TypeIcon};
use crate::ds::state::Glyph;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, Scope};

pub fn matches(agent: &AgentInfo, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || agent.name.to_lowercase().contains(&filter)
        || agent.description.to_lowercase().contains(&filter)
}

#[component]
pub fn AgentList(state: AgentsState) -> impl IntoView {
    let filter = RwSignal::new(String::new());
    view! {
        <div class="side-section">
            <input
                id="agent-filter"
                aria-label="Filter agents"
                class="side-filter"
                type="search"
                placeholder="Filter agents"
                prop:value=move || filter.get()
                on:input=move |event| filter.set(event_target_value(&event))
            />
            <div class="side-list">
                {SCOPES
                    .into_iter()
                    .map(|scope| {
                        let key = scope_key(scope);
                        let open = move || !filter.get().trim().is_empty() || !state.groups.collapsed(key);
                        let members = move || {
                            let text = filter.get();
                            let open = open();
                            let selected = state.selected.get();
                            state
                                .agents
                                .get()
                                .into_iter()
                                .filter(|agent| agent.scope == scope && matches(agent, &text))
                                .filter(|agent| open || selected.as_deref() == Some(agent.name.as_str()))
                                .collect::<Vec<_>>()
                        };
                        view! {
                            <Show when=move || {
                                let text = filter.get();
                                state.agents.get().iter().any(|agent| agent.scope == scope && matches(agent, &text))
                            }>
                                <GroupHead
                                    groups=state.groups
                                    key
                                    label=Signal::derive(move || {
                                        let all = state.agents.get();
                                        scope_label(scope, all.iter().filter(|agent| agent.scope == scope).map(|agent| agent.source.as_str()))
                                    })
                                    warn=Signal::derive(move || state.agents.get().iter().filter(|agent| agent.scope == scope && !agent.missing.is_empty()).count())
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
                                                class:builtin=scope == Scope::Builtin
                                                class:selected=selected
                                                aria-current=move || current().then_some("true")
                                                title=agent.description.clone()
                                                on:click=move |_| state.selected.set(Some(name.clone()))
                                            >
                                                <TypeIcon kind=Kind::Agent size=15 />
                                                <span class="side-name">{agent.name.clone()}</span>
                                                {agent.official.then(|| view! { <OfficialBadge /> })}
                                                {(!agent.missing.is_empty()).then(|| view! {
                                                    <span class="side-cant-run" role="img" aria-label="Can't run here"><GlyphIcon glyph=Glyph::Warn /></span>
                                                })}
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
                    <p class="sessions-empty">"No agents match."</p>
                </Show>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::Origin;

    fn agent(name: &str, origin: Origin, source: &str) -> AgentInfo {
        AgentInfo {
            scope: Default::default(),
            missing: Vec::new(),
            name: name.into(),
            description: format!("{name} does things"),
            model: "chat".into(),
            tools: Vec::new(),
            subagents: Vec::new(),
            handoffs: Vec::new(),
            origin,
            source: source.into(),
            official: false,
            overrides: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        }
    }

    #[test]
    fn the_filter_matches_names_and_descriptions_case_blind() {
        let triage = agent("triage", Origin::User, "./.dive/agents/triage.yaml");
        assert!(matches(&triage, "TRI"));
        assert!(matches(&triage, "does"));
        assert!(matches(&triage, "  "));
        assert!(!matches(&triage, "review"));
    }
}
