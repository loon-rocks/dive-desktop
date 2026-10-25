use crate::ds::edges::Edge;
use crate::ds::node::Node;
use crate::ds::state::ItemState;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{AgentInfo, PlanItem};
use std::collections::{HashMap, VecDeque};

pub const NODE_WIDTH: f64 = 168.0;
pub const NODE_HEIGHT: f64 = 72.0;
const COLUMN: f64 = 312.0;
const ROW: f64 = 144.0;
const PAD_X: f64 = 24.0;
const PAD_Y: f64 = 24.0;
const DEPTH: usize = 3;
const LABEL_WIDTH: f64 = 64.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub kind: Kind,
    pub name: String,
    pub column: usize,
    pub row: usize,
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: (Kind, String),
    pub to: (Kind, String),
    pub edge: Edge,
    pub label: String,
}

pub fn layout(
    root: &str,
    agents: &[AgentInfo],
    plans: &[PlanItem],
    with_plans: bool,
) -> (Vec<Placed>, Vec<Link>) {
    let agent_by: HashMap<&str, &AgentInfo> = agents.iter().map(|a| (a.name.as_str(), a)).collect();
    let plan_by: HashMap<&str, &PlanItem> =
        plans.iter().map(|p| (p.identifier.as_str(), p)).collect();
    let mut placed: Vec<Placed> = Vec::new();
    let mut rows: Vec<usize> = vec![0; DEPTH];
    let mut queue = VecDeque::from([((Kind::Agent, root.to_string()), 0usize)]);
    let mut links: Vec<Link> = Vec::new();
    while let Some(((kind, name), depth)) = queue.pop_front() {
        if placed.iter().any(|p| p.kind == kind && p.name == name) {
            continue;
        }
        let known = match kind {
            Kind::Plan => plan_by.contains_key(name.as_str()),
            _ => agent_by.contains_key(name.as_str()),
        };
        let row = rows[depth];
        rows[depth] += 1;
        placed.push(Placed {
            kind,
            name: name.clone(),
            column: depth,
            row,
            known,
        });
        let mut next: Vec<((Kind, String), Edge, String)> = Vec::new();
        match kind {
            Kind::Plan => {
                if let Some(plan) = plan_by.get(name.as_str()) {
                    for step in &plan.agent_steps {
                        let agent = step.tool.trim_start_matches("agent__").to_string();
                        next.push((
                            (Kind::Agent, agent),
                            Edge::StepOrder,
                            format!("step {}", step.id),
                        ));
                    }
                }
            }
            _ => {
                if let Some(agent) = agent_by.get(name.as_str()) {
                    for to in &agent.handoffs {
                        next.push(((Kind::Agent, to.clone()), Edge::Handoff, "handoff".into()));
                    }
                    for to in &agent.subagents {
                        next.push(((Kind::Agent, to.clone()), Edge::Subagent, "subagent".into()));
                    }
                    if with_plans {
                        for tool in &agent.tools {
                            if let Some(plan) = tool.strip_prefix("plan__") {
                                next.push((
                                    (Kind::Plan, plan.to_string()),
                                    Edge::Uses,
                                    "tool".into(),
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (to, edge, label) in next {
            links.push(Link {
                from: (kind, name.clone()),
                to: to.clone(),
                edge,
                label,
            });
            if depth + 1 < DEPTH {
                queue.push_back((to, depth + 1));
            }
        }
    }
    links.retain(|link| {
        placed
            .iter()
            .any(|p| p.kind == link.to.0 && p.name == link.to.1)
    });
    links.dedup();
    (placed, links)
}

pub fn origin(place: &Placed) -> (f64, f64) {
    (
        PAD_X + place.column as f64 * COLUMN,
        PAD_Y + place.row as f64 * ROW,
    )
}

pub fn route(from: &Placed, to: &Placed) -> (String, (f64, f64)) {
    let (fx, fy) = origin(from);
    let (tx, ty) = origin(to);
    if to.column > from.column {
        let (x1, y1) = (fx + NODE_WIDTH, fy + NODE_HEIGHT / 2.0);
        let (x2, y2) = (tx - 16.0, ty + NODE_HEIGHT / 2.0);
        let mid = (x1 + x2) / 2.0;
        (
            format!("M{x1} {y1} C{mid} {y1} {mid} {y2} {x2} {y2}"),
            (mid, (y1 + y2) / 2.0),
        )
    } else if to.column == from.column {
        let x = fx + NODE_WIDTH / 2.0;
        let (y1, y2) = if ty > fy {
            (fy + NODE_HEIGHT, ty - 8.0)
        } else {
            (fy, ty + NODE_HEIGHT + 8.0)
        };
        (
            format!("M{x} {y1} L{x} {y2}"),
            (x + 8.0 + LABEL_WIDTH / 2.0, (y1 + y2) / 2.0),
        )
    } else {
        let (x1, y1) = (fx + NODE_WIDTH / 2.0, fy + NODE_HEIGHT);
        let (x2, y2) = (tx + NODE_WIDTH / 2.0, ty + NODE_HEIGHT);
        let dip = y1.max(y2) + 40.0;
        (
            format!("M{x1} {y1} C{x1} {dip} {x2} {dip} {x2} {}", y2 + 8.0),
            ((x1 + x2) / 2.0, dip - 10.0),
        )
    }
}

pub fn subtitle(agent: Option<&AgentInfo>) -> String {
    let Some(agent) = agent else {
        return "not found".to_string();
    };
    let plans = agent
        .tools
        .iter()
        .filter(|tool| tool.starts_with("plan__"))
        .count();
    let names: Vec<&str> = agent
        .tools
        .iter()
        .filter(|tool| !tool.starts_with("plan__"))
        .map(|tool| tool.rsplit("__").next().unwrap_or(tool))
        .collect();
    let mut parts = vec![agent.model.clone()];
    if !names.is_empty() {
        parts.push(names.join(", "));
    }
    match plans {
        0 => {}
        1 => parts.push("1 plan".to_string()),
        n => parts.push(format!("{n} plans")),
    }
    if parts.len() == 1 {
        parts.push("no tools".to_string());
    }
    parts.join(" \u{b7} ")
}

pub fn plan_subtitle(plan: Option<&PlanItem>) -> String {
    match plan {
        None => "not found".to_string(),
        Some(plan) => {
            let steps = if plan.steps == 1 {
                "1 step".to_string()
            } else {
                format!("{} steps", plan.steps)
            };
            if plan.mode.is_empty() {
                steps
            } else {
                format!("{steps} \u{b7} {}", plan.mode)
            }
        }
    }
}

fn marker_id(edge: Edge) -> &'static str {
    match edge {
        Edge::Handoff => "net-arrow-handoff",
        Edge::Subagent => "net-arrow-subagent",
        Edge::Uses => "net-arrow-uses",
        _ => "net-arrow-step",
    }
}

fn dash(edge: Edge) -> Option<&'static str> {
    match edge {
        Edge::Subagent => Some("6 6"),
        Edge::Uses => Some("2 5"),
        _ => None,
    }
}

#[component]
pub fn NetworkView(
    root: String,
    agents: Vec<AgentInfo>,
    plans: Vec<PlanItem>,
    with_plans: bool,
    on_open: Callback<(Kind, String)>,
) -> impl IntoView {
    let (placed, links) = layout(&root, &agents, &plans, with_plans);
    let width = placed
        .iter()
        .map(|p| origin(p).0 + NODE_WIDTH)
        .fold(0.0, f64::max)
        + PAD_X;
    let height = placed
        .iter()
        .map(|p| origin(p).1 + NODE_HEIGHT)
        .fold(0.0, f64::max)
        + PAD_Y
        + 48.0;
    let find = |(kind, name): &(Kind, String)| {
        placed
            .iter()
            .find(|p| p.kind == *kind && &p.name == name)
            .cloned()
    };
    let routes: Vec<(String, (f64, f64), Edge, String)> = links
        .iter()
        .filter_map(|link| {
            let (d, mid) = route(&find(&link.from)?, &find(&link.to)?);
            Some((d, mid, link.edge, link.label.clone()))
        })
        .collect();
    let labels = routes
        .iter()
        .map(|(_, (x, y), edge, label)| {
            view! {
                <span
                    class=format!("network-label {}", edge.class())
                    style=format!("left: {}px; top: {}px; width: {LABEL_WIDTH}px", x - LABEL_WIDTH / 2.0, y - 8.0)
                >
                    {label.clone()}
                </span>
            }
        })
        .collect_view();
    let nodes = placed
        .iter()
        .map(|p| {
            let (x, y) = origin(p);
            let state = match (p.kind == Kind::Agent && p.name == root, p.known) {
                (_, false) => ItemState::Missing,
                (true, true) => ItemState::Selected,
                (false, true) => ItemState::Default,
            };
            let sub = match p.kind {
                Kind::Plan => plan_subtitle(plans.iter().find(|plan| plan.identifier == p.name)),
                _ => subtitle(agents.iter().find(|a| a.name == p.name)),
            };
            let target = (p.kind, p.name.clone());
            view! {
                <button
                    type="button"
                    class="network-node"
                    style=format!("left: {x}px; top: {y}px; width: {NODE_WIDTH}px; height: {NODE_HEIGHT}px")
                    aria-label=format!("{} {}", p.kind.label(), p.name)
                    disabled=!p.known
                    on:click=move |_| on_open.run(target.clone())
                >
                    <Node kind=p.kind name=p.name.clone() sub state />
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="network">
            <div class="network-canvas" style=format!("width: {width}px; height: {height}px")>
                <svg class="network-edges" width=width height=height aria-hidden="true">
                    {[Edge::Handoff, Edge::Subagent, Edge::Uses, Edge::StepOrder].into_iter().map(|edge| view! {
                        <g class=edge.class()>
                            <defs>
                                <marker id=marker_id(edge) viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto-start-reverse">
                                    <path d="M0 0 L8 4 L0 8 Z" fill="currentColor" />
                                </marker>
                            </defs>
                        </g>
                    }).collect_view()}
                    {routes.into_iter().map(|(d, _, edge, _)| view! {
                        <g class=edge.class()>
                            <path class="line" d=d stroke-dasharray=dash(edge) marker-end=format!("url(#{})", marker_id(edge)) />
                        </g>
                    }).collect_view()}
                </svg>
                {labels}
                {nodes}
            </div>
            <div class="network-legend">
                <span class="network-key">
                    <svg class="ds-edge handoff" width="32" height="8" viewBox="0 0 32 8" aria-hidden="true"><path class="line" d="M0 4 H32" /></svg>
                    "Handoff: takes over the conversation"
                </span>
                <span class="network-key">
                    <svg class="ds-edge subagent" width="32" height="8" viewBox="0 0 32 8" aria-hidden="true"><path class="line" d="M0 4 H32" stroke-dasharray="6 6" /></svg>
                    "Subagent: does one job and returns"
                </span>
                {with_plans.then(|| view! {
                    <span class="network-key">
                        <svg class="ds-edge uses" width="32" height="8" viewBox="0 0 32 8" aria-hidden="true"><path class="line" d="M0 4 H32" stroke-dasharray="2 5" /></svg>
                        "Calls a plan as a tool"
                    </span>
                    <span class="network-key">
                        <svg class="ds-edge step-order" width="32" height="8" viewBox="0 0 32 8" aria-hidden="true"><path class="line" d="M0 4 H32" /></svg>
                        "A plan step runs an agent"
                    </span>
                })}
            </div>
            {with_plans.then(|| view! {
                <p class="network-note">"When a plan step runs an agent, the agent keeps its tools and subagents but not its handoffs. Agents nest at most 3 deep; plans at most 8."</p>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::{Origin, StepItem};

    fn agent(name: &str, handoffs: &[&str], subagents: &[&str]) -> AgentInfo {
        AgentInfo {
            name: name.to_string(),
            description: String::new(),
            model: "chat".to_string(),
            tools: Vec::new(),
            subagents: subagents.iter().map(|s| s.to_string()).collect(),
            handoffs: handoffs.iter().map(|s| s.to_string()).collect(),
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        }
    }

    fn plan(identifier: &str, steps: usize, mode: &str, runs: &[(&str, &str)]) -> PlanItem {
        PlanItem {
            identifier: identifier.to_string(),
            name: identifier.to_string(),
            description: String::new(),
            steps,
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            mode: mode.to_string(),
            agent_steps: runs
                .iter()
                .map(|(id, agent)| StepItem {
                    id: id.to_string(),
                    tool: format!("agent__{agent}"),
                    reasoning: String::new(),
                    input: serde_json::Value::Null,
                })
                .collect(),
            output_schema: None,
            step_items: Vec::new(),
            output: serde_json::Value::Null,
            calls: Vec::new(),
        }
    }

    fn column(placed: &[Placed], kind: Kind, name: &str) -> usize {
        placed
            .iter()
            .find(|p| p.kind == kind && p.name == name)
            .unwrap()
            .column
    }

    #[test]
    fn the_root_sits_left_and_its_network_fans_out_by_depth() {
        let agents = vec![
            agent("triage", &["release_notes"], &[]),
            agent("release_notes", &["triage"], &["reviewer"]),
            agent("reviewer", &[], &[]),
        ];
        let (placed, links) = layout("triage", &agents, &[], false);
        assert_eq!(column(&placed, Kind::Agent, "triage"), 0);
        assert_eq!(column(&placed, Kind::Agent, "release_notes"), 1);
        assert_eq!(column(&placed, Kind::Agent, "reviewer"), 2);
        assert_eq!(links.len(), 3, "{links:?}");
        assert!(links
            .iter()
            .any(|l| l.to.1 == "reviewer" && l.edge == Edge::Subagent));
    }

    #[test]
    fn unknown_agents_are_placed_as_missing_and_depth_is_capped() {
        let agents = vec![
            agent("a", &["b"], &[]),
            agent("b", &["c"], &[]),
            agent("c", &["d"], &[]),
            agent("d", &[], &[]),
            agent("lonely", &["ghost"], &[]),
        ];
        let (placed, _) = layout("a", &agents, &[], false);
        assert!(
            placed.iter().all(|p| p.name != "d"),
            "three columns at most"
        );
        let (placed, links) = layout("lonely", &agents, &[], false);
        assert!(!placed.iter().find(|p| p.name == "ghost").unwrap().known);
        assert_eq!(links.len(), 1);
    }

    #[test]
    fn plans_join_the_network_only_when_shown() {
        let mut triage = agent("triage", &[], &[]);
        triage.tools = vec!["plan__unreleased_changes".into()];
        let agents = vec![triage, agent("reviewer", &[], &[])];
        let plans = vec![plan(
            "unreleased_changes",
            2,
            "output",
            &[("E2", "reviewer")],
        )];
        let (hidden, _) = layout("triage", &agents, &plans, false);
        assert_eq!(hidden.len(), 1);
        let (placed, links) = layout("triage", &agents, &plans, true);
        assert_eq!(column(&placed, Kind::Plan, "unreleased_changes"), 1);
        assert_eq!(column(&placed, Kind::Agent, "reviewer"), 2);
        assert!(links
            .iter()
            .any(|l| l.edge == Edge::Uses && l.label == "tool"));
        assert!(links
            .iter()
            .any(|l| l.edge == Edge::StepOrder && l.label == "step E2" && l.to.1 == "reviewer"));
    }

    #[test]
    fn subtitles_name_the_model_tools_plans_and_plan_shape() {
        let mut release = agent("release_notes", &[], &[]);
        release.tools = vec![
            "github__tool__gh_release".into(),
            "user__git_log".into(),
            "plan__unreleased_changes".into(),
        ];
        assert_eq!(
            subtitle(Some(&release)),
            "chat \u{b7} gh_release, git_log \u{b7} 1 plan"
        );
        assert_eq!(
            subtitle(Some(&agent("triage", &[], &[]))),
            "chat \u{b7} no tools"
        );
        assert_eq!(subtitle(None), "not found");
        assert_eq!(
            plan_subtitle(Some(&plan("weekly", 3, "solver", &[]))),
            "3 steps \u{b7} solver"
        );
    }

    #[test]
    fn edges_route_forward_down_and_back() {
        let at = |column, row| Placed {
            kind: Kind::Agent,
            name: format!("{column}{row}"),
            column,
            row,
            known: true,
        };
        let (a, b, below) = (at(0, 0), at(1, 0), at(1, 1));
        assert!(route(&a, &b)
            .0
            .starts_with(&format!("M{} ", PAD_X + NODE_WIDTH)));
        assert!(route(&b, &a).0.contains(" C"));
        let (down, _) = route(&b, &below);
        assert!(down.contains(" L"), "{down}");
        let (_, y_top) = origin(&below);
        assert!(down.ends_with(&format!("{}", y_top - 8.0)), "{down}");
    }
}
