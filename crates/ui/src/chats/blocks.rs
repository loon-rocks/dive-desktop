use super::spans::Spans;
use crate::ds::Kind;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{EntryView, SpanView, ToolCallState, ToolCard, ValueField};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Tool {
        id: String,
        name: String,
        state: ToolCallState,
        summary: String,
        ms: Option<u64>,
        span: Option<String>,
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
        span: Option<String>,
    },
}

impl Call {
    pub fn span(&self) -> Option<&str> {
        match self {
            Call::Tool { span, .. } | Call::Model { span, .. } => span.as_deref(),
        }
    }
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
    Failed(String),
    SignIn(String),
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

pub fn tops<'a>(parts: &[Part], spans: &'a Spans) -> Vec<&'a SpanView> {
    parts
        .iter()
        .flat_map(|part| match part {
            Part::Calls(calls) => calls.as_slice(),
            _ => &[],
        })
        .filter_map(|call| call.span().and_then(|id| spans.get(id)))
        .collect()
}

pub fn stats(parts: &[Part], spans: &Spans) -> Option<TurnStats> {
    super::spans::stats(spans, &tops(parts, spans))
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

pub fn group(spans: &Spans, entries: Vec<EntryView>) -> Vec<Block> {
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
                span,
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
                        span,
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
                span,
                input,
                error,
                needs_sign_in,
                output,
            } => {
                add_call(
                    &mut blocks,
                    &author,
                    Call::Tool {
                        id,
                        name,
                        state,
                        summary,
                        ms,
                        span,
                        input,
                        error,
                        output,
                    },
                );
                if let Some(server) = needs_sign_in {
                    let parts = turn(&mut blocks, &author);
                    if !parts
                        .iter()
                        .any(|part| matches!(part, Part::SignIn(named) if named == &server))
                    {
                        parts.push(Part::SignIn(server));
                    }
                }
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
            EntryView::Failed { author, error } => {
                turn(&mut blocks, &author).push(Part::Failed(error))
            }
        }
    }
    started(&mut blocks, spans);
    blocks
}

fn started(blocks: &mut [Block], spans: &Spans) {
    for index in 0..blocks.len() {
        if !matches!(blocks[index], Block::User { sent: Some(_), .. }) {
            continue;
        }
        let began = blocks[index + 1..]
            .iter()
            .take_while(|block| !matches!(block, Block::User { .. }))
            .filter_map(|block| match block {
                Block::Agent { parts, .. } => Some(parts),
                _ => None,
            })
            .flat_map(|parts| tops(parts, spans))
            .filter_map(|span| spans.root_of(&span.id))
            .map(|root| (root.start_us / 1000) as i64)
            .min();
        if let (Block::User { sent, .. }, Some(began)) = (&mut blocks[index], began) {
            *sent = Some(began);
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
            span: None,
            input: Vec::new(),
            error: None,
            needs_sign_in: None,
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
    fn calls_that_need_sign_in_add_one_sign_in_card_per_server() {
        let needs = |id: &str| {
            let mut call = tool("chat", id);
            if let EntryView::Tool {
                state,
                error,
                needs_sign_in,
                ..
            } = &mut call
            {
                *state = ToolCallState::Failed;
                *error = Some("mcp server 'linear' needs sign-in".into());
                *needs_sign_in = Some("linear".into());
            }
            call
        };
        let blocks = group(
            &Spans::default(),
            vec![needs("linear__list_issues"), needs("linear__get_issue")],
        );
        let Some(Block::Agent { parts, .. }) = blocks.last() else {
            panic!("expected an agent turn");
        };
        let sign_ins: Vec<&str> = parts
            .iter()
            .filter_map(|part| match part {
                Part::SignIn(server) => Some(server.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(sign_ins, vec!["linear"]);
    }

    #[test]
    fn a_saved_error_ends_its_agent_s_turn() {
        let blocks = group(
            &Spans::default(),
            vec![
                tool("network_editor", "test_network"),
                EntryView::Failed {
                    author: "network_editor".into(),
                    error: "provider returned 400".into(),
                },
            ],
        );
        let [Block::Agent { parts, .. }] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert!(
            matches!(parts.last(), Some(Part::Failed(error)) if error == "provider returned 400")
        );
    }

    #[test]
    fn one_agent_s_text_and_tool_calls_stay_in_one_turn_in_order() {
        let blocks = group(
            &Spans::default(),
            vec![
                EntryView::User {
                    text: "hi".into(),
                    at: None,
                    images: Vec::new(),
                },
                said("triage", "Let me look."),
                tool("triage", "a"),
                tool("triage", "b"),
                said("triage", "done"),
            ],
        );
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
        let blocks = group(
            &Spans::default(),
            vec![
                said("triage", "first"),
                tool("release_notes", "b"),
                EntryView::User {
                    text: "ok".into(),
                    at: None,
                    images: Vec::new(),
                },
                said("release_notes", "second"),
            ],
        );
        assert_eq!(blocks.len(), 4, "{blocks:?}");
    }

    #[test]
    fn subagent_runs_are_blocks_in_the_callers_turn() {
        let blocks = group(
            &Spans::default(),
            vec![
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
            ],
        );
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
            span: None,
            input: Vec::new(),
            error: None,
            needs_sign_in: None,
            output: Vec::new(),
        };
        let interview = ToolCard::Interview {
            intro: "My read.".into(),
            confidence: 70,
            missing: "auth".into(),
            question: "Auth?".into(),
            guess: "None".into(),
        };
        let blocks = group(
            &Spans::default(),
            vec![
                card("a", interview.clone()),
                card(
                    "b",
                    ToolCard::Reply {
                        text: "Two designs.".into(),
                    },
                ),
            ],
        );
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
        let blocks = group(
            &Spans::default(),
            vec![
                tool("triage", "transfer_to_release_notes"),
                EntryView::Handoff {
                    from: "triage".into(),
                    to: "release_notes".into(),
                    message: String::new(),
                    back: false,
                },
                tool("release_notes", "transfer_back"),
            ],
        );
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        assert!(matches!(blocks[0], Block::Handoff { .. }));
    }

    #[test]
    fn a_user_message_was_sent_when_its_turn_began_and_calls_point_at_their_spans() {
        let span = |id: &str, parent: Option<&str>, kind, from: u64, to: u64| SpanView {
            id: id.into(),
            trace: "t".into(),
            parent: parent.map(str::to_string),
            name: id.into(),
            kind,
            start_us: from * 1000,
            end_us: Some(to * 1000),
            failed: false,
            error: None,
            input: Vec::new(),
            output: Vec::new(),
            model: None,
            call_id: None,
            facts: Vec::new(),
        };
        use loon_dive_ipc::SpanKind;
        let spans = Spans::new(vec![
            span("turn", None, SpanKind::Turn, 12_200, 20_000),
            span("round", Some("turn"), SpanKind::Model, 12_200, 13_600),
            span("search", Some("turn"), SpanKind::Tool, 13_600, 14_500),
        ]);
        let mut search = tool("researcher", "search");
        if let EntryView::Tool { span, .. } = &mut search {
            *span = Some("search".into());
        }
        let blocks = group(
            &spans,
            vec![
                EntryView::User {
                    text: "q".into(),
                    at: Some(20_000),
                    images: Vec::new(),
                },
                EntryView::Model {
                    author: "researcher".into(),
                    role: Some("chat".into()),
                    model_type: ModelType::Chat,
                    model: "haiku".into(),
                    input_tokens: 1000,
                    output_tokens: 50,
                    image_tokens: 0,
                    ms: Some(1400),
                    cost_micros: None,
                    at: Some(20_000),
                    span: Some("round".into()),
                },
                search,
                said("researcher", "done"),
            ],
        );
        let Block::User { sent, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(*sent, Some(12_200));
        let Block::Agent { parts, .. } = &blocks[1] else {
            panic!("{blocks:?}");
        };
        let ids: Vec<&str> = tops(parts, &spans)
            .iter()
            .map(|span| span.id.as_str())
            .collect();
        assert_eq!(ids, ["round", "search"]);
        let stats = stats(parts, &spans).unwrap();
        assert_eq!(stats.wall_ms(), 2300);
    }

    #[test]
    fn subagent_tool_calls_are_rows_like_any_other_call() {
        let blocks = group(
            &Spans::default(),
            vec![tool("network_drafter", "agent__tool_drafter")],
        );
        let Block::Agent { parts, .. } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(matches!(&parts[0], Part::Calls(calls) if calls.len() == 1));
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
