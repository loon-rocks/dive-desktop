use crate::ds::edges::{Edge, EdgeLegend};
use crate::ds::node::Node;
use crate::ds::state::ItemState;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::AgentInfo;
use std::collections::{HashMap, VecDeque};

pub const NODE_WIDTH: f64 = 230.0;
pub const NODE_HEIGHT: f64 = 52.0;
const COLUMN: f64 = 320.0;
const ROW: f64 = 80.0;
const PAD_X: f64 = 24.0;
const PAD_Y: f64 = 20.0;
const DEPTH: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub name: String,
    pub column: usize,
    pub row: usize,
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub edge: Edge,
}

pub fn layout(root: &str, agents: &[AgentInfo]) -> (Vec<Placed>, Vec<Link>) {
    let by_name: HashMap<&str, &AgentInfo> = agents.iter().map(|a| (a.name.as_str(), a)).collect();
    let mut placed: Vec<Placed> = Vec::new();
    let mut rows: Vec<usize> = vec![0; DEPTH];
    let mut queue = VecDeque::from([(root.to_string(), 0usize)]);
    let mut links = Vec::new();
    while let Some((name, depth)) = queue.pop_front() {
        if placed.iter().any(|p| p.name == name) {
            continue;
        }
        let row = rows[depth];
        rows[depth] += 1;
        placed.push(Placed {
            name: name.clone(),
            column: depth,
            row,
            known: by_name.contains_key(name.as_str()),
        });
        let Some(agent) = by_name.get(name.as_str()) else {
            continue;
        };
        let neighbours = agent
            .handoffs
            .iter()
            .map(|to| (to, Edge::Handoff))
            .chain(agent.subagents.iter().map(|to| (to, Edge::Subagent)));
        for (to, edge) in neighbours {
            links.push(Link {
                from: name.clone(),
                to: to.clone(),
                edge,
            });
            if depth + 1 < DEPTH {
                queue.push_back((to.clone(), depth + 1));
            }
        }
    }
    links.retain(|link| placed.iter().any(|p| p.name == link.to));
    links.dedup();
    (placed, links)
}

pub fn origin(place: &Placed) -> (f64, f64) {
    (
        PAD_X + place.column as f64 * COLUMN,
        PAD_Y + place.row as f64 * ROW,
    )
}

pub fn path(from: &Placed, to: &Placed) -> String {
    let (fx, fy) = origin(from);
    let (tx, ty) = origin(to);
    if to.column > from.column {
        let (x1, y1) = (fx + NODE_WIDTH, fy + NODE_HEIGHT / 2.0);
        let (x2, y2) = (tx - 12.0, ty + NODE_HEIGHT / 2.0);
        let mid = (x1 + x2) / 2.0;
        format!("M{x1} {y1} C{mid} {y1} {mid} {y2} {x2} {y2}")
    } else {
        let (x1, y1) = (fx + NODE_WIDTH / 2.0, fy + NODE_HEIGHT);
        let (x2, y2) = (tx + NODE_WIDTH / 2.0, ty + NODE_HEIGHT);
        let dip = y1.max(y2) + 34.0;
        format!("M{x1} {y1} C{x1} {dip} {x2} {dip} {x2} {}", y2 + 6.0)
    }
}

#[component]
pub fn NetworkView(root: String, agents: Vec<AgentInfo>) -> impl IntoView {
    let (placed, links) = layout(&root, &agents);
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
        + 40.0;
    let find = |name: &str| placed.iter().find(|p| p.name == name).cloned();
    let paths: Vec<(String, Edge)> = links
        .iter()
        .filter_map(|link| Some((path(&find(&link.from)?, &find(&link.to)?), link.edge)))
        .collect();
    let subtitle = |name: &str| {
        agents
            .iter()
            .find(|a| a.name == name)
            .map(|a| {
                if a.tools.is_empty() {
                    format!("{} · no tools", a.model)
                } else {
                    format!("{} · {} tools", a.model, a.tools.len())
                }
            })
            .unwrap_or_else(|| "not found".to_string())
    };
    let nodes = placed
        .iter()
        .map(|p| {
            let (x, y) = origin(p);
            let state = match (p.name == root, p.known) {
                (_, false) => ItemState::Missing,
                (true, true) => ItemState::Selected,
                (false, true) => ItemState::Default,
            };
            view! {
                <div class="network-node" style=format!("left: {x}px; top: {y}px; width: {NODE_WIDTH}px")>
                    <Node kind=Kind::Agent name=p.name.clone() sub=subtitle(&p.name) state />
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="network">
            <div class="network-canvas" style=format!("width: {width}px; height: {height}px")>
                <svg class="network-edges" width=width height=height aria-hidden="true">
                    {paths.into_iter().map(|(d, edge)| view! {
                        <g class=edge.class()>
                            <path class="line" d=d stroke-dasharray=edge.dash() />
                        </g>
                    }).collect_view()}
                </svg>
                {nodes}
            </div>
            <EdgeLegend edges=vec![Edge::Handoff, Edge::Subagent] />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::Origin;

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
            path: None,
            yaml: String::new(),
        }
    }

    #[test]
    fn the_root_sits_left_and_its_network_fans_out_by_depth() {
        let agents = vec![
            agent("triage", &["release_notes"], &[]),
            agent("release_notes", &["triage"], &["reviewer"]),
            agent("reviewer", &[], &[]),
        ];
        let (placed, links) = layout("triage", &agents);
        let column = |name: &str| placed.iter().find(|p| p.name == name).unwrap().column;
        assert_eq!(column("triage"), 0);
        assert_eq!(column("release_notes"), 1);
        assert_eq!(column("reviewer"), 2);
        assert_eq!(links.len(), 3, "{links:?}");
        assert!(links
            .iter()
            .any(|l| l.from == "release_notes" && l.to == "triage" && l.edge == Edge::Handoff));
        assert!(links
            .iter()
            .any(|l| l.to == "reviewer" && l.edge == Edge::Subagent));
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
        let (placed, _) = layout("a", &agents);
        assert!(
            placed.iter().all(|p| p.name != "d"),
            "three columns at most"
        );
        let (placed, links) = layout("lonely", &agents);
        assert!(!placed.iter().find(|p| p.name == "ghost").unwrap().known);
        assert_eq!(links.len(), 1);
    }

    #[test]
    fn forward_edges_curve_right_and_back_edges_dip_below() {
        let a = Placed {
            name: "a".into(),
            column: 0,
            row: 0,
            known: true,
        };
        let b = Placed {
            name: "b".into(),
            column: 1,
            row: 0,
            known: true,
        };
        assert!(path(&a, &b).starts_with(&format!("M{} ", PAD_X + NODE_WIDTH)));
        assert!(path(&b, &a).contains(" C"));
    }
}
