use crate::scrub;
use loon_dive_ipc::RunEvent;
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const FILE: &str = "events.jsonl";
pub const ROTATED: &str = "events.1.jsonl";
const ROTATE_BYTES: u64 = 1024 * 1024;

static LOG: OnceLock<Mutex<Writer>> = OnceLock::new();

pub struct Writer {
    dir: PathBuf,
    file: File,
    size: u64,
}

impl Writer {
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_path_buf(),
            file,
            size,
        })
    }

    pub fn write(&mut self, line: &str) -> std::io::Result<()> {
        if self.size > 0 && self.size + line.len() as u64 + 1 > ROTATE_BYTES {
            std::fs::rename(self.dir.join(FILE), self.dir.join(ROTATED))?;
            *self = Self::open(&self.dir)?;
        }
        writeln!(self.file, "{line}")?;
        self.size += line.len() as u64 + 1;
        Ok(())
    }
}

pub fn start(dir: &Path) {
    match Writer::open(dir) {
        Ok(writer) => {
            let _ = LOG.set(Mutex::new(writer));
        }
        Err(error) => eprintln!(
            "Dive can't write its event log in {}: {error}",
            dir.display()
        ),
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| text.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        record(
            "panic",
            json!({
                "message": scrub::error(&message),
                "location": info.location().map(|at| scrub::home(&at.to_string())),
            }),
        );
        previous(info);
    }));
    record(
        "launch",
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "dive": env!("DIVE_COMMIT"),
            "os": os_version(),
            "arch": std::env::consts::ARCH,
            "release": !cfg!(debug_assertions),
        }),
    );
}

pub fn os_version() -> String {
    std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|text| format!("macOS {}", text.trim()))
        .unwrap_or_else(|| std::env::consts::OS.to_string())
}

pub fn record(event: &str, fields: Value) {
    let Some(log) = LOG.get() else {
        return;
    };
    let line = line(now_millis(), event, fields);
    if let Ok(mut writer) = log.lock() {
        let _ = writer.write(&line);
    }
}

pub fn line(t: u64, event: &str, fields: Value) -> String {
    let head = format!("{{\"t\":{t},\"event\":{}", json!(event));
    match fields {
        Value::Object(fields) if !fields.is_empty() => {
            let rest = Value::Object(fields).to_string();
            format!("{head},{}", &rest[1..])
        }
        _ => format!("{head}}}"),
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default()
}

pub fn run(id: u64, event: &RunEvent) {
    if let Some((name, mut fields)) = run_event(event) {
        fields["run"] = json!(id);
        record(name, fields);
    }
}

pub fn run_event(event: &RunEvent) -> Option<(&'static str, Value)> {
    Some(match event {
        RunEvent::Started { name, .. } => ("started", json!({ "name": name })),
        RunEvent::Handoff { from, to, back } => {
            ("handoff", json!({ "from": from, "to": to, "back": back }))
        }
        RunEvent::ToolStarted { name, .. } => ("tool_started", json!({ "name": name })),
        RunEvent::ToolFinished {
            name,
            millis,
            is_error,
        } => (
            "tool_finished",
            json!({ "name": name, "millis": millis, "is_error": is_error }),
        ),
        RunEvent::StepStarted {
            call_stack,
            path,
            tool,
            ..
        } => (
            "step_started",
            json!({ "path": path, "tool": tool, "call_stack": call_stack }),
        ),
        RunEvent::StepFinished {
            call_stack,
            path,
            tool,
            is_error,
            millis,
            ..
        } => (
            "step_finished",
            json!({
                "path": path,
                "tool": tool,
                "call_stack": call_stack,
                "is_error": is_error,
                "millis": millis,
            }),
        ),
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
        } => (
            "model_call",
            json!({
                "role": role,
                "type": model_type,
                "model": model,
                "input_tokens": input_tokens,
                "output_tokens": output_tokens,
                "image_tokens": image_tokens,
                "millis": millis,
                "cost_usd": cost_usd,
                "nested": nested,
            }),
        ),
        RunEvent::SubagentStarted { run, agent, node } => (
            "subagent_started",
            json!({ "subagent": run, "agent": agent, "node": node }),
        ),
        RunEvent::Span { span } => (
            "span",
            json!({
                "id": span.id,
                "parent": span.parent,
                "name": span.name,
                "kind": span.kind,
                "ms": span.ms(),
                "failed": span.failed,
            }),
        ),
        RunEvent::SubagentTool {
            run,
            name,
            finished,
        } => (
            "subagent_tool",
            json!({ "subagent": run, "name": name, "finished": finished }),
        ),
        RunEvent::SubagentFinished {
            run,
            status,
            is_error,
            seconds,
            ..
        } => (
            "subagent_finished",
            json!({
                "subagent": run,
                "status": status,
                "is_error": is_error,
                "seconds": seconds,
            }),
        ),
        RunEvent::Ask { id, step, .. } => ("ask", json!({ "id": id, "step": step })),
        RunEvent::Tested { step, approval, .. } => {
            ("tested", json!({ "step": step, "approval": approval }))
        }
        RunEvent::Finished { output, is_error } => {
            let mut fields = json!({ "is_error": is_error });
            if *is_error {
                fields["error"] = json!(error_text(output));
            }
            ("finished", fields)
        }
        RunEvent::StoreLost {
            session_id,
            run_id,
            last_seq,
            reason,
        } => (
            "store_lost",
            json!({
                "session": session_id,
                "run": run_id,
                "last_seq": last_seq,
                "reason": reason,
            }),
        ),
        RunEvent::Attachment { .. }
        | RunEvent::Accepted { .. }
        | RunEvent::TextDelta { .. }
        | RunEvent::SolverDelta { .. }
        | RunEvent::Planning
        | RunEvent::Synthesizing
        | RunEvent::Usage { .. } => return None,
    })
}

pub fn error_text(output: &Value) -> String {
    let text = match output {
        Value::String(text) => text.clone(),
        Value::Object(fields) => fields
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| output.to_string()),
        other => other.to_string(),
    };
    scrub::error(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "PAYLOAD-SENTINEL";

    fn payload_events() -> Vec<RunEvent> {
        vec![
            RunEvent::TextDelta {
                text: SECRET.into(),
            },
            RunEvent::SolverDelta {
                text: SECRET.into(),
            },
            RunEvent::Usage {
                summary: SECRET.into(),
            },
            RunEvent::ToolStarted {
                name: "user__echo".into(),
                args: json!({ "q": SECRET }),
            },
            RunEvent::StepStarted {
                call_stack: vec![],
                path: "E1".into(),
                tool: "user__echo".into(),
                input: json!({ "q": SECRET }),
            },
            RunEvent::StepFinished {
                call_stack: vec![],
                path: "E1".into(),
                tool: "user__echo".into(),
                result: json!({ "out": SECRET }),
                is_error: false,
                millis: 3,
            },
            RunEvent::SubagentStarted {
                run: 1,
                agent: "tool_drafter".into(),
                node: Some("echo".into()),
            },
            RunEvent::SubagentFinished {
                run: 1,
                status: Some("drafted".into()),
                summary: Some(SECRET.into()),
                is_error: false,
                seconds: 1.5,
            },
            RunEvent::Ask {
                id: 4,
                step: "E2".into(),
                prompt: SECRET.into(),
                schema: json!({ "description": SECRET }),
                default: Some(json!(SECRET)),
                detail: None,
            },
            RunEvent::Finished {
                output: json!({ "answer": SECRET }),
                is_error: false,
            },
        ]
    }

    #[test]
    fn run_events_keep_names_and_timings_but_never_payloads() {
        for event in payload_events() {
            if let Some((name, fields)) = run_event(&event) {
                let line = line(1, name, fields);
                assert!(!line.contains(SECRET), "{line}");
            }
        }
        let (name, fields) = run_event(&payload_events()[5]).unwrap();
        assert_eq!(name, "step_finished");
        assert_eq!(fields["tool"], "user__echo");
        assert_eq!(fields["millis"], 3);
    }

    #[test]
    fn a_failed_run_keeps_its_error_capped() {
        let long = "x".repeat(900);
        let (_, fields) = run_event(&RunEvent::Finished {
            output: json!({ "error": long }),
            is_error: true,
        })
        .unwrap();
        let error = fields["error"].as_str().unwrap();
        assert_eq!(error.chars().count(), 501);
        let (_, plain) = run_event(&RunEvent::Finished {
            output: json!("model refused"),
            is_error: true,
        })
        .unwrap();
        assert_eq!(plain["error"], "model refused");
    }

    #[test]
    fn lines_put_time_and_event_first() {
        assert_eq!(
            line(7, "launch", json!({ "version": "1" })),
            r#"{"t":7,"event":"launch","version":"1"}"#
        );
    }

    #[test]
    fn the_log_rotates_into_one_older_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut writer = Writer::open(dir.path()).unwrap();
        let chunk = "y".repeat(400 * 1024);
        for _ in 0..3 {
            writer.write(&chunk).unwrap();
        }
        let current = std::fs::metadata(dir.path().join(FILE)).unwrap().len();
        let rotated = std::fs::metadata(dir.path().join(ROTATED)).unwrap().len();
        assert_eq!(rotated, 2 * (chunk.len() as u64 + 1));
        assert_eq!(current, chunk.len() as u64 + 1);
        drop(writer);
        let mut reopened = Writer::open(dir.path()).unwrap();
        reopened.write("z").unwrap();
        assert_eq!(
            std::fs::metadata(dir.path().join(FILE)).unwrap().len(),
            current + 2
        );
    }
}
