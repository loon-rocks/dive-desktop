use super::Emit;
use crate::attachment::Attached;
use dive_core::usage::UsageReport;
use dive_core::{EventSink, RunStart};
use loon_dive_ipc::RunEvent;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

pub struct ChannelSink {
    emit: Emit,
    attached: Option<Arc<Attached>>,
}

impl ChannelSink {
    pub fn new(emit: Emit) -> Self {
        Self {
            emit,
            attached: None,
        }
    }

    pub fn attached(mut self, attached: Arc<Attached>) -> Self {
        self.attached = Some(attached);
        self
    }
}

fn millis(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

pub fn top_level_agent(site: &str) -> bool {
    site.starts_with("agent:") && !site.contains('/')
}

pub fn model_call_event(call: &dive_core::usage::ModelCallEvent) -> RunEvent {
    let nested = !top_level_agent(&call.site);
    RunEvent::ModelCall {
        role: call.role.clone(),
        model_type: crate::models::model_type(call.kind),
        model: call.model.clone(),
        input_tokens: call.usage.input_tokens
            + call.usage.cache_creation_input_tokens
            + call.usage.cache_read_input_tokens,
        output_tokens: call.usage.output_tokens,
        image_tokens: call.usage.output_image_tokens,
        millis: millis(call.elapsed),
        cost_usd: call.cost_usd,
        nested,
    }
}

impl EventSink for ChannelSink {
    fn span_started(&self, span: &dive_core::trace::Span) {
        (self.emit)(RunEvent::Span {
            span: Box::new(crate::trace::view(span)),
        });
    }

    fn span_finished(&self, span: &dive_core::trace::Span) {
        (self.emit)(RunEvent::Span {
            span: Box::new(crate::trace::view(span)),
        });
    }

    fn attachment_changed(&self, kind: &str, _view: &Value) {
        if let Some(attachment) = self
            .attached
            .as_ref()
            .and_then(|attached| attached.view(kind))
        {
            (self.emit)(RunEvent::Attachment {
                attachment: Box::new(attachment),
            });
        }
    }

    fn model_call(&self, call: &dive_core::usage::ModelCallEvent) {
        (self.emit)(model_call_event(call));
    }

    fn subagent_started(&self, run: u64, agent: &str, _caller: &str, input: &Value) {
        (self.emit)(RunEvent::SubagentStarted {
            run,
            agent: agent.to_string(),
            node: input["node"].as_str().map(str::to_string),
        });
    }

    fn subagent_tool_started(&self, run: u64, name: &str, _args: &Value) {
        (self.emit)(RunEvent::SubagentTool {
            run,
            name: name.to_string(),
            finished: None,
        });
    }

    fn subagent_tool_finished(&self, run: u64, name: &str, _elapsed: Duration, is_error: bool) {
        (self.emit)(RunEvent::SubagentTool {
            run,
            name: name.to_string(),
            finished: Some(!is_error),
        });
    }

    fn subagent_finished(
        &self,
        run: u64,
        _agent: &str,
        output: &Value,
        is_error: bool,
        elapsed: Duration,
    ) {
        (self.emit)(RunEvent::SubagentFinished {
            run,
            status: output["status"].as_str().map(str::to_string),
            summary: crate::chat::outcome_summary(output),
            is_error,
            seconds: elapsed.as_secs_f64(),
        });
    }

    fn text_delta(&self, text: &str) {
        (self.emit)(RunEvent::TextDelta {
            text: text.to_string(),
        });
    }

    fn usage_summary(&self, report: &UsageReport) {
        (self.emit)(RunEvent::Usage {
            summary: report.summary(),
        });
    }

    fn run_finished(&self, output: &Value, is_error: bool) {
        (self.emit)(RunEvent::Finished {
            output: output.clone(),
            is_error,
        });
    }

    fn handoff(&self, from: &str, to: &str, back: bool) {
        (self.emit)(RunEvent::Handoff {
            from: from.to_string(),
            to: to.to_string(),
            back,
        });
    }

    fn run_started(&self, run: &RunStart) {
        (self.emit)(RunEvent::Started {
            name: run.name.clone(),
            session_id: run.session_id.clone(),
        });
    }

    fn tool_started(&self, name: &str, args: &Value) {
        (self.emit)(RunEvent::ToolStarted {
            name: name.to_string(),
            args: args.clone(),
        });
    }

    fn tool_finished(&self, name: &str, elapsed: Duration, is_error: bool) {
        (self.emit)(RunEvent::ToolFinished {
            name: name.to_string(),
            millis: millis(elapsed),
            is_error,
        });
    }

    fn planning(&self) {
        (self.emit)(RunEvent::Planning);
    }

    fn synthesizing(&self) {
        (self.emit)(RunEvent::Synthesizing);
    }

    fn solver_delta(&self, text: &str) {
        (self.emit)(RunEvent::SolverDelta {
            text: text.to_string(),
        });
    }

    fn step_started(&self, call_stack: &[String], path: &str, tool: &str, input: &Value) {
        (self.emit)(RunEvent::StepStarted {
            call_stack: call_stack.to_vec(),
            path: path.to_string(),
            tool: tool.to_string(),
            input: input.clone(),
        });
    }

    fn step_finished(
        &self,
        call_stack: &[String],
        path: &str,
        tool: &str,
        result: &Value,
        is_error: bool,
        elapsed: Duration,
    ) {
        (self.emit)(RunEvent::StepFinished {
            call_stack: call_stack.to_vec(),
            path: path.to_string(),
            tool: tool.to_string(),
            result: result.clone(),
            is_error,
            millis: millis(elapsed),
        });
    }
}

#[cfg(test)]
mod site_tests {
    use super::top_level_agent;

    #[test]
    fn only_the_conversation_agent_s_own_model_calls_reach_the_turn() {
        assert!(top_level_agent("agent:researcher"));
        assert!(!top_level_agent("agent:researcher/agent__reviewer"));
        assert!(!top_level_agent("plan__digest/E1"));
        assert!(!top_level_agent("judge"));
    }
}
