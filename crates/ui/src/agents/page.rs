use super::network::NetworkView;
use super::AgentsState;
use crate::ds::button::{Button, Variant};
use crate::ds::identity::Avatar;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{DraftKind, DraftStart, Origin};

#[component]
pub fn AgentPage(
    state: AgentsState,
    plans: crate::plans::PlansState,
    start_thread: Callback<String>,
    start_draft: Callback<DraftStart>,
) -> impl IntoView {
    view! {
        <section class="net-page" aria-label="Agents">
            {move || match state.current() {
                None => {
                    let any = !state.agents.get().is_empty();
                    view! {
                        <div class="placeholder">
                            <h1>"Agents"</h1>
                            <span>{if any { "Pick an agent on the left to see its network." } else { "No agents in this workspace yet." }}</span>
                        </div>
                    }
                    .into_any()
                }
                Some(agent) => {
                    let name = agent.name.clone();
                    let edit_name = agent.name.clone();
                    let editable = agent.origin == Origin::User;
                    let all = state.agents.get();
                    let open = state.selected;
                    view! {
                        <header class="net-head">
                            <Avatar kind=Kind::Agent />
                            <h1 title=agent.name.clone()>{agent.name.clone()}<span class="net-head-rest">" and its network"</span></h1>
                            <button
                                type="button"
                                class="toggle-button"
                                aria-pressed=move || state.show_plans.get().to_string()
                                on:click=move |_| state.show_plans.update(|shown| *shown = !*shown)
                            >
                                <span class="toggle-box" aria-hidden="true"></span>
                                "Show plans"
                            </button>
                            {editable.then(|| view! {
                                <Button on_click=Callback::new(move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Agent), name: Some(edit_name.clone()) }))>
                                    "Change in chat"
                                </Button>
                            })}
                            <Button variant=Variant::Primary on_click=Callback::new(move |_| start_thread.run(name.clone()))>
                                {format!("New thread with {}", agent.name)}
                            </Button>
                        </header>
                        <div class="net-canvas">
                            <NetworkView
                                root=agent.name.clone()
                                agents=all
                                plans=plans.browse.get().plans
                                with_plans=state.show_plans.get()
                                on_open=Callback::new(move |(kind, name): (Kind, String)| match kind {
                                    Kind::Plan => {
                                        if let Some(crate::ds::link::Opener(open_item)) = crate::ds::link::opener() {
                                            open_item.run((kind, name));
                                        }
                                    }
                                    _ => open.set(Some(name)),
                                })
                            />
                        </div>
                    }
                    .into_any()
                }
            }}
        </section>
    }
}
