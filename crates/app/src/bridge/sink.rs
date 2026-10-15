use super::Emit;
use graph_core::usage::UsageReport;
use graph_core::{EventSink, RunStart};
use loon_dive_ipc::RunEvent;
use serde_json::Value;
use std::time::Duration;

pub struct ChannelSink {
    emit: Emit,
}

impl ChannelSink {
    pub fn new(emit: Emit) -> Self {
        Self { emit }
    }
}

fn millis(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

impl EventSink for ChannelSink {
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
