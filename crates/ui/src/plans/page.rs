use super::outline;
use super::output::{InputList, OutputMap, OutputSection};
use super::run::RunPane;
use super::shapes;
use super::PlanTab;
use super::PlansState;
use crate::agents::detail::kind_of;
use crate::agents::AgentsState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::icons::TypeIcon;
use crate::ds::identity::TypeTile;
use crate::ds::state::{classes, ItemState, Status};
use crate::ds::status::StatusLabel;
use crate::ds::yaml;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{DraftKind, DraftStart, Origin, PlanItem, PlanView, StepItem};
use wasm_bindgen::JsCast;

pub fn origin_label(item: &PlanItem) -> String {
    match item.origin {
        Origin::User => "Plan \u{b7} User".to_string(),
        Origin::Pack => format!("Plan \u{b7} {}", item.source),
        Origin::Builtin => "Plan \u{b7} Built-in".to_string(),
    }
}

pub fn used_by(plan: &str, agents: &[loon_dive_ipc::AgentInfo]) -> Vec<String> {
    let tool = format!("plan__{plan}");
    agents
        .iter()
        .filter(|agent| agent.tools.contains(&tool))
        .map(|agent| agent.name.clone())
        .collect()
}

fn reveal(first: usize, last: usize) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let element = |id: &str| {
        document
            .get_element_by_id(id)
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    };
    let (Some(pre), Some(head), Some(tail)) = (
        element("plan-yaml"),
        element(&format!("plan-line-{first}")),
        element(&format!("plan-line-{last}")),
    ) else {
        return;
    };
    let top = head.offset_top();
    let bottom = tail.offset_top() + tail.offset_height();
    let view_top = pre.scroll_top();
    let view_bottom = view_top + pre.client_height();
    let visible = top >= view_top && bottom <= view_bottom;
    if !visible {
        pre.set_scroll_top((top - 40).max(0));
    }
}

#[component]
fn StepTool(tool: String) -> impl IntoView {
    let kind = kind_of(&tool);
    view! {
        <span class=classes("ds-chip", Some(kind), ItemState::default())>
            <TypeIcon kind size=12 />
            <span class="ds-name" title=tool.clone()>{tool.clone()}</span>
        </span>
    }
}

#[component]
pub fn PlanPage(
    state: PlansState,
    start_draft: Callback<DraftStart>,
    tools: crate::tools::ToolsState,
) -> impl IntoView {
    let validated = RwSignal::new(None::<String>);
    view! {
        <section class="plan-page" aria-label="Plans">
            {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
            {move || match state.view.get() {
                None => view! {
                    <div class="placeholder">
                        <h1>"Plans"</h1>
                        <span>{if state.browse.get().plans.is_empty() { "No plans in this workspace yet." } else { "Pick a plan on the left." }}</span>
                    </div>
                }
                .into_any(),
                Some(view) => plan_view(state, view, validated, start_draft, tools).into_any(),
            }}
        </section>
    }
}

fn plan_view(
    state: PlansState,
    view: PlanView,
    validated: RwSignal<Option<String>>,
    start_draft: Callback<DraftStart>,
    tools: crate::tools::ToolsState,
) -> impl IntoView {
    let check_id = view.item.identifier.clone();
    let shown_id = view.item.identifier.clone();
    let editable = view.item.origin == Origin::User;
    let edit_id = view.item.identifier.clone();
    let description = view.item.description.clone();
    let body = view.clone();
    view! {
        <header class="plan-head">
            <div class="plan-title">
                <TypeTile kind=Kind::Plan size=32 />
                <h1 title=view.item.name.clone()>{view.item.name.clone()}</h1>
                <span class="ds-spacer"></span>
                {move || (validated.get().as_deref() == Some(shown_id.as_str())).then(|| {
                    let ok = state.view.get().map(|v| v.ok).unwrap_or(false);
                    if ok {
                        view! { <StatusLabel status=Status::Ready text="valid" /> }.into_any()
                    } else {
                        view! { <StatusLabel status=Status::Failed text="not valid" /> }.into_any()
                    }
                })}
                <Button variant=Variant::Primary on_click=Callback::new(move |_| state.run.open.set(true))>"Run"</Button>
                {editable.then(|| view! {
                    <Button on_click=Callback::new(move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Plan), name: Some(edit_id.clone()) }))>
                        "Edit"
                    </Button>
                })}
                <Button on_click=Callback::new(move |_| {
                    validated.set(Some(check_id.clone()));
                    state.open(check_id.clone());
                })>
                    "Validate"
                </Button>
            </div>
            {move || (state.tab.get() != PlanTab::Overview && !description.is_empty()).then(|| view! {
                <p class="plan-description" title=description.clone()>{description.clone()}</p>
            })}
            <div class="plan-tabs" role="tablist" aria-label="Plan view">
                <button type="button" role="tab" aria-selected=move || (state.tab.get() == PlanTab::Overview).to_string() on:click=move |_| state.tab.set(PlanTab::Overview)>"Overview"</button>
                <button type="button" role="tab" aria-selected=move || (state.tab.get() == PlanTab::Yaml).to_string() on:click=move |_| state.tab.set(PlanTab::Yaml)>"YAML"</button>
                <button type="button" role="tab" aria-selected="false" aria-disabled="true" disabled>"Graph "<span>"\u{b7} later"</span></button>
                <button type="button" role="tab" aria-selected="false" aria-disabled="true" disabled>"Runs "<span>"\u{b7} later"</span></button>
            </div>
        </header>
        {(!view.problems.is_empty()).then(|| view! {
            <ul class="problem-list plan-notice">
                {view.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}
            </ul>
        })}
        {(!view.notes.is_empty()).then(|| view! {
            <ul class="note-list plan-notice">
                {view.notes.iter().map(|n| view! { <li>{n.clone()}</li> }).collect_view()}
            </ul>
        })}
        {move || match state.tab.get() {
            PlanTab::Overview => view! { <Overview state tools view=body.clone() /> }.into_any(),
            PlanTab::Yaml => yaml_tab(state, body.clone()).into_any(),
        }}
    }
}

pub const INPUTS: &str = "@inputs";
pub const OUTPUT: &str = "@output";

pub fn spans(yaml: &str) -> Vec<outline::Span> {
    let mut spans = outline::step_spans(yaml);
    spans.extend(outline::top_span(yaml, &["input_schema"], INPUTS));
    spans.extend(outline::top_span(
        yaml,
        &["output", "solver", "finish"],
        OUTPUT,
    ));
    spans
}

fn open_ref(state: PlansState, reference: &str) {
    let root = reference.split(['.', '[']).next().unwrap_or_default();
    state.tab.set(PlanTab::Yaml);
    if root == "input" {
        state.step.set(Some(INPUTS.to_string()));
    } else {
        state.step.set(Some(root.to_string()));
    }
}

fn on_reader(state: PlansState) -> Callback<shapes::Reader> {
    Callback::new(move |reader: shapes::Reader| {
        state.tab.set(PlanTab::Yaml);
        match reader {
            shapes::Reader::Step(id) => state.step.set(Some(id)),
            shapes::Reader::Output(_) => state.step.set(Some(OUTPUT.to_string())),
            shapes::Reader::Plan { .. } => {}
        }
    })
}

fn bookend(
    state: PlansState,
    id: &'static str,
    label: &'static str,
    note: String,
) -> impl IntoView {
    let selected = move || state.step.get().as_deref() == Some(id);
    view! {
        <li>
            <button
                type="button"
                class="plan-step plan-bookend"
                class:selected=selected
                aria-current=move || selected().then_some("true")
                on:click=move |_| state.step.set(if selected() { None } else { Some(id.to_string()) })
            >
                <span class="plan-step-head plan-bookend-head">
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        {if id == INPUTS {
                            view! { <path d="M3 12h11M10 8l4 4-4 4M15 4h4a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-4"></path> }.into_any()
                        } else {
                            view! { <path d="M10 12h11M17 8l4 4-4 4M9 4H5a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h4"></path> }.into_any()
                        }}
                    </svg>
                    {label}
                </span>
                <span class="plan-step-note mono">{note}</span>
            </button>
        </li>
    }
}

fn output_names(view: &PlanView) -> String {
    match &view.item.output {
        serde_json::Value::Object(map) if !map.is_empty() => {
            map.keys().cloned().collect::<Vec<_>>().join(", ")
        }
        _ => match view.item.mode.as_str() {
            "silent" | "" => "returns nothing".to_string(),
            other => format!("finish: {other}"),
        },
    }
}

fn yaml_tab(state: PlansState, view: PlanView) -> impl IntoView {
    let spans = spans(&view.yaml);
    let lines = yaml::highlight(&view.yaml);
    let file = view
        .path
        .as_deref()
        .and_then(|p| p.rsplit('/').next())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}.yaml", view.item.identifier));
    let starts = spans.clone();
    let ranges = spans.clone();
    let chosen = Memo::new(move |_| {
        state.step.get().and_then(|id| {
            ranges
                .iter()
                .find(|s| s.id == id)
                .map(|s| (s.first, s.last))
        })
    });
    Effect::new(move || {
        let first = state.step.get().and_then(|id| {
            starts
                .iter()
                .find(|s| s.id == id)
                .map(|s| (s.first, s.last))
        });
        if let Some((first, last)) = first {
            request_animation_frame(move || reveal(first, last));
        }
    });
    let input_note = if view.inputs.is_empty() {
        "no inputs".to_string()
    } else {
        view.inputs.join(", ")
    };
    let output_note = output_names(&view);
    view! {
        <div class="plan-body">
            <ol class="plan-steps" aria-label="Steps">
                {bookend(state, INPUTS, "Inputs", input_note)}
                <li class="plan-steps-divider" aria-hidden="true"></li>
                {outline::tree(&view.steps).into_iter().map(|entry| match entry {
                    outline::Entry::Body { depth, label } => view! {
                        <li class="plan-step-body plan-nested" style=format!("--depth: {depth}") aria-hidden="true">
                            <span>{label}</span>
                        </li>
                    }
                    .into_any(),
                    outline::Entry::Step { depth, key, label, step } => {
                        let selected = {
                            let key = key.clone();
                            move || state.step.get().as_deref() == Some(key.as_str())
                        };
                        let current = selected.clone();
                        let toggle = selected.clone();
                        let gate = outline::gate(&step);
                        let nested = depth > 0;
                        view! {
                            <li class:plan-nested=nested style=nested.then(|| format!("--depth: {depth}"))>
                                <button
                                    type="button"
                                    class="plan-step"
                                    class:selected=selected
                                    aria-current=move || current().then_some("true")
                                    on:click=move |_| {
                                        if toggle() {
                                            state.step.set(None);
                                        } else {
                                            state.step.set(Some(key.clone()));
                                        }
                                    }
                                >
                                    <span class="plan-step-head">
                                        {match label {
                                            Some(label) => view! { <b class="plan-step-anon">{label}</b> }.into_any(),
                                            None => view! { <b>{step.id.clone()}</b> }.into_any(),
                                        }}
                                        {if outline::is_control(&step.tool) {
                                            view! { <span class="plan-step-control">{step.tool.clone()}</span> }.into_any()
                                        } else {
                                            view! { <StepTool tool=step.tool.clone() /> }.into_any()
                                        }}
                                        {gate.map(|gate| view! { <span class="plan-step-gate" class:infer=gate != "gate">{gate}</span> })}
                                    </span>
                                    {(!step.reasoning.is_empty()).then(|| view! {
                                        <span class="plan-step-note">{step.reasoning.clone()}</span>
                                    })}
                                </button>
                            </li>
                        }
                        .into_any()
                    }
                }).collect_view()}
                <li class="plan-steps-divider" aria-hidden="true"></li>
                {bookend(state, OUTPUT, "Output", output_note)}
            </ol>
            <pre class="plan-yaml" id="plan-yaml" aria-label=file>
                {lines.into_iter().enumerate().map(|(index, tokens)| {
                    let number = index + 1;
                    let owner = outline::owner(&spans, number).cloned();
                    let active = move || chosen.get().is_some_and(|(first, last)| (first..=last).contains(&number));
                    let pick = owner.clone();
                    view! {
                        <span
                            class="plan-line"
                            class:active=active
                            class:in-step=owner.is_some()
                            id=format!("plan-line-{number}")
                            on:click=move |_| {
                                if let Some(owner) = &pick {
                                    state.step.set(Some(owner.id.clone()));
                                }
                            }
                        >
                            <span class="plan-line-no" aria-hidden="true">{number}</span>
                            {yaml::code(tokens)}
                        </span>
                    }
                }).collect_view()}
            </pre>
        </div>
    }
}

#[component]
fn Overview(state: PlansState, tools: crate::tools::ToolsState, view: PlanView) -> impl IntoView {
    let inputs = shapes::input_shape(view.input_schema.as_ref(), &view.steps, &view.item.output);
    let mode = view.item.mode.clone();
    let description = view.item.description.clone();
    let about = view.clone();
    let rows = move || {
        let recorded = state.recorded.get();
        let plans = state.browse.get().plans;
        let catalog = tools.catalog.get();
        shapes::output_rows(
            &view.item.output,
            view.item.output_schema.as_ref(),
            view.input_schema.as_ref(),
            &view.steps,
            &shapes::Catalog {
                tools: &catalog.tools,
                recorded: &recorded,
                plans: &plans,
            },
        )
    };
    view! {
        <div class="plan-overview">
            <div class="plan-overview-body">
                {(!description.is_empty()).then(|| view! { <p class="plan-purpose">{description.clone()}</p> })}
                <section class="overview-section">
                    <h2 class="page-section">"Inputs"</h2>
                    <InputList shape=inputs on_reader=on_reader(state) />
                </section>
                <section class="overview-section">
                    <h2 class="page-section">"Output"</h2>
                    {move || view! {
                        <OutputMap rows=rows() mode=mode.clone() on_ref=Callback::new(move |reference: String| open_ref(state, &reference)) />
                    }}
                </section>
                <section class="overview-section">
                    <h2 class="page-section">"About"</h2>
                    <dl class="detail-facts">
                        <dt>"identifier"</dt>
                        <dd class="mono">{about.item.identifier.clone()}</dd>
                        {about.path.clone().map(|path| view! {
                            <dt>"file"</dt>
                            <dd class="mono" title=path>{about.item.source.clone()}</dd>
                        })}
                        <dt>"source"</dt>
                        <dd>{origin_label(&about.item).trim_start_matches("Plan \u{b7} ").to_string()}</dd>
                    </dl>
                </section>
            </div>
        </div>
    }
}

pub fn plans_calling(plan: &str, plans: &[loon_dive_ipc::PlanItem]) -> Vec<String> {
    let tool = format!("plan__{plan}");
    plans
        .iter()
        .filter(|p| p.step_items.iter().any(|s| s.tool == tool))
        .map(|p| p.identifier.clone())
        .collect()
}

#[component]
pub fn PlanDetail(
    state: PlansState,
    agents: AgentsState,
    tools: crate::tools::ToolsState,
) -> impl IntoView {
    view! {
        {move || state.view.get().map(|view| {
            if state.run.open.get() {
                return view! { <RunPane run=state.run view /> }.into_any();
            }
            let users = used_by(&view.item.identifier, &agents.agents.get());
            let callers = plans_calling(&view.item.identifier, &state.browse.get().plans);
            if state.tab.get() == PlanTab::Overview {
                return usage_detail(&view, &users, &callers).into_any();
            }
            let catalog = tools.catalog.get();
            let recorded = state.recorded.get();
            let plans = state.browse.get().plans;
            let catalog = shapes::Catalog { tools: &catalog.tools, recorded: &recorded, plans: &plans };
            match state.step.get().as_deref() {
                Some(INPUTS) => {
                    let shape = shapes::input_shape(view.input_schema.as_ref(), &view.steps, &view.item.output);
                    view! {
                        <section class="detail-panel step-detail" aria-label="Plan inputs">
                            <div class="step-detail-head">
                                <span class="detail-sub">"Plan"</span>
                                <h2 class="detail-title">"Inputs"</h2>
                            </div>
                            <InputList shape on_reader=on_reader(state) />
                        </section>
                    }
                    .into_any()
                }
                Some(OUTPUT) => {
                    let rows = shapes::output_rows(&view.item.output, view.item.output_schema.as_ref(), view.input_schema.as_ref(), &view.steps, &catalog);
                    view! {
                        <section class="detail-panel step-detail" aria-label="Plan output">
                            <div class="step-detail-head">
                                <span class="detail-sub">"Plan"</span>
                                <h2 class="detail-title">"Output"</h2>
                            </div>
                            <OutputMap rows mode=view.item.mode.clone() on_ref=Callback::new(move |reference: String| open_ref(state, &reference)) />
                        </section>
                    }
                    .into_any()
                }
                Some(id) => match view.steps.iter().position(|s| s.id == id) {
                    Some(index) => {
                        let shape = shapes::step_shape(&view.steps, index, &view.item.output, &catalog);
                        step_detail(state, &view.steps, index, shape).into_any()
                    }
                    None => match outline::find(&view.steps, id) {
                        Some((group, index)) => {
                            let shape = shapes::step_shape(&group, index, &serde_json::Value::Null, &catalog);
                            step_detail(state, &group, index, shape).into_any()
                        }
                        None => plan_detail(&view, &users).into_any(),
                    },
                },
                None => plan_detail(&view, &users).into_any(),
            }
        })}
    }
}

fn usage_detail(view: &PlanView, users: &[String], callers: &[String]) -> impl IntoView {
    view! {
        <section class="detail-panel agent-detail" aria-label="Plan usage">
            <div class="step-detail-head">
                <span class="detail-sub">"Used by"</span>
                <h2 class="detail-title">{view.item.identifier.clone()}</h2>
            </div>
            <dl class="detail-facts">
                <dt>"agents"</dt>
                <dd class="chips">
                    {if users.is_empty() {
                        view! { <span class="muted">"none"</span> }.into_any()
                    } else {
                        users.iter().map(|name| view! { <Chip kind=Kind::Agent name=name.clone() /> }).collect_view().into_any()
                    }}
                </dd>
                <dt>"plans"</dt>
                <dd class="chips">
                    {if callers.is_empty() {
                        view! { <span class="muted">"none"</span> }.into_any()
                    } else {
                        callers.iter().map(|name| view! { <Chip kind=Kind::Plan name=name.clone() /> }).collect_view().into_any()
                    }}
                </dd>
            </dl>
        </section>
    }
}

fn plan_detail(view: &PlanView, users: &[String]) -> impl IntoView {
    view! {
        <section class="detail-panel agent-detail" aria-label="Plan detail">
            <div class="detail-head">
                <TypeTile kind=Kind::Plan size=40 />
                <span class="detail-head-text">
                    <h2 class="detail-title" title=view.item.identifier.clone()>{view.item.identifier.clone()}</h2>
                    <span class="detail-sub">{origin_label(&view.item)}</span>
                </span>
            </div>
            {(!view.item.description.is_empty()).then(|| view! { <p class="detail-description">{view.item.description.clone()}</p> })}
            <dl class="detail-facts">
                {view.path.clone().map(|path| view! {
                    <dt>"file"</dt>
                    <dd class="mono" title=path>{view.item.source.clone()}</dd>
                })}
                <dt>"finish"</dt>
                <dd class="mono">{if view.item.mode.is_empty() { "solver".to_string() } else { view.item.mode.clone() }}</dd>
                <dt>"steps"</dt>
                <dd>{outline::shape(&view.steps)}</dd>
                <dt>"used by"</dt>
                <dd class="chips">
                    {if users.is_empty() {
                        view! { <span class="muted">"no agent"</span> }.into_any()
                    } else {
                        users.iter().map(|name| view! { <Chip kind=Kind::Agent name=name.clone() /> }).collect_view().into_any()
                    }}
                </dd>
            </dl>
            <p class="detail-hint">"Pick a step to see what it reads and does."</p>
        </section>
    }
}

fn step_detail(
    state: PlansState,
    steps: &[StepItem],
    index: usize,
    shape: shapes::Shape,
) -> impl IntoView {
    let step = steps[index].clone();
    let control = outline::is_control(&step.tool);
    let reads = outline::reads(&step);
    let all = steps.to_vec();
    view! {
        <section class="detail-panel step-detail" aria-label="Step detail">
            <div class="step-detail-head">
                <span class="detail-sub">"Step"</span>
                <h2 class="detail-title">{format!("{} \u{b7} {}", step.id, step.tool)}</h2>
            </div>
            {(!step.reasoning.is_empty()).then(|| view! { <p class="detail-description">{step.reasoning.clone()}</p> })}
            <dl class="detail-facts">
                <dt>"kind"</dt>
                <dd>{outline::kind(&step)}</dd>
                {(!control).then(|| view! {
                    <dt>"tool"</dt>
                    <dd class="chips"><Chip kind=kind_of(&step.tool) name=step.tool.clone() /></dd>
                })}
                {outline::condition(&step).map(|text| view! {
                    <dt>"condition"</dt>
                    <dd class="mono">{text}</dd>
                })}
                {outline::status(&step).map(|text| view! {
                    <dt>"status"</dt>
                    <dd class="mono">{text}</dd>
                })}
                {(!reads.is_empty()).then(|| view! {
                    <dt>"reads"</dt>
                    <dd class="reads">
                        {reads.into_iter().map(|reference| match outline::step_of_ref(&reference, &all).map(str::to_string) {
                            Some(target) => view! {
                                <button type="button" class="link-button mono" on:click=move |_| state.step.set(Some(target.clone()))>{reference}</button>
                            }
                            .into_any(),
                            None => view! { <code>{reference}</code> }.into_any(),
                        }).collect_view()}
                    </dd>
                })}
                {outline::skips(steps, index).map(|text| view! {
                    <dt>"skips"</dt>
                    <dd class="mono">{text}</dd>
                })}
            </dl>
            <OutputSection
                shape
                expand=state.expand.get()
                steps=steps.iter().map(|s| (s.id.clone(), s.tool.clone())).collect()
                on_reader=Callback::new(move |reader: shapes::Reader| {
                    if let shapes::Reader::Step(id) = reader {
                        state.step.set(Some(id));
                    }
                })
            />
        </section>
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
            system_prompt: String::new(),
        }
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
