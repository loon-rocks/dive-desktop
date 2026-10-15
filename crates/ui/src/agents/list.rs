use super::AgentsState;
use crate::ds::icons::{OfficialBadge, TypeIcon};
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::Origin;

#[component]
pub fn AgentList(state: AgentsState) -> impl IntoView {
    let groups = [
        (Origin::User, "User"),
        (Origin::Pack, "Packs"),
        (Origin::Builtin, "Built-in"),
    ];
    view! {
        <div class="side-list">
            {groups
                .into_iter()
                .map(|(origin, label)| {
                    let members = move || {
                        state.agents.get().into_iter().filter(|a| a.origin == origin).collect::<Vec<_>>()
                    };
                    view! {
                        <Show when=move || !members().is_empty()>
                            <div class="side-group">{label}</div>
                            {move || members()
                                .into_iter()
                                .map(|agent| {
                                    let name = agent.name.clone();
                                    let selected = {
                                        let name = name.clone();
                                        move || state.selected.get().as_deref() == Some(name.as_str())
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            class="side-row"
                                            class:selected=selected
                                            title=agent.description.clone()
                                            on:click=move |_| state.selected.set(Some(name.clone()))
                                        >
                                            <TypeIcon kind=Kind::Agent size=15 />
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
        </div>
    }
}
