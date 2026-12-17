use crate::chats::spans::{is_handoff, kind_of};
use crate::shell::ask::{fields, Field};
use loon_dive_ipc::{RunEvent, SpanView};

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Text(String),
    Call(String),
    Note(String),
    Handoff {
        from: String,
        to: String,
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
    Tested {
        detail: Box<loon_dive_ipc::TestRunDetail>,
        approval: loon_dive_ipc::TestApproval,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: u64,
    pub step: String,
    pub prompt: String,
    pub fields: Vec<Field>,
    pub default: Option<serde_json::Value>,
    pub detail: Option<loon_dive_ipc::AskDetail>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub run_id: Option<u64>,
    pub session: Option<String>,
    pub lines: Vec<Line>,
    pub question: Option<Question>,
    pub finished: bool,
    pub waiting_since: Option<f64>,
    pub spans: Vec<SpanView>,
    pub attachments: Vec<loon_dive_ipc::AttachmentView>,
}

impl Transcript {
    pub fn started(now: f64) -> Self {
        Self {
            waiting_since: Some(now),
            ..Self::default()
        }
    }

    pub fn root(&self) -> Option<&SpanView> {
        self.spans.iter().rev().find(|span| span.is_root())
    }

    pub fn top(&self) -> Vec<&SpanView> {
        let Some(root) = self.root() else {
            return Vec::new();
        };
        self.spans
            .iter()
            .filter(|span| span.parent.as_deref() == Some(root.id.as_str()) && !is_handoff(span))
            .collect()
    }

    pub fn in_flight(&self, now: f64) -> Option<(Option<crate::ds::Kind>, u64)> {
        if self.finished {
            return None;
        }
        let now_us = (now * 1000.0).max(0.0) as u64;
        let since = |from_us: u64| now_us.saturating_sub(from_us) / 1000;
        let Some(root) = self.root() else {
            return self
                .waiting_since
                .map(|since| (None, (now - since).max(0.0) as u64));
        };
        let top = self.top();
        let open: Vec<&&SpanView> = top.iter().filter(|span| !span.finished()).collect();
        if let Some(model) = open
            .iter()
            .find(|span| span.model.is_some() || span.kind == loon_dive_ipc::SpanKind::Model)
        {
            return Some((None, since(model.start_us)));
        }
        if let Some(first) = open.iter().min_by_key(|span| span.start_us) {
            let running: Vec<crate::ds::Kind> = open.iter().map(|span| kind_of(span)).collect();
            let kind = [crate::ds::Kind::Agent, crate::ds::Kind::Plan]
                .into_iter()
                .find(|kind| running.contains(kind))
                .unwrap_or(crate::ds::Kind::Tool);
            return Some((Some(kind), since(first.start_us)));
        }
        let idle_from = top
            .iter()
            .filter_map(|span| span.end_us)
            .max()
            .unwrap_or(root.start_us);
        Some((None, since(idle_from)))
    }

    #[cfg(test)]
    pub fn apply(&mut self, event: RunEvent) {
        self.apply_at(event, 0.0);
    }

    pub fn apply_at(&mut self, event: RunEvent, _now: f64) {
        if let RunEvent::Finished { .. } = &event {
            self.waiting_since = None;
        }
        self.record(event);
    }

    fn span(&mut self, span: SpanView) {
        let top = span.parent.is_some()
            && span.parent.as_deref() == self.root().map(|root| root.id.as_str())
            && !is_handoff(&span);
        let id = span.id.clone();
        match self.spans.iter_mut().find(|seen| seen.id == span.id) {
            Some(seen) => *seen = span,
            None => self.spans.push(span),
        }
        if top
            && !self
                .lines
                .iter()
                .any(|line| matches!(line, Line::Call(seen) if *seen == id))
        {
            self.lines.push(Line::Call(id));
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
            RunEvent::Span { span } => self.span(*span),
            RunEvent::Handoff { from, to, .. } => self.lines.push(Line::Handoff { from, to }),
            RunEvent::Usage { summary } => self.lines.push(Line::Note(summary)),
            RunEvent::Tested {
                detail, approval, ..
            } => self.lines.push(Line::Tested { detail, approval }),
            RunEvent::Ask {
                id,
                step,
                prompt,
                schema,
                default,
                detail,
            } => {
                self.question = Some(Question {
                    id,
                    step,
                    prompt,
                    fields: fields(&schema),
                    default,
                    detail,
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
                if self.session.is_none() {
                    self.session = session_id;
                }
            }
            RunEvent::StepStarted { .. }
            | RunEvent::StepFinished { .. }
            | RunEvent::ToolStarted { .. }
            | RunEvent::ToolFinished { .. }
            | RunEvent::ModelCall { .. }
            | RunEvent::Planning
            | RunEvent::Synthesizing
            | RunEvent::StoreLost { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::SpanKind;
    use serde_json::json;

    fn span(
        id: &str,
        parent: Option<&str>,
        kind: SpanKind,
        from: u64,
        to: Option<u64>,
    ) -> RunEvent {
        RunEvent::Span {
            span: Box::new(SpanView {
                id: id.into(),
                trace: "t".into(),
                parent: parent.map(str::to_string),
                name: id.into(),
                kind,
                start_us: from * 1000,
                end_us: to.map(|to| to * 1000),
                failed: false,
                error: None,
                input: Vec::new(),
                output: Vec::new(),
                model: None,
                call_id: None,
                facts: Vec::new(),
            }),
        }
    }

    #[test]
    fn top_level_spans_take_their_place_between_text_and_update_in_place() {
        let mut transcript = Transcript::default();
        transcript.apply(span("turn", None, SpanKind::Turn, 0, None));
        transcript.apply(span("round", Some("turn"), SpanKind::Model, 0, None));
        transcript.apply(RunEvent::TextDelta { text: "Hel".into() });
        transcript.apply(RunEvent::TextDelta { text: "lo".into() });
        transcript.apply(span("round", Some("turn"), SpanKind::Model, 0, Some(5)));
        transcript.apply(span("git_log", Some("turn"), SpanKind::Tool, 5, None));
        transcript.apply(span("inner", Some("git_log"), SpanKind::Model, 6, Some(8)));
        transcript.apply(span(
            "transfer_to_x",
            Some("turn"),
            SpanKind::Tool,
            9,
            Some(9),
        ));
        transcript.apply(span("git_log", Some("turn"), SpanKind::Tool, 5, Some(10)));
        assert_eq!(
            transcript.lines,
            vec![
                Line::Call("round".into()),
                Line::Text("Hello".into()),
                Line::Call("git_log".into()),
            ]
        );
        assert_eq!(transcript.spans.len(), 5);
        assert!(transcript
            .spans
            .iter()
            .find(|s| s.id == "git_log")
            .unwrap()
            .finished());
    }

    #[test]
    fn the_in_flight_segment_follows_whatever_top_level_span_is_open() {
        let mut transcript = Transcript::started(1000.0);
        assert_eq!(transcript.in_flight(2500.0), Some((None, 1500)));
        transcript.apply(span("turn", None, SpanKind::Turn, 2000, None));
        transcript.apply(span("round", Some("turn"), SpanKind::Model, 2000, None));
        assert_eq!(transcript.in_flight(2600.0), Some((None, 600)));
        transcript.apply(span(
            "round",
            Some("turn"),
            SpanKind::Model,
            2000,
            Some(2400),
        ));
        transcript.apply(span("plan__x", Some("turn"), SpanKind::Plan, 2400, None));
        transcript.apply(span("user__y", Some("turn"), SpanKind::Tool, 2450, None));
        assert_eq!(
            transcript.in_flight(3000.0),
            Some((Some(crate::ds::Kind::Plan), 600))
        );
        transcript.apply(span(
            "plan__x",
            Some("turn"),
            SpanKind::Plan,
            2400,
            Some(3300),
        ));
        transcript.apply(span(
            "user__y",
            Some("turn"),
            SpanKind::Tool,
            2450,
            Some(3100),
        ));
        assert_eq!(transcript.in_flight(3500.0), Some((None, 200)));
        transcript.apply(RunEvent::Finished {
            output: json!("ok"),
            is_error: false,
        });
        assert_eq!(transcript.in_flight(5000.0), None);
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
    fn the_session_comes_from_the_first_started_event() {
        let mut transcript = Transcript::default();
        transcript.apply(RunEvent::Started {
            name: "chat".into(),
            session_id: Some("t1".into()),
        });
        transcript.apply(RunEvent::Started {
            name: "chat".into(),
            session_id: Some("t2".into()),
        });
        assert_eq!(transcript.session.as_deref(), Some("t1"));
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
            detail: None,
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
