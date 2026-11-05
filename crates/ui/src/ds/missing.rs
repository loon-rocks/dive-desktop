use super::icons::TypeIcon;
use super::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, MissingItem, MissingReason, PlanItem};

#[derive(Clone, Copy)]
pub struct Project(pub Signal<String>);

pub fn project_name() -> String {
    use_context::<Project>()
        .map(|Project(name)| name.get())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "this project".to_string())
}

pub fn cant_run_here(project: &str) -> String {
    format!("Can't run in {project}")
}

pub fn notice_reason(missing: &[MissingItem]) -> &'static str {
    let Some(first) = missing.first() else {
        return "";
    };
    let direct = missing.iter().all(|entry| entry.path.len() == 1);
    match (first.reason, first.path.first().map(|hop| hop.via.as_str())) {
        (MissingReason::ServerNotConfigured, _) => {
            "It needs an MCP server this project doesn't configure."
        }
        (MissingReason::PatternMatchesNothing, _) => {
            "A tool pattern matches nothing in this project's catalog."
        }
        (MissingReason::NotInCatalog, Some("step")) if direct => {
            "A step calls a tool that isn't in this project's catalog."
        }
        _ => "Something it reaches isn't in this project's catalog.",
    }
}

pub fn unexplained_problems(problems: &[String], missing: &[MissingItem]) -> Vec<String> {
    problems
        .iter()
        .filter(|problem| {
            !missing
                .iter()
                .any(|entry| problem.contains(entry.item.name.as_str()))
        })
        .cloned()
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingStep {
    pub step: String,
    pub tool: String,
}

pub fn missing_steps(missing: &[MissingItem]) -> Vec<MissingStep> {
    missing
        .iter()
        .filter_map(|entry| match entry.path.as_slice() {
            [hop] if hop.via == "step" => Some(MissingStep {
                step: hop.step.clone().unwrap_or_default(),
                tool: entry.item.name.clone(),
            }),
            _ => None,
        })
        .collect()
}

pub fn is_missing_tool_line(line: &str, steps: &[MissingStep]) -> bool {
    let Some(value) = line
        .trim_start()
        .trim_start_matches("- ")
        .strip_prefix("tool_name:")
    else {
        return false;
    };
    let value = value.trim().trim_matches(|c| c == '\'' || c == '"');
    steps.iter().any(|step| step.tool == value)
}

pub fn reached_by(plan: &str, tool: &str, agents: &[AgentInfo], plans: &[PlanItem]) -> Vec<String> {
    let through_plan = |missing: &[MissingItem]| {
        missing.iter().any(|entry| {
            entry.item.name == tool && entry.path.iter().any(|hop| hop.item.name == plan)
        })
    };
    plans
        .iter()
        .filter(|other| other.identifier != plan && through_plan(&other.missing))
        .map(|other| other.identifier.clone())
        .chain(
            agents
                .iter()
                .filter(|agent| through_plan(&agent.missing))
                .map(|agent| agent.name.clone()),
        )
        .collect()
}

pub fn agent_cant_run(agents: &[AgentInfo], name: &str) -> bool {
    agents
        .iter()
        .any(|agent| agent.name == name && !agent.missing.is_empty())
}

pub fn plan_cant_run(plans: &[PlanItem], identifier: &str) -> bool {
    plans
        .iter()
        .any(|plan| plan.identifier == identifier && !plan.missing.is_empty())
}

pub fn reference_cant_run(name: &str, agents: &[AgentInfo], plans: &[PlanItem]) -> bool {
    match name.strip_prefix("plan__") {
        Some(plan) => plan_cant_run(plans, plan),
        None => agent_cant_run(agents, name.strip_prefix("agent__").unwrap_or(name)),
    }
}

pub fn cant_run_users(agents: &[AgentInfo], plans: &[PlanItem]) -> Vec<(Kind, String)> {
    agents
        .iter()
        .filter(|agent| !agent.missing.is_empty())
        .map(|agent| (Kind::Agent, agent.name.clone()))
        .chain(
            plans
                .iter()
                .filter(|plan| !plan.missing.is_empty())
                .map(|plan| (Kind::Plan, plan.identifier.clone())),
        )
        .collect()
}

fn kind_of(kind: &str) -> Option<Kind> {
    match kind {
        "agent" => Some(Kind::Agent),
        "plan" => Some(Kind::Plan),
        "tool" => Some(Kind::Tool),
        _ => None,
    }
}

#[component]
fn WarnGlyph() -> impl IntoView {
    view! {
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3l10 18H2z" />
            <path d="M12 10v5M12 18v.5" />
        </svg>
    }
}

#[component]
pub fn CantRunTag() -> impl IntoView {
    view! { <span class="cant-run-tag"><WarnGlyph />"can't run"</span> }
}

#[component]
fn ChainChip(kind: Option<Kind>, name: String, #[prop(optional)] leaf: bool) -> impl IntoView {
    view! {
        <li class="missing-chip" class:missing-leaf=leaf>
            {kind.map(|kind| view! { <TypeIcon kind size=12 /> })}
            {name}
        </li>
    }
}

#[component]
pub fn MissingNotice(
    kind: Kind,
    #[prop(into)] name: String,
    missing: Vec<MissingItem>,
) -> impl IntoView {
    let project = project_name();
    let reason = notice_reason(&missing);
    let title = format!("{name} can't run in {project}.");
    view! {
        <section class="missing-notice" aria-label="Missing requirements">
            <p class="missing-title"><b>{title}</b>" "{reason}</p>
            {missing
                .into_iter()
                .map(|entry| {
                    let last = entry.path.len().saturating_sub(1);
                    view! {
                        <ol class="missing-chain" aria-label="Dependency chain">
                            <ChainChip kind=Some(kind) name=name.clone() />
                            {entry
                                .path
                                .iter()
                                .enumerate()
                                .map(|(index, hop)| view! {
                                    <li class="missing-via" aria-hidden="true">{format!("{} \u{2192}", hop.via_label())}</li>
                                    <ChainChip kind=kind_of(&hop.item.kind) name=hop.item.name.clone() leaf=index == last />
                                })
                                .collect_view()}
                            <li class="missing-reason">{entry.reason.short()}</li>
                        </ol>
                    }
                })
                .collect_view()}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missing(json: serde_json::Value) -> MissingItem {
        serde_json::from_value(json).unwrap()
    }

    fn through_a_subagent() -> MissingItem {
        missing(serde_json::json!({
            "item": {"kind": "tool", "name": "user__crawl4ai_markdown"},
            "reason": "not_in_catalog",
            "path": [
                {"item": {"kind": "agent", "name": "researcher"}, "via": "subagent"},
                {"item": {"kind": "tool", "name": "user__crawl4ai_markdown"}, "via": "step", "step": "sources/page"}
            ]
        }))
    }

    fn from_a_step() -> MissingItem {
        missing(serde_json::json!({
            "item": {"kind": "tool", "name": "user__crawl4ai_markdown"},
            "reason": "not_in_catalog",
            "path": [
                {"item": {"kind": "tool", "name": "user__crawl4ai_markdown"}, "via": "step", "step": "sources/page"}
            ]
        }))
    }

    fn a_server() -> MissingItem {
        missing(serde_json::json!({
            "item": {"kind": "server", "name": "linear"},
            "reason": "server_not_configured",
            "path": [{"item": {"kind": "server", "name": "linear"}, "via": "requires_servers"}]
        }))
    }

    #[test]
    fn a_plan_whose_own_step_calls_a_missing_tool_says_a_step_calls_it() {
        assert_eq!(
            notice_reason(&[from_a_step()]),
            "A step calls a tool that isn't in this project's catalog."
        );
    }

    #[test]
    fn an_agent_that_reaches_it_through_others_says_something_it_reaches() {
        assert_eq!(
            notice_reason(&[through_a_subagent()]),
            "Something it reaches isn't in this project's catalog."
        );
    }

    #[test]
    fn a_missing_server_says_the_project_does_not_configure_it() {
        assert_eq!(
            notice_reason(&[a_server()]),
            "It needs an MCP server this project doesn't configure."
        );
    }

    #[test]
    fn a_problem_about_a_missing_item_is_left_to_the_notice() {
        let problems = vec![
            "step sources/page: unknown user tool 'user__crawl4ai_markdown'".to_string(),
            "step row: input 'x' is not used".to_string(),
        ];
        assert_eq!(
            unexplained_problems(&problems, &[from_a_step()]),
            ["step row: input 'x' is not used"]
        );
    }

    #[test]
    fn a_tool_missing_from_the_plans_own_step_is_a_missing_step() {
        assert_eq!(
            missing_steps(&[from_a_step()]),
            [MissingStep {
                step: "sources/page".to_string(),
                tool: "user__crawl4ai_markdown".to_string()
            }]
        );
    }

    #[test]
    fn a_tool_missing_further_down_the_chain_is_not_this_plans_step() {
        assert!(missing_steps(&[through_a_subagent()]).is_empty());
    }

    #[test]
    fn the_yaml_line_naming_the_missing_tool_is_found_quoted_or_not() {
        let steps = missing_steps(&[from_a_step()]);
        assert!(is_missing_tool_line(
            "      tool_name: user__crawl4ai_markdown",
            &steps
        ));
        assert!(is_missing_tool_line(
            "  - tool_name: 'user__crawl4ai_markdown'",
            &steps
        ));
        assert!(!is_missing_tool_line(
            "      tool_name: builtin__infer",
            &steps
        ));
    }

    #[test]
    fn everything_that_reaches_the_step_through_the_plan_is_named() {
        let researcher: AgentInfo = serde_json::from_value(serde_json::json!({
            "name": "researcher", "description": "", "model": "chat", "tools": [],
            "subagents": [], "handoffs": [], "origin": "user", "source": "", "official": false,
            "path": null, "yaml": "",
            "missing": [{
                "item": {"kind": "tool", "name": "user__crawl4ai_markdown"},
                "reason": "not_in_catalog",
                "path": [
                    {"item": {"kind": "plan", "name": "read_sources"}, "via": "tool"},
                    {"item": {"kind": "tool", "name": "user__crawl4ai_markdown"}, "via": "step", "step": "sources/page"}
                ]
            }]
        }))
        .unwrap();
        assert_eq!(
            reached_by(
                "read_sources",
                "user__crawl4ai_markdown",
                &[researcher],
                &[]
            ),
            ["researcher"]
        );
    }

    #[test]
    fn the_header_label_names_the_project() {
        assert_eq!(cant_run_here("dive"), "Can't run in dive");
    }

    #[test]
    fn a_plan_tool_reference_is_checked_against_the_plan() {
        let plan: PlanItem = serde_json::from_value(serde_json::json!({
            "identifier": "read_sources", "name": "Read sources", "description": "",
            "steps": 1, "origin": "user", "source": "~/.config/dive/plans/read_sources.yaml",
            "official": false, "missing": [serde_json::to_value(from_a_step()).unwrap()]
        }))
        .unwrap();
        assert!(reference_cant_run("plan__read_sources", &[], &[plan]));
    }

    #[test]
    fn an_agent_with_nothing_missing_can_run() {
        let agent: AgentInfo = serde_json::from_value(serde_json::json!({
            "name": "image_maker", "description": "", "model": "chat", "tools": [],
            "subagents": [], "handoffs": [], "origin": "user",
            "source": "~/.config/dive/agents/image_maker.yaml", "official": false,
            "path": null, "yaml": ""
        }))
        .unwrap();
        assert!(!agent_cant_run(&[agent], "image_maker"));
    }
}
