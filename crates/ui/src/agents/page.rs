use super::detail::kind_of;
use super::network::NetworkView;
use super::{AgentTab, AgentsState};
use crate::ds::button::{Button, Variant};
use crate::ds::fields::{FieldItem, FieldList, FieldRow};
use crate::ds::group::BUILT_IN;
use crate::ds::icons::{OfficialBadge, TypeIcon};
use crate::ds::intro::SectionIntro;
use crate::ds::missing::{cant_run_users, reference_cant_run, CantRunTag, MissingNotice};
use crate::ds::page::{ItemHead, Tab};
use crate::ds::used_by::UsedBySection;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{used_by, AgentInfo, DraftKind, DraftStart, EditItem, Origin, Referenced};

pub fn describe(
    name: &str,
    agents: &[AgentInfo],
    plans: &[loon_dive_ipc::PlanItem],
    tools: &[loon_dive_ipc::ToolInfo],
) -> String {
    if let Some(plan) = name.strip_prefix("plan__") {
        return plans
            .iter()
            .find(|p| p.identifier == plan)
            .map(|p| p.description.clone())
            .unwrap_or_default();
    }
    let agent = name.strip_prefix("agent__").unwrap_or(name);
    if let Some(found) = agents.iter().find(|a| a.name == agent) {
        return found.description.clone();
    }
    tools
        .iter()
        .find(|t| t.name == name)
        .map(|t| t.description.clone())
        .unwrap_or_default()
}

#[component]
pub fn AgentPage(
    state: AgentsState,
    plans: crate::plans::PlansState,
    tools: crate::tools::ToolsState,
    start_session: Callback<String>,
    start_draft: Callback<DraftStart>,
    removing: crate::remove::Removing,
) -> impl IntoView {
    view! {
        <section class="item-page" aria-label="Agents">
            {move || match state.current() {
                None => view! {
                    <SectionIntro
                        kind=Kind::Agent
                        builtin=Signal::derive(move || state.agents.get().iter().filter(|agent| agent.origin == Origin::Builtin).count())
                        create=Callback::new(move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Agent), ..Default::default() }))
                        browse=Callback::new(move |_| state.groups.expand(BUILT_IN))
                    />
                }
                .into_any(),
                Some(agent) => {
                    let name = agent.name.clone();
                    let edit_name = agent.name.clone();
                    let remove_name = agent.name.clone();
                    let origin = agent.origin;
                    let overrides = agent.overrides;
                    let description = agent.description.clone();
                    let cant_run = !agent.missing.is_empty();
                    let warning = cant_run.then(|| crate::ds::missing::cant_run_here(&crate::ds::missing::project_name()));
                    let tab = state.tab;
                    let pick = move |wanted: AgentTab| Tab::new(
                        match wanted {
                            AgentTab::Overview => "Overview",
                            AgentTab::Yaml => "YAML",
                            AgentTab::Network => "Network",
                        },
                        Signal::derive(move || tab.get() == wanted),
                        Callback::new(move |_| tab.set(wanted)),
                    );
                    let body = agent.clone();
                    view! {
                        <ItemHead
                            kind=Kind::Agent
                            name=agent.name.clone()
                            tabs_label="Agent view"
                            description=Signal::derive(move || (tab.get() != AgentTab::Overview && !description.is_empty()).then(|| description.clone()))
                            tabs=vec![pick(AgentTab::Overview), pick(AgentTab::Yaml), pick(AgentTab::Network)]
                            warning=Signal::derive(move || warning.clone())
                        >
                            <Button variant=Variant::Primary disabled=cant_run on_click=Callback::new(move |_| start_session.run(name.clone()))>"Chat"</Button>
                            <Button on_click=Callback::new(move |_| start_draft.run(DraftStart::edit(vec![EditItem { kind: DraftKind::Agent, name: edit_name.clone() }], None)))>
                                {if origin == Origin::Builtin { "Override in chat" } else { "Edit in chat" }}
                            </Button>
                            {(origin == Origin::User).then(|| view! {
                                <crate::remove::RemoveButton kind=DraftKind::Agent name=remove_name overrides removing />
                            })}
                        </ItemHead>
                        {move || match tab.get() {
                            AgentTab::Overview => view! { <AgentOverview agent=body.clone() state plans tools /> }.into_any(),
                            AgentTab::Yaml => view! {
                                <div class="item-overview">
                                    <div class="item-overview-body"><Yaml text=body.yaml.clone() label="Agent file" /></div>
                                </div>
                            }
                            .into_any(),
                            AgentTab::Network => {
                                let open = state.selected;
                                view! {
                                    <div class="net-bar">
                                        <button
                                            type="button"
                                            class="toggle-button"
                                            aria-pressed=move || state.show_plans.get().to_string()
                                            on:click=move |_| state.show_plans.update(|shown| *shown = !*shown)
                                        >
                                            <span class="toggle-box" aria-hidden="true"></span>
                                            "Show plans"
                                        </button>
                                    </div>
                                    <div class="net-canvas">
                                        <NetworkView
                                            root=body.name.clone()
                                            agents=state.agents.get()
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
                    }
                    .into_any()
                }
            }}
        </section>
    }
}

#[component]
fn AgentOverview(
    agent: AgentInfo,
    state: AgentsState,
    plans: crate::plans::PlansState,
    tools: crate::tools::ToolsState,
) -> impl IntoView {
    let list = move |names: Vec<String>, empty: &'static str| {
        move || {
            if names.is_empty() {
                return view! { <p class="shape-note">{empty}</p> }.into_any();
            }
            let agents = state.agents.get();
            let all_plans = plans.browse.get().plans;
            let catalog = tools.catalog.get();
            let rows = names
                .iter()
                .map(|name| {
                    let kind = if agents.iter().any(|a| &a.name == name) {
                        Kind::Agent
                    } else {
                        kind_of(name)
                    };
                    let item = FieldItem {
                        name: name.clone(),
                        description: describe(name, &agents, &all_plans, &catalog.tools),
                        ..FieldItem::default()
                    };
                    let tag = reference_cant_run(name, &agents, &all_plans);
                    view! {
                        <FieldRow field=item lead=view! { <TypeIcon kind size=12 /> }.into_any()>
                            {tag.then(|| view! { <CantRunTag /> })}
                        </FieldRow>
                    }
                })
                .collect_view();
            view! { <FieldList>{rows}</FieldList> }.into_any()
        }
    };
    let about = agent.clone();
    let used_name = agent.name.clone();
    view! {
        <div class="item-overview">
            <div class="item-overview-body">
                {(!agent.missing.is_empty()).then(|| view! { <MissingNotice kind=Kind::Agent name=agent.name.clone() missing=agent.missing.clone() /> })}
                {(!agent.description.is_empty()).then(|| view! { <p class="item-purpose">{agent.description.clone()}</p> })}
                <section class="overview-section">
                    <h2 class="page-section">"Tools"</h2>
                    {list(agent.tools.clone(), "This agent calls no tools.")}
                </section>
                <section class="overview-section">
                    <h2 class="page-section">"Subagents"</h2>
                    {list(agent.subagents.clone(), "No subagents.")}
                </section>
                <section class="overview-section">
                    <h2 class="page-section">"Handoffs"</h2>
                    {list(agent.handoffs.clone(), "No handoffs.")}
                </section>
                {move || {
                    let agents = state.agents.get();
                    let all_plans = plans.browse.get().plans;
                    let used = used_by(Referenced::Agent(&used_name), &agents, &all_plans);
                    let cant_run = cant_run_users(&agents, &all_plans);
                    view! { <UsedBySection used cant_run /> }
                }}
                {(!agent.system_prompt.trim().is_empty()).then(|| view! {
                    <section class="overview-section">
                        <h2 class="page-section">"System prompt"</h2>
                        <pre class="prompt">{agent.system_prompt.trim_end().to_string()}</pre>
                    </section>
                })}
                <section class="overview-section">
                    <h2 class="page-section">"About"</h2>
                    <dl class="detail-facts">
                        <dt>"identifier"</dt>
                        <dd class="mono">{about.name.clone()}</dd>
                        <dt>"model"</dt>
                        <dd class="mono">{about.model.clone()}</dd>
                        {about.path.clone().map(|path| {
                            let shown = if about.origin == Origin::User { about.source.clone() } else { path.clone() };
                            view! {
                                <dt>"file"</dt>
                                <dd class="mono" title=path>{shown}</dd>
                            }
                        })}
                        <dt>"source"</dt>
                        <dd>
                            {match about.origin {
                                Origin::User => crate::ds::group::source_label(about.scope, about.overrides).into_any(),
                                Origin::Builtin => "Built-in".into_any(),
                                Origin::Pack => view! {
                                    <span class="about-source">{about.source.clone()}{about.official.then(|| view! { <OfficialBadge /> })}</span>
                                }
                                .into_any(),
                            }}
                        </dd>
                    </dl>
                </section>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_come_from_the_named_item() {
        let plan = loon_dive_ipc::PlanItem {
            scope: Default::default(),
            missing: Vec::new(),
            identifier: "release".into(),
            name: "Release".into(),
            description: "Cuts a release".into(),
            steps: 1,
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            mode: String::new(),
            agent_steps: Vec::new(),
            output_schema: None,
            step_items: Vec::new(),
            output: serde_json::Value::Null,
            calls: Vec::new(),
        };
        assert_eq!(
            describe("plan__release", &[], &[plan], &[]),
            "Cuts a release"
        );
        assert_eq!(describe("missing", &[], &[], &[]), "");
    }
}
