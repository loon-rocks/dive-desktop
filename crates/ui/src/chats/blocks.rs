use crate::ds::Kind;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{EntryView, NestedCall, ToolCallState, ToolCard, ValueField};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Tool {
        id: String,
        name: String,
        state: ToolCallState,
        summary: String,
        ms: Option<u64>,
        hidden: bool,
        nested: Vec<NestedCall>,
        input: Vec<ValueField>,
        error: Option<String>,
        output: Vec<ValueField>,
    },
    Model {
        site: String,
        role: Option<String>,
        model_type: ModelType,
        model: String,
        input: u64,
        output: u64,
        image_tokens: u64,
        ms: Option<u64>,
        cost_micros: Option<u64>,
        nested: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Subagent {
    pub agent: String,
    pub node: Option<String>,
    pub tools: Vec<(String, Option<bool>)>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub is_error: bool,
    pub seconds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Calls(Vec<Call>),
    Text(String),
    Card(ToolCard),
    Subagent(Subagent),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    User {
        text: String,
        sent: Option<i64>,
        images: Vec<String>,
    },
    Handoff {
        from: String,
        to: String,
        message: String,
        back: bool,
    },
    Agent {
        author: String,
        parts: Vec<Part>,
        done: Option<i64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub model: bool,
    pub kind: Kind,
    pub failed: bool,
    pub ms: u64,
    pub label: String,
    pub shade: usize,
    pub model_type: ModelType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleTime {
    pub role: String,
    pub model_type: ModelType,
    pub models: Vec<String>,
    pub ms: u64,
    pub calls: usize,
    pub cost_micros: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindTime {
    pub kind: Kind,
    pub ms: u64,
    pub calls: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnStats {
    pub kinds: Vec<KindTime>,
    pub segments: Vec<Segment>,
    pub roles: Vec<RoleTime>,
    pub model_calls: usize,
    pub nested_calls: usize,
    pub model_ms: u64,
    pub tool_calls: usize,
    pub tool_ms: u64,
    pub input: u64,
    pub output: u64,
    pub cost_micros: u64,
}

impl TurnStats {
    pub fn wall_ms(&self) -> u64 {
        self.model_ms + self.tool_ms
    }
}

pub fn call_kind(name: &str) -> Kind {
    if name.starts_with("plan__") {
        Kind::Plan
    } else if name.starts_with("agent__") {
        Kind::Agent
    } else {
        Kind::Tool
    }
}

fn kind_time(stats: &mut TurnStats, kind: Kind) -> &mut KindTime {
    let index = match stats.kinds.iter().position(|seen| seen.kind == kind) {
        Some(index) => index,
        None => {
            stats.kinds.push(KindTime {
                kind,
                ms: 0,
                calls: 0,
            });
            stats.kinds.len() - 1
        }
    };
    &mut stats.kinds[index]
}

fn flush_batch(stats: &mut TurnStats, batch: &mut Vec<(String, bool, u64)>) {
    if batch.is_empty() {
        return;
    }
    let ms = batch.iter().map(|(_, _, ms)| *ms).max().unwrap_or(0);
    let kind = batch
        .iter()
        .max_by_key(|(_, _, ms)| *ms)
        .map_or(Kind::Tool, |(name, _, _)| call_kind(name));
    kind_time(stats, kind).ms += ms;
    let names: Vec<String> = batch
        .iter()
        .map(|(name, _, ms)| format!("{name} {}", duration(*ms)))
        .collect();
    stats.tool_ms += ms;
    stats.segments.push(Segment {
        model: false,
        kind,
        failed: batch.iter().any(|(_, failed, _)| *failed),
        ms,
        label: names.join(" \u{b7} "),
        shade: 0,
        model_type: ModelType::Chat,
    });
    batch.clear();
}

struct ModelUse<'a> {
    role: &'a Option<String>,
    model_type: ModelType,
    model: &'a String,
    input: u64,
    output: u64,
    ms: u64,
    cost_micros: Option<u64>,
}

fn count_model(stats: &mut TurnStats, call: ModelUse) -> (String, usize) {
    let name = call.role.clone().unwrap_or_else(|| call.model.clone());
    let shade = match stats.roles.iter().position(|seen| seen.role == name) {
        Some(index) => index,
        None => {
            stats.roles.push(RoleTime {
                role: name.clone(),
                model_type: call.model_type,
                models: Vec::new(),
                ms: 0,
                calls: 0,
                cost_micros: 0,
            });
            stats.roles.len() - 1
        }
    };
    let entry = &mut stats.roles[shade];
    entry.ms += call.ms;
    entry.calls += 1;
    entry.cost_micros += call.cost_micros.unwrap_or(0);
    if !entry.models.contains(call.model) {
        entry.models.push(call.model.clone());
    }
    stats.input += call.input;
    stats.output += call.output;
    stats.cost_micros += call.cost_micros.unwrap_or(0);
    (name, shade)
}

fn count_nested(stats: &mut TurnStats, calls: &[NestedCall]) {
    for call in calls {
        match call {
            NestedCall::Model(model) => {
                stats.nested_calls += 1;
                count_model(
                    stats,
                    ModelUse {
                        role: &Some(model.role.clone()),
                        model_type: model.model_type,
                        model: &model.model,
                        input: model.input_tokens,
                        output: model.output_tokens,
                        ms: model.ms,
                        cost_micros: model.cost_micros,
                    },
                );
            }
            NestedCall::Tool { calls, .. } => count_nested(stats, calls),
        }
    }
}

pub fn stats(parts: &[Part]) -> Option<TurnStats> {
    let mut stats = TurnStats::default();
    let mut batch: Vec<(String, bool, u64)> = Vec::new();
    for call in parts.iter().flat_map(|part| match part {
        Part::Calls(calls) => calls.as_slice(),
        _ => &[],
    }) {
        match call {
            Call::Model {
                role,
                model_type,
                model,
                input,
                output,
                ms,
                cost_micros,
                nested,
                ..
            } => {
                if !nested {
                    flush_batch(&mut stats, &mut batch);
                }
                let ms = ms.unwrap_or(0);
                let (name, shade) = count_model(
                    &mut stats,
                    ModelUse {
                        role,
                        model_type: *model_type,
                        model,
                        input: *input,
                        output: *output,
                        ms,
                        cost_micros: *cost_micros,
                    },
                );
                if *nested {
                    stats.nested_calls += 1;
                    continue;
                }
                stats.model_calls += 1;
                stats.model_ms += ms;
                stats.segments.push(Segment {
                    model: true,
                    kind: Kind::Agent,
                    failed: false,
                    ms,
                    label: format!("{name} \u{b7} {model} \u{b7} {}", duration(ms)),
                    shade,
                    model_type: *model_type,
                });
            }
            Call::Tool {
                name,
                state,
                ms,
                nested,
                ..
            } => {
                stats.tool_calls += 1;
                kind_time(&mut stats, call_kind(name)).calls += 1;
                count_nested(&mut stats, nested);
                batch.push((
                    name.clone(),
                    *state == ToolCallState::Failed,
                    ms.unwrap_or(0),
                ));
            }
        }
    }
    flush_batch(&mut stats, &mut batch);
    (stats.model_calls > 0).then_some(stats)
}

pub fn has_calls(calls: &[Call]) -> bool {
    calls
        .iter()
        .any(|call| matches!(call, Call::Tool { hidden: false, .. }))
}

pub fn tokens(count: u64) -> String {
    if count < 1000 {
        count.to_string()
    } else {
        format!("{:.1}k", count as f64 / 1000.0)
    }
}

pub fn dollars(micros: u64) -> String {
    let value = micros as f64 / 1_000_000.0;
    if micros == 0 {
        "$0.000".to_string()
    } else if micros < 1000 {
        let shown = format!("${value:.4}");
        if shown == "$0.0000" {
            "<$0.0001".to_string()
        } else {
            shown
        }
    } else if value < 1.0 {
        format!("${value:.3}")
    } else {
        format!("${value:.2}")
    }
}

fn turn<'a>(blocks: &'a mut Vec<Block>, who: &str) -> &'a mut Vec<Part> {
    let open = matches!(blocks.last(), Some(Block::Agent { author, .. }) if author == who);
    if !open {
        blocks.push(Block::Agent {
            author: who.to_string(),
            parts: Vec::new(),
            done: None,
        });
    }
    match blocks.last_mut() {
        Some(Block::Agent { parts, .. }) => parts,
        _ => unreachable!("an agent turn was just pushed"),
    }
}

fn add_call(blocks: &mut Vec<Block>, who: &str, call: Call) {
    let parts = turn(blocks, who);
    if let Some(Part::Calls(calls)) = parts.last_mut() {
        calls.push(call);
    } else {
        parts.push(Part::Calls(vec![call]));
    }
}

pub fn is_handoff_tool(name: &str) -> bool {
    name.starts_with("transfer_to_") || name == "transfer_back"
}

pub fn is_subagent_tool(name: &str) -> bool {
    name.starts_with("agent__")
}

pub fn group(entries: Vec<EntryView>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for entry in entries {
        match entry {
            EntryView::User { text, at, images } => blocks.push(Block::User {
                text,
                sent: at,
                images,
            }),
            EntryView::Model {
                author,
                role,
                model_type,
                model,
                input_tokens,
                output_tokens,
                image_tokens,
                ms,
                cost_micros,
                at,
            } => {
                add_call(
                    &mut blocks,
                    &author,
                    Call::Model {
                        site: format!("agent:{author}"),
                        role,
                        model_type,
                        model,
                        input: input_tokens,
                        output: output_tokens,
                        image_tokens,
                        ms,
                        cost_micros,
                        nested: false,
                    },
                );
                if let Some(Block::Agent { done, .. }) = blocks.last_mut() {
                    *done = at.max(*done);
                }
            }
            EntryView::Handoff {
                from,
                to,
                message,
                back,
            } => blocks.push(Block::Handoff {
                from,
                to,
                message,
                back,
            }),
            EntryView::Tool { name, .. } if is_handoff_tool(&name) => {}
            EntryView::Tool {
                id,
                author,
                name,
                state,
                summary,
                ms,
                card,
                nested,
                input,
                error,
                output,
            } => {
                let hidden = is_subagent_tool(&name);
                add_call(
                    &mut blocks,
                    &author,
                    Call::Tool {
                        id,
                        name,
                        state,
                        summary,
                        ms,
                        hidden,
                        nested,
                        input,
                        error,
                        output,
                    },
                );
                if let Some(card) = card {
                    let part = match card {
                        ToolCard::Reply { text } if text.trim().is_empty() => continue,
                        ToolCard::Reply { text } => Part::Text(text),
                        card => Part::Card(card),
                    };
                    turn(&mut blocks, &author).push(part);
                }
            }
            EntryView::Subagent {
                caller,
                agent,
                node,
                tools,
                status,
                summary,
                is_error,
                seconds,
                ..
            } => turn(&mut blocks, &caller).push(Part::Subagent(Subagent {
                agent,
                node,
                tools,
                status,
                summary,
                is_error,
                seconds: seconds.or(Some(0.0)),
            })),
            EntryView::Agent { author, text } => turn(&mut blocks, &author).push(Part::Text(text)),
        }
    }
    started(&mut blocks);
    blocks
}

fn started(blocks: &mut [Block]) {
    for index in 0..blocks.len() {
        let Block::User { sent: Some(at), .. } = &blocks[index] else {
            continue;
        };
        let at = *at;
        let wall: u64 = blocks[index + 1..]
            .iter()
            .take_while(|block| !matches!(block, Block::User { .. }))
            .filter_map(|block| match block {
                Block::Agent { parts, .. } => stats(parts).map(|stats| stats.wall_ms()),
                _ => None,
            })
            .sum();
        if let Block::User { sent, .. } = &mut blocks[index] {
            *sent = Some(at - wall as i64);
        }
    }
}

pub fn duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{}m {}s", ms / 60_000, (ms % 60_000) / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(author: &str, name: &str) -> EntryView {
        EntryView::Tool {
            id: name.into(),
            author: author.into(),
            name: name.into(),
            state: ToolCallState::Done,
            summary: String::new(),
            ms: None,
            card: None,
            nested: Vec::new(),
            input: Vec::new(),
            error: None,
            output: Vec::new(),
        }
    }

    fn said(author: &str, text: &str) -> EntryView {
        EntryView::Agent {
            author: author.into(),
            text: text.into(),
        }
    }

    #[test]
    fn one_agent_s_text_and_tool_calls_stay_in_one_turn_in_order() {
        let blocks = group(vec![
            EntryView::User {
                text: "hi".into(),
                at: None,
                images: Vec::new(),
            },
            said("triage", "Let me look."),
            tool("triage", "a"),
            tool("triage", "b"),
            said("triage", "done"),
        ]);
        assert_eq!(blocks.len(), 2);
        let Block::Agent { author, parts, .. } = &blocks[1] else {
            panic!("{blocks:?}");
        };
        assert_eq!(author, "triage");
        assert!(matches!(&parts[0], Part::Text(text) if text == "Let me look."));
        assert!(matches!(&parts[1], Part::Calls(calls) if calls.len() == 2));
        assert!(matches!(&parts[2], Part::Text(text) if text == "done"));
    }

    #[test]
    fn a_new_author_or_a_user_message_starts_a_new_turn() {
        let blocks = group(vec![
            said("triage", "first"),
            tool("release_notes", "b"),
            EntryView::User {
                text: "ok".into(),
                at: None,
                images: Vec::new(),
            },
            said("release_notes", "second"),
        ]);
        assert_eq!(blocks.len(), 4, "{blocks:?}");
    }

    #[test]
    fn subagent_runs_are_blocks_in_the_callers_turn() {
        let blocks = group(vec![
            tool("release_notes", "a"),
            EntryView::Subagent {
                caller: "release_notes".into(),
                agent: "reviewer".into(),
                finished: true,
                steps: 2,
                node: None,
                tools: vec![("git_log".into(), Some(true))],
                status: None,
                summary: Some("Looks fine.".into()),
                is_error: false,
                seconds: Some(1.5),
            },
        ]);
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(matches!(&parts[0], Part::Calls(calls) if calls.len() == 1));
        assert!(
            matches!(&parts[1], Part::Subagent(run) if run.agent == "reviewer" && run.seconds == Some(1.5))
        );
    }

    #[test]
    fn tool_cards_follow_their_call_and_replies_read_as_text() {
        let card = |id: &str, card: ToolCard| EntryView::Tool {
            id: id.into(),
            author: "network_drafter".into(),
            name: "workbench__set_interview".into(),
            state: ToolCallState::Done,
            summary: String::new(),
            ms: None,
            card: Some(card),
            nested: Vec::new(),
            input: Vec::new(),
            error: None,
            output: Vec::new(),
        };
        let interview = ToolCard::Interview {
            intro: "My read.".into(),
            confidence: 70,
            missing: "auth".into(),
            question: "Auth?".into(),
            guess: "None".into(),
        };
        let blocks = group(vec![
            card("a", interview.clone()),
            card(
                "b",
                ToolCard::Reply {
                    text: "Two designs.".into(),
                },
            ),
        ]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(matches!(&parts[0], Part::Calls(calls) if calls.len() == 1));
        assert_eq!(parts[1], Part::Card(interview));
        assert!(matches!(&parts[2], Part::Calls(calls) if calls.len() == 1));
        assert_eq!(parts[3], Part::Text("Two designs.".into()));
    }

    #[test]
    fn handoff_tool_calls_are_left_to_the_handoff_divider() {
        let blocks = group(vec![
            tool("triage", "transfer_to_release_notes"),
            EntryView::Handoff {
                from: "triage".into(),
                to: "release_notes".into(),
                message: String::new(),
                back: false,
            },
            tool("release_notes", "transfer_back"),
        ]);
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        assert!(matches!(blocks[0], Block::Handoff { .. }));
    }

    fn model(author: &str, ms: u64, cost: Option<u64>, at: i64) -> EntryView {
        EntryView::Model {
            author: author.into(),
            role: Some("chat".into()),
            model_type: ModelType::Chat,
            model: "haiku".into(),
            input_tokens: 1000,
            output_tokens: 50,
            image_tokens: 0,
            ms: Some(ms),
            cost_micros: cost,
            at: Some(at),
        }
    }

    fn timed(name: &str, ms: u64, state: ToolCallState) -> EntryView {
        EntryView::Tool {
            id: name.into(),
            author: "researcher".into(),
            name: name.into(),
            state,
            summary: String::new(),
            ms: Some(ms),
            card: None,
            nested: Vec::new(),
            input: Vec::new(),
            error: None,
            output: Vec::new(),
        }
    }

    #[test]
    fn a_turn_s_stats_add_model_calls_and_count_a_batch_of_tools_by_its_slowest_call() {
        let blocks = group(vec![
            EntryView::User {
                text: "q".into(),
                at: Some(20_000),
                images: Vec::new(),
            },
            model("researcher", 1400, Some(3000), 20_000),
            timed("search", 900, ToolCallState::Done),
            timed("fetch", 3800, ToolCallState::Failed),
            model("researcher", 2600, Some(7000), 20_000),
            said("researcher", "done"),
        ]);
        let Block::User { sent, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(*sent, Some(20_000 - 7_800));
        let Block::Agent { parts, done, .. } = &blocks[1] else {
            panic!("{blocks:?}");
        };
        assert_eq!(*done, Some(20_000));
        let stats = stats(parts).unwrap();
        assert_eq!((stats.model_calls, stats.model_ms), (2, 4000));
        assert_eq!((stats.tool_calls, stats.tool_ms), (2, 3800));
        assert_eq!(stats.cost_micros, 10_000);
        assert_eq!((stats.input, stats.output), (2000, 100));
        let shape: Vec<(bool, bool, u64)> = stats
            .segments
            .iter()
            .map(|segment| (segment.model, segment.failed, segment.ms))
            .collect();
        assert_eq!(
            shape,
            vec![
                (true, false, 1400),
                (false, true, 3800),
                (true, false, 2600)
            ]
        );
        assert!(has_calls(match &parts[0] {
            Part::Calls(calls) => calls,
            _ => panic!("{parts:?}"),
        }));
    }

    #[test]
    fn unpriced_model_calls_leave_the_known_cost_standing() {
        let blocks = group(vec![model("a", 100, Some(5), 0), model("a", 100, None, 0)]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(stats(parts).unwrap().cost_micros, 5);
        assert!(!has_calls(match &parts[0] {
            Part::Calls(calls) => calls,
            _ => panic!("{parts:?}"),
        }));
    }

    #[test]
    fn nested_model_calls_count_in_the_totals_but_not_the_waterfall() {
        let mut builder = tool("network_drafter", "agent__tool_drafter");
        if let EntryView::Tool { ms, nested, .. } = &mut builder {
            *ms = Some(4000);
            *nested = vec![NestedCall::Model(loon_dive_ipc::NestedModel {
                agent: "tool_drafter".into(),
                site: "agent:network_drafter/agent__tool_drafter".into(),
                role: "drafter".into(),
                model_type: ModelType::Chat,
                model: "sonnet".into(),
                input_tokens: 800,
                output_tokens: 50,
                image_tokens: 0,
                ms: 1500,
                cost_micros: Some(20),
            })];
        }
        let blocks = group(vec![model("network_drafter", 1000, Some(10), 0), builder]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        let Part::Calls(calls) = &parts[0] else {
            panic!("{parts:?}");
        };
        assert!(
            !has_calls(calls),
            "a builder call alone draws no call group"
        );
        let stats = stats(parts).unwrap();
        assert_eq!((stats.model_calls, stats.nested_calls), (1, 1));
        assert_eq!(stats.wall_ms(), 5000);
        assert_eq!(stats.cost_micros, 30);
        assert_eq!(stats.segments.len(), 2);
        let drafter = stats
            .roles
            .iter()
            .find(|role| role.role == "drafter")
            .unwrap();
        assert_eq!((drafter.calls, drafter.ms), (1, 1500));
    }

    #[test]
    fn model_calls_inside_nested_tools_count_toward_the_turn() {
        let judge = |cost| {
            NestedCall::Model(loon_dive_ipc::NestedModel {
                agent: "chat".into(),
                site: "plan/rated/do.0/verdict".into(),
                role: "judge".into(),
                model_type: ModelType::Decision,
                model: "haiku".into(),
                input_tokens: 100,
                output_tokens: 5,
                image_tokens: 0,
                ms: 300,
                cost_micros: cost,
            })
        };
        let mut plan = tool("chat", "plan__scored_search");
        if let EntryView::Tool { ms, nested, .. } = &mut plan {
            *ms = Some(2000);
            *nested = vec![
                NestedCall::Tool {
                    name: "user__search".into(),
                    ms: 900,
                    failed: false,
                    calls: vec![judge(Some(7)), judge(None)],
                },
                judge(Some(3)),
            ];
        }
        let blocks = group(vec![model("chat", 1000, Some(10), 0), plan]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        let stats = stats(parts).unwrap();
        assert_eq!(
            (stats.model_calls, stats.nested_calls, stats.tool_calls),
            (1, 3, 1)
        );
        assert_eq!(stats.cost_micros, 20);
        assert_eq!(stats.wall_ms(), 3000);
        let judge = stats
            .roles
            .iter()
            .find(|role| role.role == "judge")
            .unwrap();
        assert_eq!(
            (judge.calls, judge.ms, judge.model_type),
            (3, 900, ModelType::Decision)
        );
    }

    #[test]
    fn each_role_in_a_turn_gets_its_own_shade_and_time() {
        let call = |role: &str, model: &str, ms: u64| Call::Model {
            site: "chat".into(),
            role: Some(role.into()),
            model_type: ModelType::Chat,
            model: model.into(),
            input: 1,
            output: 1,
            image_tokens: 0,
            ms: Some(ms),
            cost_micros: None,
            nested: false,
        };
        let stats = stats(&[Part::Calls(vec![
            call("chat", "sonnet", 1000),
            call("drafter", "haiku", 300),
            call("chat", "sonnet", 500),
        ])])
        .unwrap();
        let shades: Vec<usize> = stats.segments.iter().map(|segment| segment.shade).collect();
        assert_eq!(shades, vec![0, 1, 0]);
        assert_eq!(
            stats.roles,
            vec![
                RoleTime {
                    role: "chat".into(),
                    model_type: ModelType::Chat,
                    models: vec!["sonnet".into()],
                    ms: 1500,
                    calls: 2,
                    cost_micros: 0
                },
                RoleTime {
                    role: "drafter".into(),
                    model_type: ModelType::Chat,
                    models: vec!["haiku".into()],
                    ms: 300,
                    calls: 1,
                    cost_micros: 0
                },
            ]
        );
    }

    #[test]
    fn tokens_and_dollars_read_like_the_board() {
        assert_eq!(tokens(610), "610");
        assert_eq!(tokens(14_100), "14.1k");
        assert_eq!(dollars(14_000), "$0.014");
        assert_eq!(dollars(2_500_000), "$2.50");
    }

    #[test]
    fn dollars_under_a_tenth_of_a_cent_never_look_free() {
        assert_eq!(dollars(0), "$0.000");
        assert_eq!(dollars(19), "<$0.0001");
        assert_eq!(dollars(380), "$0.0004");
        assert_eq!(dollars(1500), "$0.002");
        assert_eq!(dollars(2_500_000), "$2.50");
    }

    #[test]
    fn durations_read_like_the_board() {
        assert_eq!(duration(60), "60ms");
        assert_eq!(duration(1400), "1.4s");
        assert_eq!(duration(76_600), "1m 16s");
    }
}
