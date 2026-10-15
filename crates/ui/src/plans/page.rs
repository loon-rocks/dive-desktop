use super::PlansState;
use crate::agents::detail::kind_of;
use crate::agents::AgentsState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::header::DetailHeader;
use crate::ds::source::Source;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{Origin, PlanItem};

pub fn source(item: &PlanItem) -> Source {
    match item.origin {
        Origin::Pack => Source::Pack {
            name: item.source.trim_end_matches(" pack").to_string(),
            official: item.official,
        },
        Origin::Builtin => Source::Label {
            text: "Built-in".to_string(),
        },
        Origin::User => Source::User {
            location: item.source.clone(),
        },
    }
}

pub fn is_control(tool: &str) -> bool {
    matches!(
        tool,
        "exit" | "route" | "filter" | "map" | "reduce" | "plan_and_execute"
    )
}

pub fn used_by(plan: &str, agents: &[loon_dive_ipc::AgentInfo]) -> Vec<String> {
    let tool = format!("plan__{plan}");
    agents
        .iter()
        .filter(|agent| agent.tools.contains(&tool))
        .map(|agent| agent.name.clone())
        .collect()
}

#[component]
pub fn PlanPage(
    state: PlansState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    view! {
        <section class="page" aria-label="Plans">
            <div class="page-toolbar">
                <Button variant=Variant::Ghost on_click=Callback::new(move |_| start_draft.run(loon_dive_ipc::DraftStart { kind: Some(loon_dive_ipc::DraftKind::Plan), name: None }))>
                    "Draft a new plan"
                </Button>
            </div>
            {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
            {move || match state.view.get() {
                None => view! {
                    <div class="placeholder"><h1>"Plans"</h1><span>"Pick a plan on the left."</span></div>
                }
                .into_any(),
                Some(view) => view! {
                    <header class="page-head">
                        <DetailHeader kind=Kind::Plan name=view.item.identifier.clone() source=source(&view.item) />
                        {(view.item.origin == Origin::User).then(|| {
                            let id = view.item.identifier.clone();
                            view! {
                                <Button on_click=Callback::new(move |_| start_draft.run(loon_dive_ipc::DraftStart { kind: Some(loon_dive_ipc::DraftKind::Plan), name: Some(id.clone()) }))>
                                    "Change in chat"
                                </Button>
                            }
                        })}
                        {if view.ok {
                            view! { <StatusLabel status=Status::Ready text="valid" /> }.into_any()
                        } else {
                            view! { <StatusLabel status=Status::Failed text="not valid" /> }.into_any()
                        }}
                    </header>
                    <p class="page-description"><b>{view.item.name.clone()}</b>" — "{view.item.description.clone()}</p>
                    {(!view.problems.is_empty()).then(|| view! {
                        <ul class="problem-list">
                            {view.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}
                        </ul>
                    })}
                    {(!view.notes.is_empty()).then(|| view! {
                        <ul class="note-list">
                            {view.notes.iter().map(|n| view! { <li>{n.clone()}</li> }).collect_view()}
                        </ul>
                    })}
                    <h2 class="page-section">"Steps"</h2>
                    <ol class="step-outline">
                        {view.steps.iter().map(|step| view! {
                            <li>
                                <code class="step-id">{step.id.clone()}</code>
                                {if is_control(&step.tool) {
                                    view! { <code class="control-step">{step.tool.clone()}</code> }.into_any()
                                } else {
                                    view! { <Chip kind=kind_of(&step.tool) name=step.tool.clone() /> }.into_any()
                                }}
                            </li>
                        }).collect_view()}
                    </ol>
                    <h2 class="page-section">"YAML"</h2>
                    <pre class="yaml">{view.yaml.clone()}</pre>
                }
                .into_any(),
            }}
        </section>
    }
}

#[component]
pub fn PlanDetail(state: PlansState, agents: AgentsState) -> impl IntoView {
    view! {
        {move || state.view.get().map(|view| {
            let users = used_by(&view.item.identifier, &agents.agents.get());
            view! {
                <section class="detail-panel" aria-label="Plan details">
                    <h2>"Details"</h2>
                    <dl class="facts">
                        <dt>"steps"</dt>
                        <dd>{view.item.steps}</dd>
                        <dt>"used by"</dt>
                        <dd class="chips">
                            {if users.is_empty() {
                                view! { <span class="muted">"no agent"</span> }.into_any()
                            } else {
                                users.into_iter().map(|name| view! { <Chip kind=Kind::Agent name /> }).collect_view().into_any()
                            }}
                        </dd>
                        <dt>"source"</dt>
                        <dd title=view.path.clone().unwrap_or_default()>{view.item.source.clone()}</dd>
                    </dl>
                </section>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::AgentInfo;

    fn agent(name: &str, tools: &[&str]) -> AgentInfo {
        AgentInfo {
            name: name.to_string(),
            description: String::new(),
            model: "chat".to_string(),
            tools: tools.iter().map(|t| t.to_string()).collect(),
            subagents: Vec::new(),
            handoffs: Vec::new(),
            origin: Origin::User,
            source: String::new(),
            official: false,
            path: None,
            yaml: String::new(),
        }
    }

    #[test]
    fn control_steps_are_not_tools() {
        assert!(is_control("route") && is_control("reduce"));
        assert!(!is_control("builtin__infer"));
    }

    #[test]
    fn a_plan_is_used_by_agents_whose_tools_name_it() {
        let agents = vec![
            agent("triage", &["plan__unreleased_changes"]),
            agent("chat", &["github__tool__git_log"]),
        ];
        assert_eq!(
            used_by("unreleased_changes", &agents),
            vec!["triage".to_string()]
        );
        assert!(used_by("other", &agents).is_empty());
    }
}
