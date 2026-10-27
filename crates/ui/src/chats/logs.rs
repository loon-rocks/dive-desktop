use super::blocks::call_kind;
use super::spans::Spans;
use crate::ds::Kind;
use loon_dive_ipc::{ModelType, SpanKind};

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

pub fn logs(spans: &Spans) -> (Vec<SiteRow>, Vec<ToolRow>) {
    let mut sites = Vec::new();
    let mut tools = Vec::new();
    for span in spans.all() {
        if span.is_root() || super::spans::is_handoff(span) {
            continue;
        }
        match &span.model {
            Some(model) => add_site(
                &mut sites,
                ModelSeen {
                    site: &model.site,
                    role: &model.role,
                    model_type: model.model_type,
                    model: &model.model,
                    input: model.input_tokens,
                    output: model.output_tokens,
                    image_tokens: model.image_tokens,
                    ms: span.ms().unwrap_or(0),
                    cost_micros: model.cost_micros,
                },
            ),
            None if span.kind == SpanKind::Model => {}
            None => add_tool(
                &mut tools,
                &span.name,
                span.failed,
                span.ms().unwrap_or(0),
                spans.cost_under(span),
            ),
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
    use loon_dive_ipc::{SpanModel, SpanView};

    fn span(id: &str, parent: Option<&str>, name: &str, kind: SpanKind, ms: u64) -> SpanView {
        SpanView {
            id: id.into(),
            trace: "t".into(),
            parent: parent.map(str::to_string),
            name: name.into(),
            kind,
            start_us: 0,
            end_us: Some(ms * 1000),
            failed: false,
            error: None,
            input: Vec::new(),
            output: Vec::new(),
            model: None,
            call_id: None,
            facts: Vec::new(),
        }
    }

    fn model(id: &str, parent: &str, site: &str, role: &str, cost: Option<u64>) -> SpanView {
        SpanView {
            model: Some(SpanModel {
                role: role.into(),
                model: if role == "chat" { "opus" } else { "jev" }.into(),
                model_type: if role == "chat" {
                    ModelType::Chat
                } else {
                    ModelType::Decision
                },
                site: site.into(),
                input_tokens: 480,
                output_tokens: 40,
                image_tokens: 0,
                cost_micros: cost,
                withheld: Vec::new(),
            }),
            ..span(id, Some(parent), id, SpanKind::Model, 150)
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
        let mut failed_search = span(
            "s1",
            Some("p1"),
            "user__searxng_search",
            SpanKind::Tool,
            900,
        );
        failed_search.failed = true;
        let mut failed_plan = span(
            "p1",
            Some("turn"),
            "plan__scored_search",
            SpanKind::Plan,
            2000,
        );
        failed_plan.failed = true;
        let spans = Spans::new(vec![
            span("turn", None, "researcher", SpanKind::Turn, 9000),
            model("m1", "turn", "agent:researcher", "chat", Some(13_000)),
            failed_plan,
            failed_search,
            model(
                "d1",
                "p1",
                "scored_search/rated/do.0/verdict",
                "decider",
                Some(19),
            ),
            model(
                "d2",
                "p1",
                "scored_search/rated/do.1/verdict",
                "decider",
                Some(19),
            ),
            span("r1", Some("p1"), "builtin__reshape", SpanKind::Tool, 1),
            span(
                "p2",
                Some("turn"),
                "plan__scored_search",
                SpanKind::Plan,
                1500,
            ),
            model(
                "d3",
                "p2",
                "scored_search/rated/do.0/verdict",
                "decider",
                None,
            ),
            span("f1", Some("turn"), "user__fetch", SpanKind::Tool, 80),
            span(
                "h1",
                Some("turn"),
                "transfer_to_reviewer",
                SpanKind::Tool,
                1,
            ),
            model("m2", "turn", "agent:researcher", "chat", Some(12_000)),
        ]);
        let (sites, tools) = logs(&spans);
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
