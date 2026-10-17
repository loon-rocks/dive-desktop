use super::blocks::{call_kind, is_handoff_tool, Block, Call, Part};
use crate::ds::Kind;
use loon_dive_ipc::{NestedCall, ToolCallState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteRow {
    pub kind: Kind,
    pub path: Vec<String>,
    pub role: String,
    pub decision: bool,
    pub model: String,
    pub calls: usize,
    pub input: u64,
    pub output: u64,
    pub ms: u64,
    pub cost_micros: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    pub kind: Kind,
    pub name: String,
    pub calls: usize,
    pub failed: usize,
    pub ms: u64,
    pub cost_micros: Option<u64>,
}

pub fn site_path(site: &str) -> (Kind, Vec<String>) {
    let mut kind = None;
    let path: Vec<String> = site
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match segment.rsplit_once('.') {
            Some((base, index)) if index.chars().all(|c| c.is_ascii_digit()) => base,
            _ => segment,
        })
        .filter(|segment| *segment != "do")
        .enumerate()
        .map(|(index, segment)| {
            if let Some(agent) = segment.strip_prefix("agent:") {
                kind.get_or_insert(Kind::Agent);
                return agent.to_string();
            }
            let segment_kind = call_kind(segment);
            if index == 0 {
                kind.get_or_insert(if segment.contains("__") {
                    segment_kind
                } else {
                    Kind::Plan
                });
            }
            segment
                .strip_prefix("plan__")
                .or_else(|| segment.strip_prefix("agent__"))
                .unwrap_or(segment)
                .to_string()
        })
        .collect();
    (kind.unwrap_or(Kind::Agent), path)
}

struct ModelSeen<'a> {
    site: &'a str,
    role: &'a str,
    decision: bool,
    model: &'a str,
    input: u64,
    output: u64,
    ms: u64,
    cost_micros: Option<u64>,
}

fn add_site(rows: &mut Vec<SiteRow>, seen: ModelSeen) {
    let (kind, path) = site_path(seen.site);
    let found = rows
        .iter_mut()
        .find(|row| row.path == path && row.role == seen.role && row.model == seen.model);
    let row = match found {
        Some(row) => row,
        None => {
            rows.push(SiteRow {
                kind,
                path,
                role: seen.role.to_string(),
                decision: seen.decision,
                model: seen.model.to_string(),
                calls: 0,
                input: 0,
                output: 0,
                ms: 0,
                cost_micros: None,
            });
            rows.last_mut().expect("a row was just pushed")
        }
    };
    row.calls += 1;
    row.input += seen.input;
    row.output += seen.output;
    row.ms += seen.ms;
    if let Some(cost) = seen.cost_micros {
        row.cost_micros = Some(row.cost_micros.unwrap_or(0) + cost);
    }
}

fn add_tool(rows: &mut Vec<ToolRow>, name: &str, failed: bool, ms: u64, cost: Option<u64>) {
    if name.starts_with("builtin__") || is_handoff_tool(name) {
        return;
    }
    let shown = name
        .strip_prefix("plan__")
        .or_else(|| name.strip_prefix("agent__"))
        .unwrap_or(name);
    let kind = call_kind(name);
    let row = match rows
        .iter_mut()
        .find(|row| row.kind == kind && row.name == shown)
    {
        Some(row) => row,
        None => {
            rows.push(ToolRow {
                kind,
                name: shown.to_string(),
                calls: 0,
                failed: 0,
                ms: 0,
                cost_micros: None,
            });
            rows.last_mut().expect("a row was just pushed")
        }
    };
    row.calls += 1;
    row.failed += usize::from(failed);
    row.ms += ms;
    if let Some(cost) = cost {
        row.cost_micros = Some(row.cost_micros.unwrap_or(0) + cost);
    }
}

fn nested_cost(calls: &[NestedCall]) -> Option<u64> {
    calls
        .iter()
        .filter_map(|call| match call {
            NestedCall::Model(model) => model.cost_micros,
            NestedCall::Tool { calls, .. } => nested_cost(calls),
        })
        .reduce(|sum, cost| sum + cost)
}

fn walk_nested(sites: &mut Vec<SiteRow>, tools: &mut Vec<ToolRow>, calls: &[NestedCall]) {
    for call in calls {
        match call {
            NestedCall::Model(model) => add_site(
                sites,
                ModelSeen {
                    site: &model.site,
                    role: &model.role,
                    decision: model.decision,
                    model: &model.model,
                    input: model.input_tokens,
                    output: model.output_tokens,
                    ms: model.ms,
                    cost_micros: model.cost_micros,
                },
            ),
            NestedCall::Tool {
                name,
                ms,
                failed,
                calls,
            } => {
                add_tool(tools, name, *failed, *ms, nested_cost(calls));
                walk_nested(sites, tools, calls);
            }
        }
    }
}

pub fn logs(blocks: &[Block]) -> (Vec<SiteRow>, Vec<ToolRow>) {
    let mut sites = Vec::new();
    let mut tools = Vec::new();
    let calls = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Agent { parts, .. } => Some(parts),
            _ => None,
        })
        .flatten()
        .filter_map(|part| match part {
            Part::Calls(calls) => Some(calls),
            _ => None,
        })
        .flatten();
    for call in calls {
        match call {
            Call::Model {
                site,
                role,
                decision,
                model,
                input,
                output,
                ms,
                cost_micros,
                ..
            } => add_site(
                &mut sites,
                ModelSeen {
                    site,
                    role: role.as_deref().unwrap_or(model),
                    decision: *decision,
                    model,
                    input: *input,
                    output: *output,
                    ms: ms.unwrap_or(0),
                    cost_micros: *cost_micros,
                },
            ),
            Call::Tool {
                name,
                state,
                ms,
                nested,
                ..
            } => {
                add_tool(
                    &mut tools,
                    name,
                    *state == ToolCallState::Failed,
                    ms.unwrap_or(0),
                    nested_cost(nested),
                );
                walk_nested(&mut sites, &mut tools, nested);
            }
        }
    }
    sites.sort_by(|a, b| {
        b.cost_micros
            .unwrap_or(0)
            .cmp(&a.cost_micros.unwrap_or(0))
            .then(b.ms.cmp(&a.ms))
    });
    tools.sort_by(|a, b| b.calls.cmp(&a.calls).then(b.ms.cmp(&a.ms)));
    (sites, tools)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::blocks::group;
    use loon_dive_ipc::{EntryView, NestedModel};

    fn decide(index: usize, cost: Option<u64>) -> NestedCall {
        NestedCall::Model(NestedModel {
            agent: "researcher".into(),
            site: format!("scored_search/rated/do.{index}/verdict"),
            role: "decider".into(),
            decision: true,
            model: "jev".into(),
            input_tokens: 480,
            output_tokens: 40,
            ms: 150,
            cost_micros: cost,
        })
    }

    fn model(cost: u64) -> EntryView {
        EntryView::Model {
            author: "researcher".into(),
            role: Some("chat".into()),
            decision: false,
            model: "opus".into(),
            input_tokens: 4000,
            output_tokens: 300,
            ms: Some(3000),
            cost_micros: Some(cost),
            at: None,
        }
    }

    fn tool(name: &str, state: ToolCallState, ms: u64, nested: Vec<NestedCall>) -> EntryView {
        EntryView::Tool {
            id: name.into(),
            author: "researcher".into(),
            name: name.into(),
            state,
            summary: String::new(),
            ms: Some(ms),
            card: None,
            nested,
            input: Vec::new(),
            error: None,
            output: Vec::new(),
        }
    }

    #[test]
    fn site_paths_drop_map_indexes_and_name_their_owner() {
        assert_eq!(
            site_path("scored_search/rated/do.12/verdict"),
            (
                Kind::Plan,
                vec!["scored_search".into(), "rated".into(), "verdict".into()]
            )
        );
        assert_eq!(
            site_path("agent:network_drafter/agent__tool_drafter"),
            (
                Kind::Agent,
                vec!["network_drafter".into(), "tool_drafter".into()]
            )
        );
        assert_eq!(
            site_path("agent:researcher"),
            (Kind::Agent, vec!["researcher".into()])
        );
    }

    #[test]
    fn model_calls_group_by_site_and_rank_by_cost_and_tools_by_calls() {
        let search = NestedCall::Tool {
            name: "user__searxng_search".into(),
            ms: 900,
            failed: true,
            calls: Vec::new(),
        };
        let reshape = NestedCall::Tool {
            name: "builtin__reshape".into(),
            ms: 1,
            failed: false,
            calls: Vec::new(),
        };
        let blocks = group(vec![
            model(13_000),
            tool(
                "plan__scored_search",
                ToolCallState::Failed,
                2000,
                vec![search, decide(0, Some(19)), decide(1, Some(19)), reshape],
            ),
            tool(
                "plan__scored_search",
                ToolCallState::Done,
                1500,
                vec![decide(0, None)],
            ),
            tool("user__fetch", ToolCallState::Done, 80, Vec::new()),
            model(12_000),
        ]);
        let (sites, tools) = logs(&blocks);
        let summary: Vec<(Vec<String>, &str, usize, Option<u64>)> = sites
            .iter()
            .map(|row| {
                (
                    row.path.clone(),
                    row.role.as_str(),
                    row.calls,
                    row.cost_micros,
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (vec!["researcher".into()], "chat", 2, Some(25_000)),
                (
                    vec!["scored_search".into(), "rated".into(), "verdict".into()],
                    "decider",
                    3,
                    Some(38)
                ),
            ]
        );
        let row = |kind, name: &str, calls, failed, ms, cost_micros| ToolRow {
            kind,
            name: name.into(),
            calls,
            failed,
            ms,
            cost_micros,
        };
        assert_eq!(
            tools,
            vec![
                row(Kind::Plan, "scored_search", 2, 1, 3500, Some(38)),
                row(Kind::Tool, "user__searxng_search", 1, 1, 900, None),
                row(Kind::Tool, "user__fetch", 1, 0, 80, None),
            ]
        );
    }
}
