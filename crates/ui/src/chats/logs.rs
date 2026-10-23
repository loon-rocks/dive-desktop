use super::blocks::{call_kind, Block, Call, Part};
use crate::ds::Kind;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{NestedCall, ToolCallState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteRow {
    pub kind: Kind,
    pub path: Vec<String>,
    pub role: String,
    pub model_type: ModelType,
    pub model: String,
    pub calls: usize,
    pub input: u64,
    pub output: u64,
    pub image_tokens: u64,
    pub ms: u64,
    pub cost_micros: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    Sites,
    Roles,
    Models,
}

impl Grouping {
    pub const ALL: [Grouping; 3] = [Grouping::Sites, Grouping::Roles, Grouping::Models];

    pub fn label(self) -> &'static str {
        match self {
            Grouping::Sites => "Call sites",
            Grouping::Roles => "Roles",
            Grouping::Models => "Models",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupChild {
    pub kind: Option<Kind>,
    pub model_type: ModelType,
    pub label: String,
    pub calls: usize,
    pub cost_micros: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    pub model_type: ModelType,
    pub title: String,
    pub sub: String,
    pub calls: usize,
    pub input: u64,
    pub output: u64,
    pub image_tokens: u64,
    pub ms: u64,
    pub cost_micros: Option<u64>,
    pub children: Vec<GroupChild>,
}

fn add_cost(total: &mut Option<u64>, cost: Option<u64>) {
    if let Some(cost) = cost {
        *total = Some(total.unwrap_or(0) + cost);
    }
}

pub fn grouped(rows: &[SiteRow], by: Grouping) -> Vec<GroupRow> {
    let mut groups: Vec<GroupRow> = Vec::new();
    for row in rows {
        let (title, sub, child) = match by {
            Grouping::Sites => continue,
            Grouping::Roles => (
                row.role.clone(),
                row.model.clone(),
                GroupChild {
                    kind: Some(row.kind),
                    model_type: row.model_type,
                    label: row.path.join(" \u{203a} "),
                    calls: row.calls,
                    cost_micros: row.cost_micros,
                },
            ),
            Grouping::Models => (
                row.model.clone(),
                String::new(),
                GroupChild {
                    kind: None,
                    model_type: row.model_type,
                    label: row.role.clone(),
                    calls: row.calls,
                    cost_micros: row.cost_micros,
                },
            ),
        };
        let group = match groups.iter_mut().position(|group| group.title == title) {
            Some(index) => &mut groups[index],
            None => {
                groups.push(GroupRow {
                    model_type: row.model_type,
                    title: title.clone(),
                    sub: String::new(),
                    calls: 0,
                    input: 0,
                    output: 0,
                    image_tokens: 0,
                    ms: 0,
                    cost_micros: None,
                    children: Vec::new(),
                });
                groups.last_mut().expect("a group was just pushed")
            }
        };
        if !sub.is_empty() && !group.sub.split(", ").any(|seen| seen == sub) {
            if !group.sub.is_empty() {
                group.sub.push_str(", ");
            }
            group.sub.push_str(&sub);
        }
        group.calls += row.calls;
        group.input += row.input;
        group.output += row.output;
        group.image_tokens += row.image_tokens;
        group.ms += row.ms;
        add_cost(&mut group.cost_micros, row.cost_micros);
        match group
            .children
            .iter_mut()
            .find(|seen| seen.label == child.label)
        {
            Some(seen) => {
                seen.calls += child.calls;
                add_cost(&mut seen.cost_micros, child.cost_micros);
            }
            None => group.children.push(child),
        }
    }
    groups.sort_by(|a, b| {
        b.cost_micros
            .unwrap_or(0)
            .cmp(&a.cost_micros.unwrap_or(0))
            .then(b.calls.cmp(&a.calls))
    });
    groups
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
    model_type: ModelType,
    model: &'a str,
    input: u64,
    output: u64,
    image_tokens: u64,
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
                model_type: seen.model_type,
                model: seen.model.to_string(),
                calls: 0,
                input: 0,
                output: 0,
                image_tokens: 0,
                ms: 0,
                cost_micros: None,
            });
            rows.last_mut().expect("a row was just pushed")
        }
    };
    row.calls += 1;
    row.input += seen.input;
    row.output += seen.output;
    row.image_tokens += seen.image_tokens;
    row.ms += seen.ms;
    if let Some(cost) = seen.cost_micros {
        row.cost_micros = Some(row.cost_micros.unwrap_or(0) + cost);
    }
}

fn add_tool(rows: &mut Vec<ToolRow>, name: &str, failed: bool, ms: u64, cost: Option<u64>) {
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
                    model_type: model.model_type,
                    model: &model.model,
                    input: model.input_tokens,
                    output: model.output_tokens,
                    image_tokens: model.image_tokens,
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
                model_type,
                model,
                input,
                output,
                image_tokens,
                ms,
                cost_micros,
                ..
            } => add_site(
                &mut sites,
                ModelSeen {
                    site,
                    role: role.as_deref().unwrap_or(model),
                    model_type: *model_type,
                    model,
                    input: *input,
                    output: *output,
                    image_tokens: *image_tokens,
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
            model_type: ModelType::Decision,
            model: "jev".into(),
            input_tokens: 480,
            output_tokens: 40,
            image_tokens: 0,
            ms: 150,
            cost_micros: cost,
        })
    }

    fn model(cost: u64) -> EntryView {
        EntryView::Model {
            author: "researcher".into(),
            role: Some("chat".into()),
            model_type: ModelType::Chat,
            model: "opus".into(),
            input_tokens: 4000,
            output_tokens: 300,
            image_tokens: 0,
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
    fn model_calls_group_by_site_and_rank_by_cost_and_every_tool_by_calls() {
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
                row(Kind::Tool, "builtin__reshape", 1, 0, 1, None),
            ]
        );
    }

    fn site(path: &str, role: &str, model_type: ModelType, model: &str, cost: u64) -> SiteRow {
        SiteRow {
            kind: Kind::Agent,
            path: path.split(' ').map(str::to_string).collect(),
            role: role.to_string(),
            model_type,
            model: model.to_string(),
            calls: 1,
            input: 10,
            output: 2,
            image_tokens: if model_type == ModelType::Image {
                1290
            } else {
                0
            },
            ms: 100,
            cost_micros: Some(cost),
        }
    }

    #[test]
    fn model_calls_group_by_role_or_by_model_with_what_used_them_underneath() {
        let rows = vec![
            site("front", "chat", ModelType::Chat, "sonnet", 280),
            site(
                "front generate_image",
                "hero_art",
                ModelType::Image,
                "pro-image",
                240,
            ),
            site(
                "front generate_image",
                "image",
                ModelType::Image,
                "nano",
                120,
            ),
            site("site_review", "planner", ModelType::Chat, "sonnet", 50),
            site("site_review", "decider", ModelType::Decision, "jev", 20),
        ];
        let roles = grouped(&rows, Grouping::Roles);
        assert_eq!(
            roles
                .iter()
                .map(|g| (g.title.as_str(), g.sub.as_str()))
                .collect::<Vec<_>>(),
            [
                ("chat", "sonnet"),
                ("hero_art", "pro-image"),
                ("image", "nano"),
                ("planner", "sonnet"),
                ("decider", "jev")
            ]
        );
        assert_eq!(roles[1].children[0].label, "front \u{203a} generate_image");
        assert_eq!(roles[1].image_tokens, 1290);

        let models = grouped(&rows, Grouping::Models);
        assert_eq!(
            models
                .iter()
                .map(|g| (g.title.as_str(), g.cost_micros))
                .collect::<Vec<_>>(),
            [
                ("sonnet", Some(330)),
                ("pro-image", Some(240)),
                ("nano", Some(120)),
                ("jev", Some(20))
            ]
        );
        assert_eq!(
            models[0]
                .children
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            ["chat", "planner"]
        );
        assert_eq!(models[0].calls, 2);
        assert!(grouped(&rows, Grouping::Sites).is_empty());
    }
}
