use super::conversation::ComposerField;
use super::{ChatState, DEFAULT_AGENT};
use crate::ds::icons::TypeIcon;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentSummary, DraftStart};

const BUILT_IN: &str = "Built-in";

pub const BUILDER: &str = "front_desk";

pub struct Starter {
    pub title: &'static str,
    pub detail: &'static str,
    pub prompt: &'static str,
}

pub const STARTERS: [Starter; 4] = [
    Starter {
        title: "Brief me every morning",
        detail: "News, feeds and my calendar in one five-minute read, same shape every day.",
        prompt: "Build me an agent that briefs me every morning: news, feeds and my calendar in one five-minute read, same shape every day.",
    },
    Starter {
        title: "Build a support agent",
        detail: "Talks customers through answers from your help center, escalates what it can't solve, and follows up.",
        prompt: "Build a support agent that talks customers through answers from our help center, escalates what it can't solve, and follows up.",
    },
    Starter {
        title: "Enrich inbound leads",
        detail: "Research each new lead as it arrives, score its fit, and route it to the right rep.",
        prompt: "Build an agent that enriches inbound leads: research each new lead as it arrives, score its fit, and route it to the right rep.",
    },
    Starter {
        title: "Watch competitors' pricing pages",
        detail: "Checks a list of pages each week and tells you what changed.",
        prompt: "Build an agent that checks a list of competitors' pricing pages each week and tells me what changed.",
    },
];

#[derive(Debug, Clone, PartialEq)]
pub enum Quick {
    Agent {
        name: String,
        detail: String,
        cant_run: bool,
    },
    Draft,
}

pub fn start_list(agents: &[AgentSummary]) -> Vec<Quick> {
    let quick = |agent: &AgentSummary| Quick::Agent {
        name: agent.name.clone(),
        detail: agent.description.clone(),
        cant_run: !agent.missing.is_empty(),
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
    list.push(Quick::Draft);
    list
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
pub fn ChatStart(state: ChatState) -> impl IntoView {
    let list = Memo::new(move |_| start_list(&state.agents.get()));
    let focus = || {
        if let Some(input) = document().get_element_by_id("start-composer") {
            if let Ok(input) = wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(input) {
                let _ = input.focus();
            }
        }
    };
    Effect::new(move |_| {
        state.picked.track();
        request_animation_frame(focus);
    });
    let building = move || state.seed.get().is_some() || state.agent.get() == BUILDER;
    let choose = move |pick: Quick| match pick {
        Quick::Agent { cant_run: true, .. } => {}
        Quick::Agent { name, .. } => {
            state.seed.set(None);
            state.agent.set(name);
            focus();
        }
        Quick::Draft => {
            state.seed.set(None);
            state.agent.set(BUILDER.to_string());
            focus();
        }
    };
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        let pick = shortcut_index(
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
            &event.code(),
        )
        .and_then(|index| list.get_untracked().get(index).cloned())
        .filter(|pick| {
            *pick != Quick::Draft && !matches!(pick, Quick::Agent { cant_run: true, .. })
        });
        if let Some(pick) = pick {
            event.prevent_default();
            choose(pick);
        }
    });
    on_cleanup(move || keys.remove());
    let row = move |index: usize, pick: Quick| {
        let key = match pick {
            Quick::Draft => Some("\u{2318}\u{21e7}N".to_string()),
            _ => (index < 9).then(|| format!("\u{2318}{}", index + 1)),
        };
        let blocked = matches!(pick, Quick::Agent { cant_run: true, .. });
        let (icon, label, detail, pressed) = match &pick {
            Quick::Agent { name, detail, .. } => {
                let chosen = name.clone();
                (
                    Kind::Agent,
                    view! { <span class="start-command-name">{name.clone()}</span> }.into_any(),
                    detail.clone(),
                    Some(Signal::derive(move || {
                        !building() && state.agent.get() == chosen
                    })),
                )
            }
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
                class:cant-run=blocked
                aria-disabled=blocked.then_some("true")
                title=blocked.then_some("Can't run in this project: something it reaches is missing")
                aria-pressed=move || pressed.map(|pressed| pressed.get().to_string())
                on:click=move |_| choose(pick.clone())
            >
                <TypeIcon kind=icon size=14 />
                <span class="start-command-label">
                    {label}
                    {if blocked {
                        view! { <span class="cant-run-tag">"missing dependency"</span> }.into_any()
                    } else {
                        (!detail.is_empty()).then(|| view! { <span class="start-command-detail">{detail}</span> }).into_any()
                    }}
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
                {move || state.blocked_agent().map(|agent| view! { <BlockedAgent agent /> })}
                <div class="start-commands">
                    {move || {
                        let indexed: Vec<(usize, Quick)> = list.get().into_iter().enumerate().collect();
                        let of = |keep: fn(&Quick) -> bool| indexed.iter().filter(|(_, pick)| keep(pick)).cloned().collect::<Vec<_>>();
                        view! {
                            {group("Agents", of(|pick| matches!(pick, Quick::Agent { .. })))}
                            {group("Build", of(|pick| matches!(pick, Quick::Draft)))}
                        }
                    }}
                </div>
            </div>
        </section>
    }
}

#[component]
fn BlockedAgent(agent: AgentSummary) -> impl IntoView {
    let project = crate::ds::missing::project_name();
    let chain = agent
        .missing
        .first()
        .map(|entry| entry.chain())
        .unwrap_or_default();
    let name = agent.name.clone();
    let open = crate::ds::link::opener();
    view! {
        <p class="start-blocked" role="status">
            <b>{format!("{} can't run in {project}.", agent.name)}</b>
            " "<code>{chain}</code>" isn't in this project's catalog. Pick another agent, or "
            {match open {
                Some(crate::ds::link::Opener(open)) => view! {
                    <button type="button" class="link-button" on:click=move |_| open.run((Kind::Agent, name.clone()))>
                        {format!("open {}", agent.name)}
                    </button>
                }
                .into_any(),
                None => view! { <span>{format!("open {}", agent.name)}</span> }.into_any(),
            }}
            " to fix it."
        </p>
    }
}

pub fn draft_heading(start: &DraftStart) -> String {
    if start.evidence.is_some() {
        return "What should it have done instead?".to_string();
    }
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
    let heading = move || {
        state
            .seed
            .get()
            .map(|start| draft_heading(&start))
            .unwrap_or_default()
    };
    Effect::new(move |_| {
        request_animation_frame(|| {
            if let Some(input) = document().get_element_by_id("start-composer") {
                if let Ok(input) = wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(input) {
                    let _ = input.focus();
                }
            }
        });
    });
    view! {
        <section class="start start-new" aria-label="New edit">
            <div class="start-inner">
                <h1>{heading}</h1>
                <ComposerField
                    state
                    placeholder=Signal::derive(move || if state.sends_empty() {
                        "Say what was wrong, or press Enter to let the editor look".to_string()
                    } else {
                        "Describe the change you want".to_string()
                    })
                    input_id="start-composer"
                    class="start-field"
                />
                {move || state.sending.get().then(|| view! { <span class="start-note">"Starting the editor\u{2026}"</span> })}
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

    #[test]
    fn an_improve_from_a_call_asks_what_it_should_have_done() {
        let start = DraftStart::edit(
            vec![loon_dive_ipc::EditItem {
                kind: loon_dive_ipc::DraftKind::Plan,
                name: "scored_search".into(),
            }],
            Some(loon_dive_ipc::EvidenceSource {
                session: "s".into(),
                call: "c".into(),
            }),
        );
        assert_eq!(draft_heading(&start), "What should it have done instead?");
    }

    fn agent(name: &str) -> AgentSummary {
        AgentSummary {
            scope: Default::default(),
            missing: Vec::new(),
            name: name.to_string(),
            description: format!("{name} does things"),
            source: String::new(),
        }
    }

    #[test]
    fn a_new_user_gets_the_default_agent_and_the_drafter() {
        let mut drafter = agent("agent_drafter");
        drafter.source = BUILT_IN.to_string();
        let list = start_list(&[agent(DEFAULT_AGENT), drafter]);
        assert_eq!(list.len(), 2);
        assert_eq!(list[1], Quick::Draft);
    }

    #[test]
    fn the_list_leads_with_the_default_agent_then_your_agents_and_ends_on_the_drafter() {
        let list = start_list(&[agent("morning_brief"), agent(DEFAULT_AGENT)]);
        assert_eq!(list.len(), 3);
        assert!(matches!(&list[0], Quick::Agent { name, .. } if name == DEFAULT_AGENT));
        assert!(matches!(&list[1], Quick::Agent { name, .. } if name == "morning_brief"));
        assert_eq!(list[2], Quick::Draft);
        let crowded = start_list(&["a", "b", "c", "d", "e"].map(agent));
        assert_eq!(crowded.len(), 4 + 1);
    }

    fn broken(name: &str) -> AgentSummary {
        let mut summary = agent(name);
        summary.missing = vec![serde_json::from_value(serde_json::json!({
            "item": {"kind": "tool", "name": "user__crawl4ai_markdown"},
            "reason": "not_in_catalog",
            "path": [{"item": {"kind": "agent", "name": "researcher"}, "via": "subagent"}]
        }))
        .unwrap()];
        summary
    }

    #[test]
    fn an_agent_that_cant_run_stays_in_the_list_marked_as_unable_to_run() {
        let list = start_list(&[broken(DEFAULT_AGENT)]);
        assert!(matches!(&list[0], Quick::Agent { cant_run: true, .. }));
    }

    #[test]
    fn a_new_chat_with_an_agent_that_cant_run_is_blocked() {
        let agents = [broken(DEFAULT_AGENT)];
        assert!(super::super::blocked(&agents, DEFAULT_AGENT, false, false).is_some());
    }

    #[test]
    fn an_open_session_is_never_blocked_by_the_new_chat_picker() {
        let agents = [broken(DEFAULT_AGENT)];
        assert!(super::super::blocked(&agents, DEFAULT_AGENT, true, false).is_none());
    }

    #[test]
    fn a_new_chat_with_an_agent_that_can_run_is_not_blocked() {
        let agents = [agent("image_maker")];
        assert!(super::super::blocked(&agents, "image_maker", false, false).is_none());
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
