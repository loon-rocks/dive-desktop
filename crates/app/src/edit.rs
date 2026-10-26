use dive_core::{EntryBody, Store, ThreadEntry};
use dive_llm::types::ChatMessage;
use dive_runtime::evidence::{Evidence, Item};
use dive_runtime::runtime::Runtime;
use dive_runtime::workbench::{ArtifactKind, Start};
use loon_dive_ipc::{DraftKind, DraftStart, EditItem, EvidenceView, SaveResult, SavedFile};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct Editable {
    agents: BTreeSet<String>,
    plans: BTreeSet<String>,
    tools: BTreeSet<String>,
}

impl Editable {
    pub fn of(runtime: &Runtime) -> Self {
        let mut editable = Self {
            agents: runtime
                .agent_set()
                .iter()
                .map(|doc| doc.name.clone())
                .chain(
                    dive_runtime::workbench::agents::builtin_sources()
                        .into_iter()
                        .filter_map(|raw| dive_core::agent::doc::parse_agent_source(raw).ok())
                        .map(|doc| doc.name),
                )
                .collect(),
            plans: dive_runtime::ops::plan::list(runtime)
                .plans
                .iter()
                .map(|plan| plan.identifier.clone())
                .collect(),
            tools: BTreeSet::new(),
        };
        if let Ok(docs) = runtime.tool_docs() {
            editable
                .tools
                .extend(docs.user.iter().map(|doc| format!("user__{}", doc.name)));
            for (source, pack_docs) in &docs.packs {
                editable.tools.extend(
                    pack_docs
                        .iter()
                        .map(|doc| format!("{}__tool__{}", source.name, doc.name)),
                );
            }
            editable.tools.extend(
                docs.builtins
                    .iter()
                    .map(|doc| format!("builtin__{}", doc.name)),
            );
        }
        editable
    }

    #[cfg(test)]
    pub fn with(agents: &[&str], plans: &[&str], tools: &[&str]) -> Self {
        let set = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Self {
            agents: set(agents),
            plans: set(plans),
            tools: set(tools),
        }
    }

    pub fn item(&self, call: &str) -> Option<EditItem> {
        if let Some(name) = call.strip_prefix("agent__") {
            return self.agents.contains(name).then(|| EditItem {
                kind: DraftKind::Agent,
                name: name.to_string(),
            });
        }
        if let Some(name) = call.strip_prefix("plan__") {
            return self.plans.contains(name).then(|| EditItem {
                kind: DraftKind::Plan,
                name: name.to_string(),
            });
        }
        if !self.tools.contains(call) {
            return None;
        }
        let name = call.strip_prefix("user__").unwrap_or(call);
        Some(EditItem {
            kind: DraftKind::Tool,
            name: name.to_string(),
        })
    }

    pub fn engine(&self) -> dive_runtime::evidence::Editable {
        dive_runtime::evidence::Editable {
            agents: self.agents.clone(),
            plans: self.plans.clone(),
            tools: self.tools.clone(),
        }
    }

    pub fn of_calls<'a>(&self, calls: impl Iterator<Item = &'a str>) -> BTreeMap<String, EditItem> {
        calls
            .filter_map(|call| self.item(call).map(|item| (call.to_string(), item)))
            .collect()
    }
}

pub fn call_names(entries: &[ThreadEntry]) -> impl Iterator<Item = &str> {
    entries.iter().flat_map(|entry| match &entry.body {
        EntryBody::Message {
            message: ChatMessage::Assistant { tool_calls, .. },
        } => tool_calls
            .iter()
            .map(|call| call.name.as_str())
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    })
}

pub fn callers(entries: &[ThreadEntry]) -> BTreeSet<String> {
    entries
        .iter()
        .filter(|entry| {
            matches!(
                &entry.body,
                EntryBody::Message {
                    message: ChatMessage::Assistant { tool_calls, .. },
                } if !tool_calls.is_empty()
            )
        })
        .map(|entry| format!("agent__{}", entry.author))
        .collect()
}

pub fn span_names(spans: &[loon_dive_ipc::SpanView]) -> BTreeSet<String> {
    spans
        .iter()
        .filter(|span| span.kind != loon_dive_ipc::SpanKind::Model)
        .map(|span| match span.kind {
            loon_dive_ipc::SpanKind::Turn => format!("agent__{}", span.name),
            _ => span.name.clone(),
        })
        .collect()
}

pub fn artifact_kind(kind: DraftKind) -> ArtifactKind {
    match kind {
        DraftKind::Agent => ArtifactKind::Agent,
        DraftKind::Plan => ArtifactKind::Plan,
        DraftKind::Tool => ArtifactKind::Tool,
    }
}

pub fn draft_kind(kind: ArtifactKind) -> DraftKind {
    match kind {
        ArtifactKind::Agent => DraftKind::Agent,
        ArtifactKind::Plan => DraftKind::Plan,
        ArtifactKind::Tool => DraftKind::Tool,
    }
}

fn item(edit: &EditItem) -> Item {
    Item {
        kind: artifact_kind(edit.kind),
        name: edit.name.clone(),
    }
}

fn parsed(content: &Value) -> Value {
    match content {
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(value @ (Value::Object(_) | Value::Array(_))) => value,
            _ => content.clone(),
        },
        other => other.clone(),
    }
}

pub fn evidence(
    entries: &[ThreadEntry],
    thread: &str,
    call: &str,
    editable: &Editable,
    fallback: Option<&EditItem>,
) -> Result<Evidence, String> {
    let mut asked = None;
    let mut answered = None;
    for entry in entries {
        let EntryBody::Message { message } = &entry.body else {
            continue;
        };
        match message {
            ChatMessage::Assistant { tool_calls, .. } => {
                if let Some(found) = tool_calls.iter().find(|tool| tool.id == call) {
                    asked = Some(found.clone());
                }
            }
            ChatMessage::ToolResult {
                tool_call_id,
                content,
                is_error,
            } if tool_call_id == call => answered = Some((content.clone(), *is_error)),
            _ => {}
        }
    }
    let asked = asked.ok_or_else(|| format!("the thread has no call {call}"))?;
    let (content, is_error) = answered.ok_or_else(|| {
        format!(
            "{} hasn't returned yet, so there's nothing to fix",
            asked.name
        )
    })?;
    let edited = editable
        .item(&asked.name)
        .or_else(|| fallback.cloned())
        .ok_or_else(|| format!("{} isn't an agent, plan or tool Dive can edit", asked.name))?;
    Ok(Evidence {
        thread: thread.to_string(),
        call: Some(call.to_string()),
        item: item(&edited),
        input: asked.arguments.clone(),
        output: (!is_error).then(|| parsed(&content)),
        error: is_error.then(|| crate::chat::error_text(&content)),
        trace: Vec::new(),
        turn: false,
        focus: None,
    })
}

pub async fn start(
    runtime: &Runtime,
    store: &dyn Store,
    spec: &DraftStart,
) -> Result<Start, String> {
    if !spec.is_edit() {
        return Ok(crate::draft::start(spec));
    }
    let evidence = match &spec.evidence {
        Some(source) => {
            let editable = Editable::of(runtime);
            let found = match dive_runtime::evidence::from_span(
                &editable.engine(),
                store,
                &source.thread,
                &source.call,
            )
            .await
            {
                Ok(found) => found,
                Err(_) => {
                    let detail = dive_runtime::ops::thread::show(store, &source.thread)
                        .await
                        .map_err(|error| format!("{error:#}"))?;
                    evidence(
                        &detail.entries,
                        &source.thread,
                        &source.call,
                        &editable,
                        spec.items.first(),
                    )?
                }
            };
            Some(Box::new(found))
        }
        None => None,
    };
    Ok(Start::Edit {
        items: spec.items.iter().map(item).collect(),
        evidence,
    })
}

pub fn evidence_view(evidence: &Evidence) -> EvidenceView {
    EvidenceView {
        thread: evidence.thread.clone(),
        call: evidence.call.clone(),
        item: EditItem {
            kind: draft_kind(evidence.item.kind),
            name: evidence.item.name.clone(),
        },
        input: evidence.input.clone(),
        output: evidence.output.clone(),
        error: evidence.error.clone(),
        input_fields: crate::chat::value_fields(&evidence.input),
        output_fields: evidence
            .output
            .as_ref()
            .map(crate::chat::value_fields)
            .unwrap_or_default(),
    }
}

pub fn save_result(value: &Value) -> Option<SaveResult> {
    let saved = value["saved"].as_str()?.to_string();
    let files = value["files"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|file| {
            Some(SavedFile {
                kind: draft_kind(ArtifactKind::parse(file["kind"].as_str()?)?),
                name: file["name"].as_str()?.to_string(),
                path: crate::workspace::abbreviate(std::path::Path::new(file["path"].as_str()?)),
                destination: file["destination"].as_str()?.to_string(),
            })
        })
        .collect();
    Some(SaveResult {
        saved,
        files,
        untested: value["untested"].as_bool().unwrap_or(false),
    })
}

pub fn act_message(value: &Value) -> Option<String> {
    value
        .as_str()
        .or_else(|| value["saved"].as_str())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dive_llm::types::ToolCall;
    use serde_json::json;

    fn entry(seq: u64, body: ChatMessage) -> ThreadEntry {
        ThreadEntry {
            seq,
            at: 0,
            author: "chat".to_string(),
            body: EntryBody::Message { message: body },
            ms: None,
            usage: None,
            span: None,
        }
    }

    fn called(id: &str, name: &str, arguments: Value) -> ThreadEntry {
        entry(
            1,
            ChatMessage::Assistant {
                content: None,
                tool_calls: vec![ToolCall {
                    id: id.to_string(),
                    name: name.to_string(),
                    arguments,
                }],
                thinking: Vec::new(),
            },
        )
    }

    fn result(id: &str, content: Value, is_error: bool) -> ThreadEntry {
        entry(
            2,
            ChatMessage::ToolResult {
                tool_call_id: id.to_string(),
                content,
                is_error,
            },
        )
    }

    fn editable() -> Editable {
        Editable::with(
            &["summarizer"],
            &["scored_search", "web__plan__digest"],
            &["user__crawl", "builtin__infer", "web__tool__search"],
        )
    }

    #[test]
    fn a_call_to_a_tool_dive_cant_edit_falls_back_to_the_agent_that_made_it() {
        let mut call = called("c1", "workbench__describe_tool", json!({"name": "nope"}));
        call.author = "summarizer".to_string();
        let entries = vec![call, result("c1", json!("no tool named 'nope'"), true)];
        let map = editable()
            .of_calls(call_names(&entries).chain(callers(&entries).iter().map(String::as_str)));
        assert!(!map.contains_key("workbench__describe_tool"));
        let caller = map.get("agent__summarizer").cloned().unwrap();
        assert_eq!(caller.kind, DraftKind::Agent);
        let found = evidence(&entries, "t1", "c1", &editable(), Some(&caller)).unwrap();
        assert_eq!(found.item.name, "summarizer");
        assert!(found.error.unwrap().contains("no tool named"));
    }

    #[test]
    fn only_calls_that_name_an_agent_plan_or_tool_file_are_editable() {
        let editable = editable();
        let item = |call: &str| editable.item(call).map(|item| (item.kind, item.name));
        assert_eq!(
            item("agent__summarizer"),
            Some((DraftKind::Agent, "summarizer".into()))
        );
        assert_eq!(
            item("plan__scored_search"),
            Some((DraftKind::Plan, "scored_search".into()))
        );
        assert_eq!(
            item("plan__web__plan__digest"),
            Some((DraftKind::Plan, "web__plan__digest".into()))
        );
        assert_eq!(item("user__crawl"), Some((DraftKind::Tool, "crawl".into())));
        assert_eq!(
            item("builtin__infer"),
            Some((DraftKind::Tool, "builtin__infer".into()))
        );
        assert_eq!(
            item("web__tool__search"),
            Some((DraftKind::Tool, "web__tool__search".into()))
        );
        for call in [
            "linear__list_issues",
            "builtin__validate_plan",
            "exit",
            "agent__network_drafter",
            "plan__missing",
            "workbench__set_artifact",
        ] {
            assert_eq!(item(call), None, "{call}");
        }
    }

    #[test]
    fn evidence_carries_the_call_s_input_and_its_error_or_output() {
        let entries = vec![
            called("c1", "plan__scored_search", json!({"query": "ghostty"})),
            result(
                "c1",
                json!({"error": "400 Bad Request: time_range must be one of day, week"}),
                true,
            ),
            called("c2", "agent__summarizer", json!({"message": "sum up"})),
            result("c2", json!("{\"summary\": \"900 words\"}"), false),
        ];
        let failed = evidence(&entries, "t1", "c1", &editable(), None).unwrap();
        assert_eq!(failed.item.kind, ArtifactKind::Plan);
        assert_eq!(failed.item.name, "scored_search");
        assert_eq!(failed.input, json!({"query": "ghostty"}));
        assert_eq!(failed.output, None);
        assert_eq!(
            failed.error.as_deref(),
            Some("400 Bad Request: time_range must be one of day, week")
        );
        assert_eq!(failed.call.as_deref(), Some("c1"));
        let fine = evidence(&entries, "t1", "c2", &editable(), None).unwrap();
        assert_eq!(fine.output, Some(json!({"summary": "900 words"})));
        assert_eq!(fine.error, None);
        let view = evidence_view(&fine);
        assert_eq!(view.item.kind, DraftKind::Agent);
        assert_eq!(view.thread, "t1");
    }

    #[test]
    fn a_call_still_running_or_not_editable_gives_no_evidence() {
        let entries = vec![
            called("c1", "plan__scored_search", json!({})),
            called("c2", "linear__list_issues", json!({})),
            result("c2", json!([]), false),
        ];
        assert!(evidence(&entries, "t1", "c1", &editable(), None)
            .unwrap_err()
            .contains("hasn't returned"));
        assert!(evidence(&entries, "t1", "c2", &editable(), None)
            .unwrap_err()
            .contains("isn't an agent, plan or tool"));
        assert!(evidence(&entries, "t1", "c9", &editable(), None).is_err());
        let named = EditItem {
            kind: DraftKind::Tool,
            name: "list_issues".into(),
        };
        assert_eq!(
            evidence(&entries, "t1", "c2", &editable(), Some(&named))
                .unwrap()
                .item
                .name,
            "list_issues"
        );
    }

    #[test]
    fn a_save_reports_each_file_and_where_it_went() {
        let saved = json!({
            "saved": "saved 2 files",
            "files": [
                {"kind": "tool", "name": "search", "path": "/p/search.yaml", "destination": "pack"},
                {"kind": "plan", "name": "scored_search", "path": "/q/scored_search.yaml", "destination": "file"}
            ],
            "untested": true
        });
        let result = save_result(&saved).unwrap();
        assert_eq!(result.files.len(), 2);
        assert_eq!(result.files[0].destination, "pack");
        assert_eq!(result.files[1].kind, DraftKind::Plan);
        assert!(result.untested);
        assert_eq!(act_message(&saved).as_deref(), Some("saved 2 files"));
        assert_eq!(
            act_message(&json!("discarded")).as_deref(),
            Some("discarded")
        );
        assert!(save_result(&json!("discarded")).is_none());
    }
}
