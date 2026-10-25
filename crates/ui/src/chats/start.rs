use super::conversation::{ComposerField, MessageInput, SendButton};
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

pub fn start_list(agents: &[AgentSummary], plans: &[PlanItem]) -> Vec<Quick> {
    let quick = |agent: &AgentSummary| Quick::Agent {
        name: agent.name.clone(),
        detail: agent.description.clone(),
    };
    let mut list: Vec<Quick> = agents
        .iter()
        .filter(|agent| agent.name == DEFAULT_AGENT)
        .map(quick)
        .collect();
    list.extend(
        agents
            .iter()
            .filter(|agent| agent.name != DEFAULT_AGENT && agent.source != BUILT_IN)
            .take(4)
            .map(quick),
    );
    list.extend(
        plans
            .iter()
            .filter(|plan| plan.origin != Origin::Builtin)
            .take(3)
            .map(|plan| Quick::Plan {
                identifier: plan.identifier.clone(),
                detail: plan.description.clone(),
            }),
    );
    list.push(Quick::Draft);
    list
}

pub fn command_key(meta: bool, alt: bool, shift: bool, ctrl: bool, code: &str) -> Option<&str> {
    (meta && !alt && !shift && !ctrl).then_some(code)
}

pub fn shortcut_index(meta: bool, alt: bool, shift: bool, ctrl: bool, code: &str) -> Option<usize> {
    if !meta || alt || shift || ctrl {
        return None;
    }
    let digit = code.strip_prefix("Digit")?.parse::<usize>().ok()?;
    (1..=9).contains(&digit).then(|| digit - 1)
}

pub fn chat_blank(state: ChatState) -> bool {
    state.selected.get().is_none()
        && state.view.get().is_none()
        && state.pending.get().is_none()
        && state.live.get().is_none()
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
            <MessageInput draft placeholder send rows=3 />
            <div class="start-composer-row">
                {children()}
                <span class="ds-spacer"></span>
                <SendButton />
            </div>
        </form>
    }
}

#[component]
pub fn ChatStart(state: ChatState, plans: PlansState) -> impl IntoView {
    let opener = use_context::<Opener>();
    let list = Memo::new(move |_| start_list(&state.agents.get(), &plans.browse.get().plans));
    let focus = || {
        if let Some(input) = document().get_element_by_id("start-composer") {
            if let Ok(input) = wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(input) {
                let _ = input.focus();
            }
        }
    };
    let building = move || state.seed.get().is_some();
    let choose = move |pick: Quick| match pick {
        Quick::Agent { name, .. } => {
            state.seed.set(None);
            state.agent.set(name);
            focus();
        }
        Quick::Plan { identifier, .. } => {
            if let Some(Opener(open)) = opener {
                open.run((Kind::Plan, identifier));
            }
        }
        Quick::Draft => {
            if !building() {
                state.seed.set(Some(DraftStart::default()));
            }
            focus();
        }
    };
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        let code = event.code();
        let (meta, alt, shift, ctrl) = (
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
        );
        if command_key(meta, alt, shift, ctrl, &code) == Some("KeyB") {
            event.prevent_default();
            choose(Quick::Draft);
            return;
        }
        let pick = shortcut_index(meta, alt, shift, ctrl, &code)
            .and_then(|index| list.get_untracked().get(index).cloned())
            .filter(|pick| *pick != Quick::Draft);
        if let Some(pick) = pick {
            event.prevent_default();
            choose(pick);
        }
    });
    on_cleanup(move || keys.remove());
    let row = move |index: usize, pick: Quick| {
        let key = match pick {
            Quick::Draft => Some("\u{2318}B".to_string()),
            _ => (index < 9).then(|| format!("\u{2318}{}", index + 1)),
        };
        let (icon, label, detail, pressed) = match &pick {
            Quick::Agent { name, detail } => {
                let chosen = name.clone();
                (
                    Kind::Agent,
                    view! { <span class="start-command-name">{name.clone()}</span> }.into_any(),
                    detail.clone(),
                    Some(Signal::derive(move || !building() && state.agent.get() == chosen)),
                )
            }
            Quick::Plan { identifier, detail } => (
                Kind::Plan,
                view! { <span>"Run "<span class="start-command-name">{identifier.clone()}</span></span> }.into_any(),
                detail.clone(),
                None,
            ),
            Quick::Draft => (
                Kind::Agent,
                view! { <span>"Build something new"</span> }.into_any(),
                "Start a draft with the drafter".to_string(),
                Some(Signal::derive(building)),
            ),
        };
        view! {
            <button
                type="button"
                class="start-command"
                aria-pressed=move || pressed.map(|pressed| pressed.get().to_string())
                on:click=move |_| choose(pick.clone())
            >
                <TypeIcon kind=icon size=14 />
                <span class="start-command-label">
                    {label}
                    {(!detail.is_empty()).then(|| view! { <span class="start-command-detail">{detail}</span> })}
                </span>
                {key.map(|key| view! { <kbd>{key}</kbd> })}
            </button>
        }
    };
    let group = move |title: &'static str, rows: Vec<(usize, Quick)>| {
        (!rows.is_empty()).then(|| {
            view! {
                <div class="start-group" role="group" aria-label=title>
                    <span class="start-group-title">{title}</span>
                    {rows.into_iter().map(|(index, pick)| row(index, pick)).collect_view()}
                </div>
            }
        })
    };
    view! {
        <section class="start start-new" aria-label="New chat">
            <div class="start-inner">
                <ComposerField
                    state
                    placeholder=Signal::derive(move || if building() {
                        "Describe what you want to build, in your own words".to_string()
                    } else {
                        format!("Message {}", state.agent.get())
                    })
                    input_id="start-composer"
                    class="start-field"
                />
                <div class="start-commands">
                    {move || {
                        let indexed: Vec<(usize, Quick)> = list.get().into_iter().enumerate().collect();
                        let of = |keep: fn(&Quick) -> bool| indexed.iter().filter(|(_, pick)| keep(pick)).cloned().collect::<Vec<_>>();
                        view! {
                            {group("Agents", of(|pick| matches!(pick, Quick::Agent { .. })))}
                            {group("Plans", of(|pick| matches!(pick, Quick::Plan { .. })))}
                            {group("Build", of(|pick| matches!(pick, Quick::Draft)))}
                            <Show when=building>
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
                            </Show>
                        }
                    }}
                </div>
            </div>
        </section>
    }
}

pub fn draft_heading(start: &DraftStart) -> String {
    if start.is_edit() {
        let names: Vec<&str> = start.items.iter().map(|item| item.name.as_str()).collect();
        return format!("What should change in {}?", names.join(" and "));
    }
    match &start.name {
        Some(name) => format!("What should change in {name}?"),
        None => "What should we build?".to_string(),
    }
}

#[component]
pub fn DraftStartPage(state: ChatState) -> impl IntoView {
    let editing = move || state.seed.get().is_some_and(|start| start.is_edit());
    let heading = move || {
        state
            .seed
            .get()
            .map(|start| draft_heading(&start))
            .unwrap_or_default()
    };
    view! {
        <section class="start" aria-label="New draft">
            <div class="start-inner">
                <h1>{heading}</h1>
                <StartComposer
                    draft=state.draft
                    placeholder=Signal::derive(move || if editing() {
                        "Describe the change you want…".to_string()
                    } else {
                        "Describe the agent you want, in your own words…".to_string()
                    })
                    send=Callback::new(move |_| state.send())
                >
                    {move || state.sending.get().then(|| view! { <span class="start-note">{if editing() { "Starting the editor…" } else { "Starting the drafter…" }}</span> })}
                </StartComposer>
                <Show when=move || !editing()>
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
                </Show>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_without_a_call_asks_what_should_change_in_its_items() {
        let start = DraftStart::edit(
            vec![loon_dive_ipc::EditItem {
                kind: loon_dive_ipc::DraftKind::Tool,
                name: "git_diff".into(),
            }],
            None,
        );
        assert_eq!(draft_heading(&start), "What should change in git_diff?");
    }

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
    fn a_new_user_gets_the_default_agent_and_the_drafter() {
        let mut drafter = agent("agent_drafter");
        drafter.source = BUILT_IN.to_string();
        let list = start_list(
            &[agent(DEFAULT_AGENT), drafter],
            &[plan("compose_plan", Origin::Builtin)],
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[1], Quick::Draft);
    }

    #[test]
    fn the_list_leads_with_the_default_agent_then_your_agents_and_plans_and_ends_on_the_drafter() {
        let list = start_list(
            &[agent("morning_brief"), agent(DEFAULT_AGENT)],
            &[
                plan("compose_plan", Origin::Builtin),
                plan("daily_brief", Origin::User),
            ],
        );
        assert_eq!(list.len(), 4);
        assert!(matches!(&list[0], Quick::Agent { name, .. } if name == DEFAULT_AGENT));
        assert!(matches!(&list[1], Quick::Agent { name, .. } if name == "morning_brief"));
        assert!(matches!(&list[2], Quick::Plan { identifier, .. } if identifier == "daily_brief"));
        assert_eq!(list[3], Quick::Draft);
        let crowded = start_list(
            &["a", "b", "c", "d", "e"].map(agent),
            &["p", "q", "r", "s"].map(|name| plan(name, Origin::User)),
        );
        assert_eq!(crowded.len(), 4 + 3 + 1);
    }

    #[test]
    fn only_a_bare_command_chord_counts() {
        assert_eq!(command_key(true, false, false, false, "KeyB"), Some("KeyB"));
        assert_eq!(command_key(true, false, true, false, "KeyB"), None);
        assert_eq!(command_key(false, false, false, false, "KeyB"), None);
    }

    #[test]
    fn command_digits_pick_rows_one_to_nine() {
        assert_eq!(shortcut_index(true, false, false, false, "Digit1"), Some(0));
        assert_eq!(shortcut_index(true, false, false, false, "Digit9"), Some(8));
        assert_eq!(shortcut_index(true, false, false, false, "Digit0"), None);
        assert_eq!(shortcut_index(false, false, false, false, "Digit1"), None);
        assert_eq!(shortcut_index(true, false, true, false, "Digit1"), None);
    }
}
