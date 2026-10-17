use super::draft::DraftState;
use super::{ChatState, DEFAULT_AGENT};
use crate::ds::icons::TypeIcon;
use crate::ds::link::Opener;
use crate::ds::Kind;
use crate::plans::PlansState;
use leptos::prelude::*;
use loon_dive_ipc::{AgentSummary, DraftStart, Origin, PlanItem};

const BUILT_IN: &str = "Built-in";

pub struct Starter {
    pub title: &'static str,
    pub detail: &'static str,
    pub prompt: &'static str,
    pub kinds: &'static [Kind],
}

pub const STARTERS: [Starter; 4] = [
    Starter {
        title: "Brief me every morning",
        detail: "News, feeds and my calendar in one five-minute read, same shape every day.",
        prompt: "Build me an agent that briefs me every morning: news, feeds and my calendar in one five-minute read, same shape every day.",
        kinds: &[Kind::Plan, Kind::Tool],
    },
    Starter {
        title: "Build a support agent",
        detail: "Talks customers through answers from your help center, escalates what it can't solve, and follows up.",
        prompt: "Build a support agent that talks customers through answers from our help center, escalates what it can't solve, and follows up.",
        kinds: &[Kind::Agent, Kind::Tool],
    },
    Starter {
        title: "Enrich inbound leads",
        detail: "Research each new lead as it arrives, score its fit, and route it to the right rep.",
        prompt: "Build an agent that enriches inbound leads: research each new lead as it arrives, score its fit, and route it to the right rep.",
        kinds: &[Kind::Agent, Kind::Plan, Kind::Tool],
    },
    Starter {
        title: "Watch competitors' pricing pages",
        detail: "Checks a list of pages each week and tells you what changed.",
        prompt: "Build an agent that checks a list of competitors' pricing pages each week and tells me what changed.",
        kinds: &[Kind::Plan, Kind::Tool],
    },
];

#[derive(Debug, Clone, PartialEq)]
pub enum Quick {
    Agent { name: String, detail: String },
    Plan { identifier: String, detail: String },
    Draft,
}

pub fn quick_picks(agents: &[AgentSummary], plans: &[PlanItem]) -> Vec<Quick> {
    let mut picks: Vec<Quick> = agents
        .iter()
        .filter(|agent| agent.name != DEFAULT_AGENT && agent.source != BUILT_IN)
        .take(2)
        .map(|agent| Quick::Agent {
            name: agent.name.clone(),
            detail: agent.description.clone(),
        })
        .collect();
    if let Some(plan) = plans.iter().find(|plan| plan.origin != Origin::Builtin) {
        picks.push(Quick::Plan {
            identifier: plan.identifier.clone(),
            detail: plan.description.clone(),
        });
    }
    picks.truncate(2);
    picks.push(Quick::Draft);
    picks
}

pub fn chat_blank(state: ChatState) -> bool {
    state.selected.get().is_none()
        && state.view.get().is_none()
        && state.pending.get().is_none()
        && state.live.get().is_none()
        && state.error.get().is_none()
}

pub fn draft_blank(state: DraftState) -> bool {
    state.view.with(Option::is_none)
        && state.pending.with(Option::is_none)
        && state.live.with(Option::is_none)
        && state.notes.with(Vec::is_empty)
        && state.approvals.with(Vec::is_empty)
        && state.error.get().is_none()
}

#[component]
fn StartComposer(
    draft: RwSignal<String>,
    #[prop(into)] placeholder: Signal<String>,
    send: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <form class="start-composer" on:submit=move |event| { event.prevent_default(); send.run(()); }>
            <textarea
                rows="3"
                aria-label="Message"
                placeholder=move || placeholder.get()
                prop:value=move || draft.get()
                on:input=move |event| draft.set(event_target_value(&event))
                on:keydown=move |event| {
                    if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                        event.prevent_default();
                        send.run(());
                    }
                }
            ></textarea>
            <div class="start-composer-row">
                {children()}
                <span class="ds-spacer"></span>
                <button type="submit" class="composer-send" aria-label="Send" title="Send (Enter)">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                </button>
            </div>
        </form>
    }
}

#[component]
pub fn ChatStart(
    state: ChatState,
    plans: PlansState,
    start_draft: Callback<DraftStart>,
) -> impl IntoView {
    let opener = use_context::<Opener>();
    let picks = move || quick_picks(&state.agents.get(), &plans.browse.get().plans);
    view! {
        <section class="start" aria-label="New chat">
            <div class="start-inner">
                <h1>"How can I help today?"</h1>
                <StartComposer
                    draft=state.draft
                    placeholder=Signal::derive(move || format!("Message {}", state.agent.get()))
                    send=Callback::new(move |_| state.send())
                >
                    <label class="start-agent">
                        <TypeIcon kind=Kind::Agent size=13 />
                        <span class="visually-hidden">"Agent"</span>
                        <select
                            prop:value=move || state.agent.get()
                            on:change=move |event| state.agent.set(event_target_value(&event))
                        >
                            {move || state.agents.get().into_iter().map(|agent| {
                                let value = agent.name.clone();
                                view! { <option value=value title=agent.description.clone()>{agent.name}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                </StartComposer>
                <div class="start-quick">
                    {move || picks().into_iter().map(|pick| match pick {
                        Quick::Agent { name, detail } => {
                            let chosen = name.clone();
                            view! {
                                <button
                                    type="button"
                                    class="start-card"
                                    aria-pressed=move || (state.agent.get() == chosen).to_string()
                                    on:click={
                                        let name = name.clone();
                                        move |_| state.agent.set(name.clone())
                                    }
                                >
                                    <span class="start-card-title"><TypeIcon kind=Kind::Agent size=14 />{name.clone()}</span>
                                    <span class="start-card-detail">{detail}</span>
                                </button>
                            }.into_any()
                        }
                        Quick::Plan { identifier, detail } => view! {
                            <button
                                type="button"
                                class="start-card"
                                on:click={
                                    let identifier = identifier.clone();
                                    move |_| if let Some(Opener(open)) = opener {
                                        open.run((Kind::Plan, identifier.clone()));
                                    }
                                }
                            >
                                <span class="start-card-title"><TypeIcon kind=Kind::Plan size=14 />{format!("Run {identifier}")}</span>
                                <span class="start-card-detail">{detail}</span>
                            </button>
                        }.into_any(),
                        Quick::Draft => view! {
                            <button
                                type="button"
                                class="start-card"
                                on:click=move |_| start_draft.run(DraftStart { kind: None, name: None, thread: None })
                            >
                                <span class="start-card-title"><TypeIcon kind=Kind::Agent size=14 />"Build something new"</span>
                                <span class="start-card-detail">"Start a draft with the drafter"</span>
                            </button>
                        }.into_any(),
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}

#[component]
pub fn DraftStartPage(state: DraftState) -> impl IntoView {
    view! {
        <section class="start" aria-label="New draft">
            <div class="start-inner">
                <h1>"What should we build?"</h1>
                <StartComposer
                    draft=state.draft
                    placeholder="Describe the agent you want, in your own words…".to_string()
                    send=Callback::new(move |_| state.send())
                >
                    {move || state.busy.get().then(|| view! { <span class="start-note">"Starting the drafter…"</span> })}
                </StartComposer>
                <div class="start-starters">
                    {STARTERS.iter().map(|starter| view! {
                        <button
                            type="button"
                            class="start-starter"
                            title=starter.detail
                            on:click=move |_| state.draft.set(starter.prompt.to_string())
                        >
                            <span class="start-starter-title">{starter.title}</span>
                            <span class="start-starter-kinds">
                                {starter.kinds.iter().map(|kind| view! { <TypeIcon kind=*kind size=13 /> }).collect_view()}
                            </span>
                        </button>
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str) -> AgentSummary {
        AgentSummary {
            name: name.to_string(),
            description: format!("{name} does things"),
            source: String::new(),
        }
    }

    fn plan(identifier: &str, origin: Origin) -> PlanItem {
        serde_json::from_value(serde_json::json!({
            "identifier": identifier,
            "name": identifier,
            "description": "",
            "steps": 1,
            "origin": origin,
            "source": "",
            "official": false,
        }))
        .unwrap()
    }

    #[test]
    fn a_new_user_only_gets_the_drafter() {
        let mut drafter = agent("agent_drafter");
        drafter.source = BUILT_IN.to_string();
        assert_eq!(
            quick_picks(
                &[agent(DEFAULT_AGENT), drafter],
                &[plan("compose_plan", Origin::Builtin)]
            ),
            vec![Quick::Draft]
        );
    }

    #[test]
    fn picks_lead_with_your_agents_then_a_plan_and_always_end_on_the_drafter() {
        let picks = quick_picks(
            &[agent(DEFAULT_AGENT), agent("morning_brief")],
            &[
                plan("compose_plan", Origin::Builtin),
                plan("daily_brief", Origin::User),
            ],
        );
        assert_eq!(picks.len(), 3);
        assert!(matches!(&picks[0], Quick::Agent { name, .. } if name == "morning_brief"));
        assert!(matches!(&picks[1], Quick::Plan { identifier, .. } if identifier == "daily_brief"));
        assert_eq!(picks[2], Quick::Draft);
        let crowded = quick_picks(
            &[agent("a"), agent("b"), agent("c")],
            &[plan("p", Origin::User)],
        );
        assert_eq!(crowded.len(), 3);
        assert_eq!(crowded[2], Quick::Draft);
    }
}
