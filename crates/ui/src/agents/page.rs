use super::network::NetworkView;
use super::AgentsState;
use crate::ds::button::{Button, Variant};
use crate::ds::header::DetailHeader;
use crate::ds::source::Source;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, Origin};

pub fn source(agent: &AgentInfo) -> Source {
    match agent.origin {
        Origin::User => Source::User {
            location: agent.source.clone(),
        },
        Origin::Pack => Source::Pack {
            name: agent.source.trim_end_matches(" pack").to_string(),
            official: agent.official,
        },
        Origin::Builtin => Source::User {
            location: "built-in".to_string(),
        },
    }
}

#[component]
pub fn AgentPage(state: AgentsState, start_thread: Callback<String>) -> impl IntoView {
    view! {
        <section class="page" aria-label="Agents">
            {move || match state.current() {
                None => view! {
                    <div class="placeholder"><h1>"Agents"</h1><span>"No agents in this workspace."</span></div>
                }
                .into_any(),
                Some(agent) => {
                    let name = agent.name.clone();
                    let all = state.agents.get();
                    view! {
                        <header class="page-head">
                            <DetailHeader kind=Kind::Agent name=agent.name.clone() source=source(&agent) />
                            <Button variant=Variant::Primary on_click=Callback::new(move |_| start_thread.run(name.clone()))>
                                {format!("New thread with {}", agent.name)}
                            </Button>
                        </header>
                        <p class="page-description">{agent.description.clone()}</p>
                        <h2 class="page-section">"Network"</h2>
                        <NetworkView root=agent.name.clone() agents=all />
                    }
                    .into_any()
                }
            }}
        </section>
    }
}
