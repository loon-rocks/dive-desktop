use crate::chats::blocks::is_handoff_tool;
use crate::shell::ask::{fields, Field};
use loon_dive_ipc::RunEvent;

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Text(String),
    Tool {
        name: String,
        state: ToolState,
        ms: Option<u64>,
    },
    Note(String),
    Handoff {
        from: String,
        to: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: u64,
    pub prompt: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub run_id: Option<u64>,
    pub lines: Vec<Line>,
    pub question: Option<Question>,
    pub finished: bool,
}

impl Transcript {
    pub fn apply(&mut self, event: RunEvent) {
        match event {
            RunEvent::TextDelta { text } | RunEvent::SolverDelta { text } => {
                match self.lines.last_mut() {
                    Some(Line::Text(current)) => current.push_str(&text),
                    _ => self.lines.push(Line::Text(text)),
                }
            }
            RunEvent::ToolStarted { name, .. } | RunEvent::ToolFinished { name, .. }
                if is_handoff_tool(&name) => {}
            RunEvent::ToolStarted { name, .. } => self.lines.push(Line::Tool {
                name,
                state: ToolState::Running,
                ms: None,
            }),
            RunEvent::ToolFinished {
                name,
                is_error,
                millis,
            } => {
                let running = self.lines.iter_mut().rev().find(|line| {
                    matches!(line, Line::Tool { name: n, state: ToolState::Running, .. } if *n == name)
                });
                if let Some(Line::Tool { state, ms, .. }) = running {
                    *ms = Some(millis);
                    *state = if is_error {
                        ToolState::Failed
                    } else {
                        ToolState::Done
                    };
                }
            }
            RunEvent::Handoff { from, to, .. } => self.lines.push(Line::Handoff { from, to }),
            RunEvent::Usage { summary } => self.lines.push(Line::Note(summary)),
            RunEvent::Ask {
                id, prompt, schema, ..
            } => {
                self.question = Some(Question {
                    id,
                    prompt,
                    fields: fields(&schema),
                })
            }
            RunEvent::Finished { output, is_error } => {
                self.finished = true;
                self.question = None;
                if is_error {
                    let message = output
                        .get("error")
                        .and_then(|error| error.as_str())
                        .unwrap_or("the run failed");
                    self.lines.push(Line::Note(message.to_string()));
                }
            }
            RunEvent::Accepted { run_id } => self.run_id = Some(run_id),
            RunEvent::Started { .. }
            | RunEvent::StepStarted { .. }
            | RunEvent::StepFinished { .. }
            | RunEvent::Planning
            | RunEvent::Synthesizing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn deltas_join_into_one_line_and_tools_resolve_in_place() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::TextDelta { text: "Hel".into() });
        transcript.apply(RunEvent::TextDelta { text: "lo".into() });
        transcript.apply(RunEvent::ToolStarted {
            name: "git_log".into(),
            args: json!({}),
        });
        transcript.apply(RunEvent::ToolFinished {
            name: "git_log".into(),
            millis: 5,
            is_error: false,
        });
        transcript.apply(RunEvent::TextDelta {
            text: "Done".into(),
        });
        assert_eq!(
            transcript.lines,
            vec![
                Line::Text("Hello".into()),
                Line::Tool {
                    name: "git_log".into(),
                    state: ToolState::Done,
                    ms: Some(5)
                },
                Line::Text("Done".into()),
            ]
        );
    }

    #[test]
    fn the_run_id_comes_from_the_accepted_event() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::Accepted { run_id: 4 });
        assert_eq!(transcript.run_id, Some(4));
    }

    #[test]
    fn a_question_waits_until_the_run_finishes_and_errors_are_noted() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::Ask {
            id: 3,
            prompt: "Which repo?".into(),
            schema: json!({"properties": {"repo": {"type": "string"}}}),
            default: None,
        });
        assert_eq!(transcript.question.as_ref().unwrap().fields.len(), 1);
        transcript.apply(RunEvent::Finished {
            output: json!({"error": "boom"}),
            is_error: true,
        });
        assert!(transcript.finished && transcript.question.is_none());
        assert_eq!(transcript.lines.last(), Some(&Line::Note("boom".into())));
    }
}
