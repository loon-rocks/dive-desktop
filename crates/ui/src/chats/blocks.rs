use loon_dive_ipc::{EntryView, ToolCallState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Tool {
        name: String,
        state: ToolCallState,
        summary: String,
        ms: Option<u64>,
    },
    Subagent {
        agent: String,
        finished: bool,
        steps: usize,
    },
    Model {
        role: Option<String>,
        decision: bool,
        model: String,
        input: u64,
        output: u64,
        ms: Option<u64>,
        cost_micros: Option<u64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Calls(Vec<Call>),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    User {
        text: String,
        sent: Option<i64>,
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
    pub failed: bool,
    pub ms: u64,
    pub label: String,
    pub shade: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleTime {
    pub role: String,
    pub decision: bool,
    pub models: Vec<String>,
    pub ms: u64,
    pub calls: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnStats {
    pub segments: Vec<Segment>,
    pub roles: Vec<RoleTime>,
    pub model_calls: usize,
    pub model_ms: u64,
    pub tool_calls: usize,
    pub tool_ms: u64,
    pub input: u64,
    pub output: u64,
    pub cost_micros: Option<u64>,
}

impl TurnStats {
    pub fn wall_ms(&self) -> u64 {
        self.model_ms + self.tool_ms
    }
}

fn flush_batch(stats: &mut TurnStats, batch: &mut Vec<(String, bool, u64)>) {
    if batch.is_empty() {
        return;
    }
    let ms = batch.iter().map(|(_, _, ms)| *ms).max().unwrap_or(0);
    let names: Vec<String> = batch
        .iter()
        .map(|(name, _, ms)| format!("{name} {}", duration(*ms)))
        .collect();
    stats.tool_ms += ms;
    stats.segments.push(Segment {
        model: false,
        failed: batch.iter().any(|(_, failed, _)| *failed),
        ms,
        label: names.join(" \u{b7} "),
        shade: 0,
    });
    batch.clear();
}

pub fn stats(parts: &[Part]) -> Option<TurnStats> {
    let mut stats = TurnStats {
        cost_micros: Some(0),
        ..TurnStats::default()
    };
    let mut batch: Vec<(String, bool, u64)> = Vec::new();
    for call in parts.iter().flat_map(|part| match part {
        Part::Calls(calls) => calls.as_slice(),
        Part::Text(_) => &[],
    }) {
        match call {
            Call::Model {
                role,
                decision,
                model,
                input,
                output,
                ms,
                cost_micros,
            } => {
                flush_batch(&mut stats, &mut batch);
                let ms = ms.unwrap_or(0);
                let name = role.clone().unwrap_or_else(|| model.clone());
                let shade = match stats.roles.iter().position(|seen| seen.role == name) {
                    Some(index) => index,
                    None => {
                        stats.roles.push(RoleTime {
                            role: name.clone(),
                            decision: *decision,
                            models: Vec::new(),
                            ms: 0,
                            calls: 0,
                        });
                        stats.roles.len() - 1
                    }
                };
                let entry = &mut stats.roles[shade];
                entry.ms += ms;
                entry.calls += 1;
                if !entry.models.contains(model) {
                    entry.models.push(model.clone());
                }
                stats.model_calls += 1;
                stats.model_ms += ms;
                stats.input += input;
                stats.output += output;
                stats.cost_micros = stats.cost_micros.zip(*cost_micros).map(|(a, b)| a + b);
                stats.segments.push(Segment {
                    model: true,
                    failed: false,
                    ms,
                    label: format!("{name} \u{b7} {model} \u{b7} {}", duration(ms)),
                    shade,
                });
            }
            Call::Tool {
                name, state, ms, ..
            } => {
                stats.tool_calls += 1;
                batch.push((
                    name.clone(),
                    *state == ToolCallState::Failed,
                    ms.unwrap_or(0),
                ));
            }
            Call::Subagent { .. } => {}
        }
    }
    flush_batch(&mut stats, &mut batch);
    (stats.model_calls > 0).then_some(stats)
}

pub fn has_calls(calls: &[Call]) -> bool {
    calls.iter().any(|call| !matches!(call, Call::Model { .. }))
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
    if value < 1.0 {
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

pub fn group(entries: Vec<EntryView>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for entry in entries {
        match entry {
            EntryView::User { text, at } => blocks.push(Block::User { text, sent: at }),
            EntryView::Model {
                author,
                role,
                decision,
                model,
                input_tokens,
                output_tokens,
                ms,
                cost_micros,
                at,
            } => {
                add_call(
                    &mut blocks,
                    &author,
                    Call::Model {
                        role,
                        decision,
                        model,
                        input: input_tokens,
                        output: output_tokens,
                        ms,
                        cost_micros,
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
                author,
                name,
                state,
                summary,
                ms,
                ..
            } => add_call(
                &mut blocks,
                &author,
                Call::Tool {
                    name,
                    state,
                    summary,
                    ms,
                },
            ),
            EntryView::Subagent {
                caller,
                agent,
                finished,
                steps,
            } => add_call(
                &mut blocks,
                &caller,
                Call::Subagent {
                    agent,
                    finished,
                    steps,
                },
            ),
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
            },
            said("release_notes", "second"),
        ]);
        assert_eq!(blocks.len(), 4, "{blocks:?}");
    }

    #[test]
    fn subagent_runs_join_the_callers_tool_card() {
        let blocks = group(vec![
            tool("release_notes", "a"),
            EntryView::Subagent {
                caller: "release_notes".into(),
                agent: "reviewer".into(),
                finished: true,
                steps: 2,
            },
        ]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(
            matches!(&parts[0], Part::Calls(calls) if matches!(&calls[1], Call::Subagent { agent, .. } if agent == "reviewer"))
        );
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
            decision: false,
            model: "haiku".into(),
            input_tokens: 1000,
            output_tokens: 50,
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
        }
    }

    #[test]
    fn a_turn_s_stats_add_model_calls_and_count_a_batch_of_tools_by_its_slowest_call() {
        let blocks = group(vec![
            EntryView::User {
                text: "q".into(),
                at: Some(20_000),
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
        assert_eq!(stats.cost_micros, Some(10_000));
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
            Part::Text(_) => panic!("{parts:?}"),
        }));
    }

    #[test]
    fn one_unpriced_model_call_hides_the_turn_s_cost() {
        let blocks = group(vec![model("a", 100, Some(5), 0), model("a", 100, None, 0)]);
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(stats(parts).unwrap().cost_micros, None);
        assert!(!has_calls(match &parts[0] {
            Part::Calls(calls) => calls,
            Part::Text(_) => panic!("{parts:?}"),
        }));
    }

    #[test]
    fn each_role_in_a_turn_gets_its_own_shade_and_time() {
        let call = |role: &str, model: &str, ms: u64| Call::Model {
            role: Some(role.into()),
            decision: false,
            model: model.into(),
            input: 1,
            output: 1,
            ms: Some(ms),
            cost_micros: None,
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
                    decision: false,
                    models: vec!["sonnet".into()],
                    ms: 1500,
                    calls: 2
                },
                RoleTime {
                    role: "drafter".into(),
                    decision: false,
                    models: vec!["haiku".into()],
                    ms: 300,
                    calls: 1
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
    fn durations_read_like_the_board() {
        assert_eq!(duration(60), "60ms");
        assert_eq!(duration(1400), "1.4s");
        assert_eq!(duration(76_600), "1m 16s");
    }
}
