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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Calls(Vec<Call>),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    User(String),
    Handoff {
        from: String,
        to: String,
        message: String,
        back: bool,
    },
    Agent {
        author: String,
        parts: Vec<Part>,
    },
}

fn turn<'a>(blocks: &'a mut Vec<Block>, who: &str) -> &'a mut Vec<Part> {
    let open = matches!(blocks.last(), Some(Block::Agent { author, .. }) if author == who);
    if !open {
        blocks.push(Block::Agent {
            author: who.to_string(),
            parts: Vec::new(),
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
            EntryView::User { text } => blocks.push(Block::User(text)),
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
    blocks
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
            EntryView::User { text: "hi".into() },
            said("triage", "Let me look."),
            tool("triage", "a"),
            tool("triage", "b"),
            said("triage", "done"),
        ]);
        assert_eq!(blocks.len(), 2);
        let Block::Agent { author, parts } = &blocks[1] else {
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
            EntryView::User { text: "ok".into() },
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

    #[test]
    fn durations_read_like_the_board() {
        assert_eq!(duration(60), "60ms");
        assert_eq!(duration(1400), "1.4s");
        assert_eq!(duration(76_600), "1m 16s");
    }
}
