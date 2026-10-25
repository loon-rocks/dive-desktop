use crate::chats::blocks::is_handoff_tool;
use crate::shell::ask::{fields, Field};
use loon_dive_ipc::ModelType;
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
    Model {
        role: String,
        model_type: ModelType,
        model: String,
        input: u64,
        output: u64,
        image_tokens: u64,
        ms: u64,
        cost_micros: Option<u64>,
        nested: bool,
    },
    Subagent {
        run: u64,
        agent: String,
        node: Option<String>,
        tools: Vec<(String, Option<bool>)>,
        status: Option<String>,
        summary: Option<String>,
        is_error: bool,
        seconds: Option<f64>,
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
    pub step: String,
    pub prompt: String,
    pub fields: Vec<Field>,
    pub default: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub run_id: Option<u64>,
    pub thread: Option<String>,
    pub lines: Vec<Line>,
    pub question: Option<Question>,
    pub finished: bool,
    pub waiting_since: Option<f64>,
    pub tools_since: Option<f64>,
    pub attachments: Vec<loon_dive_ipc::AttachmentView>,
}

impl Transcript {
    pub fn started(now: f64) -> Self {
        Self {
            waiting_since: Some(now),
            ..Self::default()
        }
    }

    pub fn running_tools(&self) -> bool {
        self.lines.iter().any(|line| {
            matches!(
                line,
                Line::Tool {
                    state: ToolState::Running,
                    ..
                }
            )
        })
    }

    pub fn in_flight(&self, now: f64) -> Option<(bool, u64)> {
        if self.finished {
            return None;
        }
        let elapsed = |since: f64| (now - since).max(0.0) as u64;
        match (self.tools_since, self.waiting_since) {
            (Some(since), _) => Some((false, elapsed(since))),
            (None, Some(since)) => Some((true, elapsed(since))),
            (None, None) => None,
        }
    }

    pub fn running_kind(&self) -> crate::ds::Kind {
        let running: Vec<crate::ds::Kind> = self
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::Tool {
                    name,
                    state: ToolState::Running,
                    ..
                } => Some(crate::chats::blocks::call_kind(name)),
                _ => None,
            })
            .collect();
        [crate::ds::Kind::Agent, crate::ds::Kind::Plan]
            .into_iter()
            .find(|kind| running.contains(kind))
            .unwrap_or(crate::ds::Kind::Tool)
    }

    #[cfg(test)]
    pub fn apply(&mut self, event: RunEvent) {
        self.apply_at(event, 0.0);
    }

    pub fn apply_at(&mut self, event: RunEvent, now: f64) {
        match &event {
            RunEvent::ModelCall { nested: false, .. } => self.waiting_since = None,
            RunEvent::ToolStarted { .. } => {
                self.waiting_since = None;
                if self.tools_since.is_none() {
                    self.tools_since = Some(now);
                }
            }
            RunEvent::Finished { .. } => {
                self.waiting_since = None;
                self.tools_since = None;
            }
            _ => {}
        }
        let finished_tool = matches!(event, RunEvent::ToolFinished { .. });
        self.record(event);
        if finished_tool && !self.running_tools() && !self.finished {
            self.tools_since = None;
            self.waiting_since = Some(now);
        }
    }

    fn subagent(&mut self, id: u64) -> Option<&mut Line> {
        self.lines
            .iter_mut()
            .rev()
            .find(|line| matches!(line, Line::Subagent { run, .. } if *run == id))
    }

    fn record(&mut self, event: RunEvent) {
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
                id,
                step,
                prompt,
                schema,
                default,
            } => {
                self.question = Some(Question {
                    id,
                    step,
                    prompt,
                    fields: fields(&schema),
                    default,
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
            RunEvent::Attachment { attachment } => {
                let kind = std::mem::discriminant(attachment.as_ref());
                self.attachments
                    .retain(|seen| std::mem::discriminant(seen) != kind);
                self.attachments.push(*attachment);
            }
            RunEvent::ModelCall {
                role,
                model_type,
                model,
                input_tokens,
                output_tokens,
                image_tokens,
                millis,
                cost_usd,
                nested,
            } => self.lines.push(Line::Model {
                role,
                model_type,
                model,
                input: input_tokens,
                output: output_tokens,
                image_tokens,
                ms: millis,
                cost_micros: cost_usd.map(|cost| (cost * 1_000_000.0).round() as u64),
                nested,
            }),
            RunEvent::SubagentStarted { run, agent, node } => self.lines.push(Line::Subagent {
                run,
                agent,
                node,
                tools: Vec::new(),
                status: None,
                summary: None,
                is_error: false,
                seconds: None,
            }),
            RunEvent::SubagentTool {
                run,
                name,
                finished,
            } => {
                if let Some(Line::Subagent { tools, .. }) = self.subagent(run) {
                    match finished {
                        None => tools.push((name, None)),
                        Some(ok) => {
                            if let Some(entry) = tools
                                .iter_mut()
                                .rev()
                                .find(|(n, done)| *n == name && done.is_none())
                            {
                                entry.1 = Some(ok);
                            }
                        }
                    }
                }
            }
            RunEvent::SubagentFinished {
                run,
                status: done_status,
                summary: done_summary,
                is_error: failed,
                seconds: took,
            } => {
                if let Some(Line::Subagent {
                    status,
                    summary,
                    is_error,
                    seconds,
                    ..
                }) = self.subagent(run)
                {
                    *status = done_status;
                    *summary = done_summary;
                    *is_error = failed;
                    *seconds = Some(took);
                }
            }
            RunEvent::Started { session_id, .. } => {
                if self.thread.is_none() {
                    self.thread = session_id;
                }
            }
            RunEvent::StepStarted { .. }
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
    fn the_in_flight_segment_is_the_model_until_tools_start_and_the_model_again_after() {
        let mut transcript = Transcript::started(1000.0);
        assert_eq!(transcript.in_flight(2500.0), Some((true, 1500)));
        transcript.apply_at(
            RunEvent::ModelCall {
                role: "chat".into(),
                model_type: ModelType::Chat,
                model: "haiku".into(),
                input_tokens: 10,
                output_tokens: 2,
                image_tokens: 0,
                millis: 1400,
                cost_usd: Some(0.003),
                nested: false,
            },
            2400.0,
        );
        transcript.apply_at(
            RunEvent::ToolStarted {
                name: "search".into(),
                args: json!({}),
            },
            2400.0,
        );
        assert_eq!(transcript.in_flight(3000.0), Some((false, 600)));
        transcript.apply_at(
            RunEvent::ToolFinished {
                name: "search".into(),
                millis: 900,
                is_error: false,
            },
            3300.0,
        );
        assert_eq!(transcript.in_flight(3500.0), Some((true, 200)));
        assert!(matches!(
            transcript.lines[0],
            Line::Model {
                ms: 1400,
                cost_micros: Some(3000),
                ..
            }
        ));
        transcript.apply_at(
            RunEvent::Finished {
                output: json!("ok"),
                is_error: false,
            },
            4000.0,
        );
        assert_eq!(transcript.in_flight(5000.0), None);
        let mut building = Transcript::default();
        building.apply(RunEvent::ToolStarted {
            name: "user__search".into(),
            args: serde_json::json!({}),
        });
        building.apply(RunEvent::ToolStarted {
            name: "agent__plan_drafter".into(),
            args: serde_json::json!({}),
        });
        assert_eq!(building.running_kind(), crate::ds::Kind::Agent);
    }

    #[test]
    fn subagent_runs_fill_in_their_tools_and_outcome() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::SubagentStarted {
            run: 1,
            agent: "tool_drafter".into(),
            node: Some("crawl".into()),
        });
        transcript.apply(RunEvent::SubagentTool {
            run: 1,
            name: "builtin__try_tool".into(),
            finished: None,
        });
        transcript.apply(RunEvent::SubagentTool {
            run: 1,
            name: "builtin__try_tool".into(),
            finished: Some(true),
        });
        transcript.apply(RunEvent::SubagentFinished {
            run: 1,
            status: Some("drafted".into()),
            summary: Some("Drafted.".into()),
            is_error: false,
            seconds: 2.5,
        });
        assert_eq!(
            transcript.lines,
            vec![Line::Subagent {
                run: 1,
                agent: "tool_drafter".into(),
                node: Some("crawl".into()),
                tools: vec![("builtin__try_tool".into(), Some(true))],
                status: Some("drafted".into()),
                summary: Some("Drafted.".into()),
                is_error: false,
                seconds: Some(2.5),
            }]
        );
    }

    #[test]
    fn the_thread_comes_from_the_first_started_event() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::Started {
            name: "chat".into(),
            session_id: Some("t1".into()),
        });
        transcript.apply(RunEvent::Started {
            name: "chat".into(),
            session_id: Some("t2".into()),
        });
        assert_eq!(transcript.thread.as_deref(), Some("t1"));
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
            step: "E1".into(),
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
