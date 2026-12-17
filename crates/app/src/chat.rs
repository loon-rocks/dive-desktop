use dive_config::ModelPrice;
use dive_core::agent::doc::AgentSource;
use dive_core::files::{refs_in, refs_in_text, BlobRef};
use dive_core::store::{RunStatus, REAPED_ERROR};
use dive_core::{Entry, EntryBody};
use dive_llm::types::ChatMessage;
use dive_runtime::ops::session::{self, SessionDetail};
use dive_runtime::runtime::Runtime;
use loon_dive_ipc::{
    AgentSummary, AgentUsage, DraftFact, EntryView, FactState, FileView, ModelType, SessionSummary,
    SessionView, ToolCallState, ToolCard, ValueField,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub fn summary(session: &session::SessionSummary) -> SessionSummary {
    SessionSummary {
        id: session.id.clone(),
        title: session.title.clone(),
        message_count: i64::try_from(session.message_count).unwrap_or(i64::MAX),
        updated_at: session.updated_at,
        owner: session.agent.clone(),
        active: session.active.clone(),
        user: session.owner.clone(),
        ..SessionSummary::default()
    }
}

pub fn roles(runtime: &Runtime) -> BTreeMap<String, String> {
    runtime
        .agent_set()
        .iter()
        .map(|doc| (doc.name.clone(), doc.model.clone()))
        .collect()
}

pub fn role_types(runtime: &Runtime) -> BTreeMap<String, ModelType> {
    roles(runtime)
        .into_values()
        .filter_map(|role| {
            let kind = runtime.config.models.kind_of(&role)?;
            Some((role, crate::models::model_type(kind)))
        })
        .collect()
}

pub fn view(
    detail: &SessionDetail,
    prices: &BTreeMap<String, ModelPrice>,
    roles: &BTreeMap<String, String>,
    types: &BTreeMap<String, ModelType>,
) -> SessionView {
    let mut entries = entries(&detail.entries, &detail.summary.agent, prices, roles);
    for entry in &mut entries {
        if let EntryView::Model {
            role: Some(role),
            model_type,
            ..
        } = entry
        {
            *model_type = types.get(role).copied().unwrap_or_default();
        }
    }
    SessionView {
        summary: summary(&detail.summary),
        entries,
        usage: usage(&detail.entries, &detail.spans, prices),
        attachments: Vec::new(),
        editable: Default::default(),
        spans: detail.spans.iter().map(crate::trace::view).collect(),
        live: None,
    }
}

fn span_usage(span: &dive_core::trace::Span) -> dive_core::EntryUsage {
    let count = |key: &str| span.attribute(key).and_then(Value::as_u64).unwrap_or(0);
    dive_core::EntryUsage {
        model: span
            .attribute("gen_ai.request.model")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        input_tokens: count("gen_ai.usage.input_tokens"),
        output_tokens: count("gen_ai.usage.output_tokens"),
        output_image_tokens: count("dive.usage.output_image_tokens"),
        cache_creation_input_tokens: count("gen_ai.usage.cache_creation.input_tokens"),
        cache_read_input_tokens: count("gen_ai.usage.cache_read.input_tokens"),
    }
}

pub fn usage(
    entries: &[Entry],
    spans: &[dive_core::trace::Span],
    prices: &BTreeMap<String, ModelPrice>,
) -> Vec<AgentUsage> {
    let mut rows: Vec<(AgentUsage, bool)> = Vec::new();
    let mut add = |agent: &str, used: &dive_core::EntryUsage| {
        let index = match rows.iter().position(|(row, _)| row.agent == agent) {
            Some(index) => index,
            None => {
                rows.push((
                    AgentUsage {
                        agent: agent.to_string(),
                        calls: 0,
                        input_tokens: 0,
                        output_tokens: 0,
                        image_tokens: 0,
                        images: 0,
                        cost_usd: None,
                    },
                    true,
                ));
                rows.len() - 1
            }
        };
        let (row, all_priced) = &mut rows[index];
        row.calls += 1;
        row.input_tokens +=
            used.input_tokens + used.cache_creation_input_tokens + used.cache_read_input_tokens;
        row.output_tokens += used.output_tokens;
        row.image_tokens += used.output_image_tokens;
        row.images += u64::from(used.output_image_tokens > 0);
        match prices.get(&used.model) {
            Some(price) if *all_priced => {
                row.cost_usd = Some(row.cost_usd.unwrap_or(0.0) + price.cost(&used.into()));
            }
            _ => {
                *all_priced = false;
                row.cost_usd = None;
            }
        }
    };
    for entry in entries {
        if let Some(used) = &entry.usage {
            add(&entry.author, used);
        }
    }
    let rounds: std::collections::HashSet<&str> = entries
        .iter()
        .filter(|entry| entry.usage.is_some())
        .filter_map(|entry| entry.span_id.as_deref())
        .collect();
    let turns: HashMap<&str, &str> = spans
        .iter()
        .filter(|span| span.parent_span_id.is_none())
        .map(|span| (span.trace_id.as_str(), span.name.as_str()))
        .collect();
    for span in spans {
        if span.kind != dive_core::trace::SpanKind::Model || rounds.contains(span.span_id.as_str())
        {
            continue;
        }
        let site = span
            .attribute("dive.site")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let author = turns
            .get(span.trace_id.as_str())
            .copied()
            .unwrap_or_default();
        add(&attributed(site, author), &span_usage(span));
    }
    rows.into_iter().map(|(row, _)| row).collect()
}

pub fn attributed(site: &str, author: &str) -> String {
    site.rsplit_once("agent__")
        .map(|(_, rest)| rest.split('/').next().unwrap_or_default().to_string())
        .filter(|agent| !agent.is_empty())
        .unwrap_or_else(|| author.to_string())
}

struct SubagentCall<'a> {
    view: usize,
    agent: &'a str,
    caller: &'a str,
    input: &'a Value,
    messages: Vec<&'a ChatMessage>,
    ms: Option<u64>,
    call: Option<String>,
}

#[derive(Default)]
struct Subagents<'a> {
    open: Option<SubagentCall<'a>>,
    calls: Vec<(&'a dive_llm::types::ToolCall, bool)>,
    timed: HashMap<String, usize>,
}

impl<'a> Subagents<'a> {
    fn called(&mut self, message: &'a ChatMessage) {
        if let ChatMessage::Assistant { tool_calls, .. } = message {
            self.calls
                .extend(tool_calls.iter().map(|call| (call, false)));
        }
    }

    fn start(
        &mut self,
        views: &mut Vec<EntryView>,
        entry: &'a Entry,
        agent: &'a str,
        caller: &'a str,
        input: &'a Value,
    ) {
        self.close(views, None, false, None);
        let call = self
            .calls
            .iter_mut()
            .find(|(call, claimed)| {
                !*claimed && dive_core::agent::conversation::starts_run(call, agent, input)
            })
            .map(|(call, claimed)| {
                *claimed = true;
                call.id.clone()
            });
        views.push(EntryView::Subagent {
            caller: caller.to_string(),
            agent: agent.to_string(),
            finished: false,
            steps: 0,
            node: None,
            tools: Vec::new(),
            status: None,
            summary: None,
            is_error: true,
            seconds: None,
        });
        self.open = Some(SubagentCall {
            view: views.len() - 1,
            agent,
            caller,
            input,
            messages: Vec::new(),
            ms: entry.ms,
            call,
        });
    }

    fn close(
        &mut self,
        views: &mut [EntryView],
        output: Option<&Value>,
        final_: bool,
        ms: Option<u64>,
    ) {
        let Some(call) = self.open.take() else {
            return;
        };
        let ms = call.ms.or(ms);
        if let (None, Some(id)) = (ms, &call.call) {
            self.timed.insert(id.clone(), call.view);
        }
        let status = output.and_then(|output| output["status"].as_str());
        views[call.view] = EntryView::Subagent {
            caller: call.caller.to_string(),
            agent: call.agent.to_string(),
            finished: final_,
            steps: call.messages.len(),
            node: call.input["node"].as_str().map(str::to_string),
            tools: subagent_tools(call.messages.iter().copied()),
            status: status.map(str::to_string),
            summary: output.and_then(outcome_summary),
            is_error: !final_ || status == Some("failed"),
            seconds: ms.map(seconds),
        };
    }

    fn returned(&mut self, views: &mut [EntryView], id: &str, ms: Option<u64>) {
        let Some(view) = self.timed.remove(id) else {
            return;
        };
        if let Some(EntryView::Subagent { seconds, .. }) = views.get_mut(view) {
            *seconds = seconds.or(ms.map(self::seconds));
        }
    }

    fn ended(&mut self) {
        self.calls.clear();
        self.timed.clear();
    }
}

fn seconds(ms: u64) -> f64 {
    ms as f64 / 1000.0
}

pub fn entries(
    entries: &[Entry],
    agent: &str,
    prices: &BTreeMap<String, ModelPrice>,
    roles: &BTreeMap<String, String>,
) -> Vec<EntryView> {
    let mut views = Vec::new();
    let mut cards = Cards::default();
    let mut subagents = Subagents::default();
    let mut active = agent.to_string();
    let mut run_start = 0;
    for entry in entries {
        match &entry.body {
            EntryBody::Message { message } if !entry.path.is_empty() => {
                if let Some(open) = &mut subagents.open {
                    open.messages.push(message);
                    continue;
                }
            }
            EntryBody::AgentStarted {
                agent,
                caller,
                input,
            } => {
                subagents.start(&mut views, entry, agent, caller, input);
                continue;
            }
            EntryBody::AgentFinished { output, final_, .. } => {
                subagents.close(&mut views, Some(output), *final_, entry.ms);
                continue;
            }
            _ => {}
        }
        subagents.close(&mut views, None, false, None);
        match &entry.body {
            EntryBody::Message { message } => {
                if let (Some(used), ChatMessage::Assistant { .. }) = (&entry.usage, message) {
                    views.push(EntryView::Model {
                        author: entry.author.clone(),
                        role: roles.get(&entry.author).cloned(),
                        model_type: ModelType::Chat,
                        model: used.model.clone(),
                        input_tokens: used.input_tokens
                            + used.cache_creation_input_tokens
                            + used.cache_read_input_tokens,
                        output_tokens: used.output_tokens,
                        image_tokens: used.output_image_tokens,
                        ms: entry.ms,
                        cost_micros: prices
                            .get(&used.model)
                            .map(|price| (price.cost(&used.into()) * 1_000_000.0).round() as u64),
                        at: Some(entry.at),
                        span: entry.span_id.clone(),
                    });
                }
                if matches!(message, ChatMessage::Assistant { .. }) {
                    active.clone_from(&entry.author);
                    subagents.called(message);
                }
                push_message(
                    &mut views,
                    &mut cards,
                    &entry.author,
                    message,
                    entry.ms,
                    entry.at,
                );
                if let ChatMessage::ToolResult { tool_call_id, .. } = message {
                    subagents.returned(&mut views, tool_call_id, entry.ms);
                    if let Some(id) = &entry.span_id {
                        let found = views.iter_mut().rev().find(
                            |view| matches!(view, EntryView::Tool { id, .. } if id == tool_call_id),
                        );
                        if let Some(EntryView::Tool { span, .. }) = found {
                            *span = Some(id.clone());
                        }
                    }
                }
            }
            EntryBody::Handoff {
                from,
                to,
                message,
                via,
            } => {
                active.clone_from(to);
                views.push(EntryView::Handoff {
                    from: from.clone(),
                    to: to.clone(),
                    message: message.clone(),
                    back: via.as_deref() == Some("transfer_back"),
                })
            }
            EntryBody::RunStarted(_) => run_start = views.len(),
            EntryBody::RunEnded(ended) => {
                subagents.ended();
                if matches!(
                    ended.status,
                    RunStatus::Completed | RunStatus::Queued | RunStatus::Suspended
                ) {
                    continue;
                }
                let mut index = 0;
                views.retain(|view| {
                    index += 1;
                    index <= run_start
                        || !matches!(
                            view,
                            EntryView::Tool {
                                state: ToolCallState::Pending,
                                ..
                            }
                        )
                });
                if ended.status == RunStatus::Failed {
                    let error = match ended.error.as_deref() {
                        Some(REAPED_ERROR) => reaped(entry.seq),
                        Some(error) => error.to_string(),
                        None => ended.status.as_str().to_string(),
                    };
                    views.push(EntryView::Failed {
                        author: active.clone(),
                        error,
                    });
                }
            }
            _ => {}
        }
    }
    subagents.close(&mut views, None, false, None);
    views
}

fn reaped(seq: u64) -> String {
    format!(
        "Lost connection to the shared store, or the app running this turn quit; the turn was stopped after entry {}",
        seq.saturating_sub(1)
    )
}

const SUMMARY_VALUE: usize = 40;
const SUMMARY_TOTAL: usize = 90;

fn clip(text: &str, limit: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let cut: String = flat.chars().take(limit.saturating_sub(1)).collect();
    format!("{cut}\u{2026}")
}

pub fn arguments_yaml(arguments: &serde_json::Value) -> Option<String> {
    let empty = match arguments {
        serde_json::Value::Null => true,
        serde_json::Value::Object(fields) => fields.is_empty(),
        _ => false,
    };
    if empty {
        return None;
    }
    serde_yaml::to_string(arguments)
        .ok()
        .map(|text| text.trim_end().to_string())
}

pub fn error_text(content: &serde_json::Value) -> String {
    let text = match content {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Object(fields) => match fields.get("error") {
            Some(serde_json::Value::String(text))
                if fields
                    .keys()
                    .all(|key| key == "error" || key == "needs_sign_in") =>
            {
                text.clone()
            }
            _ => return arguments_yaml(content).unwrap_or_default(),
        },
        other => return arguments_yaml(other).unwrap_or_else(|| other.to_string()),
    };
    let detail = text.match_indices(": {").find_map(|(at, _)| {
        serde_json::from_str::<serde_json::Value>(&text[at + 2..])
            .ok()
            .and_then(|value| arguments_yaml(&value))
            .map(|yaml| format!("{}:\n{yaml}", &text[..at]))
    });
    detail.unwrap_or(text)
}

fn chars(count: usize) -> String {
    if count < 1000 {
        format!("{count} chars")
    } else {
        format!("{:.1}k chars", count as f64 / 1000.0)
    }
}

fn byte_size(bytes: u64) -> String {
    match bytes {
        0..=999 => format!("{bytes}\u{a0}B"),
        1_000..=999_999 => format!("{}\u{a0}KB", (bytes as f64 / 1_000.0).round()),
        _ => format!("{:.1}\u{a0}MB", bytes as f64 / 1_000_000.0),
    }
}

fn kind_word(mime: &str) -> &'static str {
    if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("audio/") {
        "audio"
    } else {
        "file"
    }
}

fn file_in(
    value: &serde_json::Value,
) -> Option<(BlobRef, Option<&serde_json::Map<String, serde_json::Value>>)> {
    match value {
        serde_json::Value::String(text) => BlobRef::parse(text).map(|blob| (blob, None)),
        serde_json::Value::Object(fields) => fields
            .get("ref")
            .and_then(serde_json::Value::as_str)
            .and_then(BlobRef::parse)
            .map(|blob| (blob, Some(fields))),
        _ => None,
    }
}

fn file_view(
    blob: &BlobRef,
    details: Option<&serde_json::Map<String, serde_json::Value>>,
) -> FileView {
    let number = |key: &str| {
        details
            .and_then(|fields| fields.get(key))
            .and_then(serde_json::Value::as_u64)
    };
    let mime = details
        .and_then(|fields| fields.get("mime"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or(blob.mime())
        .to_string();
    let mut parts = Vec::new();
    if let Some(name) = details
        .and_then(|fields| fields.get("name"))
        .and_then(serde_json::Value::as_str)
    {
        parts.push(name.to_string());
    }
    if let (Some(width), Some(height)) = (number("width"), number("height")) {
        parts.push(format!("{width}\u{a0}\u{d7}\u{a0}{height}"));
    }
    parts.push(blob.extension().to_ascii_uppercase());
    if let Some(bytes) = number("bytes") {
        parts.push(byte_size(bytes));
    }
    FileView {
        blob: blob.to_string(),
        mime,
        summary: parts.join(" \u{b7} "),
    }
}

fn value_field(key: &str, value: &serde_json::Value) -> ValueField {
    if let Some((blob, details)) = file_in(value) {
        let file = file_view(&blob, details);
        let preview = match details {
            Some(fields) => match fields.get("bytes").and_then(serde_json::Value::as_u64) {
                Some(bytes) => format!("{} \u{b7} {}", file.mime, byte_size(bytes)),
                None => file.mime.clone(),
            },
            None => kind_word(&file.mime).to_string(),
        };
        let children = details
            .map(|fields| {
                fields
                    .iter()
                    .map(|(key, value)| plain_field(key, value))
                    .collect()
            })
            .unwrap_or_default();
        let field = plain_field(key, value);
        return ValueField {
            preview,
            thumb: file.is_image().then(|| file.blob.clone()),
            file: Some(file),
            children,
            ..field
        };
    }
    if let serde_json::Value::String(text) = value {
        return ValueField {
            named: refs_in_text(text)
                .iter()
                .map(|blob| file_view(blob, None))
                .collect(),
            ..plain_field(key, value)
        };
    }
    if refs_in(value).is_empty() {
        return plain_field(key, value);
    }
    let children: Vec<ValueField> = match value {
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| value_field(&index.to_string(), item))
            .collect(),
        serde_json::Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| value_field(key, value))
            .collect(),
        _ => return plain_field(key, value),
    };
    let files: Vec<&FileView> = children
        .iter()
        .filter_map(|child| child.file.as_ref())
        .collect();
    let preview = if value.is_array() && files.len() == children.len() {
        let word = kind_word(&files[0].mime);
        match files.as_slice() {
            [only] => format!("1 {word} \u{b7} {}", only.summary),
            many => format!("{} {word}s", many.len()),
        }
    } else if value.is_array() {
        format!(
            "{} item{}",
            children.len(),
            if children.len() == 1 { "" } else { "s" }
        )
    } else {
        children
            .iter()
            .map(|child| {
                let shown = match &child.file {
                    Some(file) => kind_word(&file.mime).to_string(),
                    None => child.preview.clone(),
                };
                format!("{}: {shown}", child.key)
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    ValueField {
        thumb: value
            .is_array()
            .then(|| children.iter().find_map(|child| child.thumb.clone()))
            .flatten(),
        preview,
        children,
        ..plain_field(key, value)
    }
}

fn plain_field(key: &str, value: &serde_json::Value) -> ValueField {
    let (preview, text, structured) = match value {
        serde_json::Value::String(text) => {
            let lines = text.lines().count();
            let preview = if lines <= 1 && text.chars().count() <= 80 {
                text.clone()
            } else {
                format!(
                    "text \u{b7} {lines} lines \u{b7} {}",
                    chars(text.chars().count())
                )
            };
            (preview, text.clone(), false)
        }
        serde_json::Value::Array(items) => (
            format!(
                "{} item{}",
                items.len(),
                if items.len() == 1 { "" } else { "s" }
            ),
            arguments_yaml(value).unwrap_or_default(),
            true,
        ),
        serde_json::Value::Object(fields) => (
            format!(
                "{} key{}",
                fields.len(),
                if fields.len() == 1 { "" } else { "s" }
            ),
            arguments_yaml(value).unwrap_or_default(),
            true,
        ),
        other => (other.to_string(), other.to_string(), false),
    };
    ValueField {
        key: key.to_string(),
        preview,
        text,
        structured,
        ..Default::default()
    }
}

pub fn value_fields(content: &serde_json::Value) -> Vec<ValueField> {
    match content {
        serde_json::Value::Null => Vec::new(),
        serde_json::Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| value_field(key, value))
            .collect(),
        other => vec![value_field("result", other)],
    }
}

pub fn summarize(arguments: &serde_json::Value) -> String {
    let Some(fields) = arguments.as_object() else {
        return String::new();
    };
    let parts: Vec<String> = fields
        .iter()
        .filter_map(|(key, value)| {
            let shown = match value {
                serde_json::Value::String(text) if !text.trim().is_empty() => text.clone(),
                serde_json::Value::Number(number) => number.to_string(),
                serde_json::Value::Bool(flag) => flag.to_string(),
                _ => return None,
            };
            Some(format!("{key} {}", clip(&shown, SUMMARY_VALUE)))
        })
        .collect();
    clip(&parts.join(" \u{b7} "), SUMMARY_TOTAL)
}

const SUBAGENT_SUMMARY: usize = 240;

pub fn outcome_summary(output: &Value) -> Option<String> {
    output["summary"]
        .as_str()
        .or_else(|| output["error"].as_str())
        .or_else(|| output.as_str())
        .map(|text| clip(text, SUBAGENT_SUMMARY))
        .filter(|text| !text.is_empty())
}

fn subagent_tools<'a>(
    messages: impl IntoIterator<Item = &'a ChatMessage>,
) -> Vec<(String, Option<bool>)> {
    let mut tools: Vec<(String, String, Option<bool>)> = Vec::new();
    for message in messages {
        match message {
            ChatMessage::Assistant { tool_calls, .. } => tools.extend(
                tool_calls
                    .iter()
                    .map(|call| (call.id.clone(), call.name.clone(), None)),
            ),
            ChatMessage::ToolResult {
                tool_call_id,
                is_error,
                ..
            } => {
                if let Some(tool) = tools.iter_mut().find(|(id, _, _)| id == tool_call_id) {
                    tool.2 = Some(!*is_error);
                }
            }
            ChatMessage::User { .. } => {}
        }
    }
    tools
        .into_iter()
        .map(|(_, name, done)| (name, done))
        .collect()
}

pub const SET_INTERVIEW: &str = "workbench__set_interview";
pub const PROPOSE_DESIGNS: &str = "workbench__propose_designs";
pub const SET_SKETCH: &str = "workbench__set_sketch";
pub const TEST_NETWORK: &str = "workbench__test_network";

#[derive(Default)]
pub struct Cards {
    confidence: Option<u8>,
    interviewed: bool,
    confirmed: bool,
    tests: HashMap<String, String>,
}

fn fact_state(state: &str) -> FactState {
    match state {
        "known" => FactState::Known,
        "asking" => FactState::Asking,
        "missing" => FactState::Missing,
        _ => FactState::Guess,
    }
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().trim().to_string()
}

impl Cards {
    pub fn call(&mut self, name: &str, arguments: &Value, id: &str) -> Option<ToolCard> {
        match name {
            SET_INTERVIEW => {
                self.interviewed = true;
                let confidence = arguments["confidence"].as_u64().map(|n| n.min(100) as u8);
                self.confidence = confidence.or(self.confidence);
                Some(interview_card(arguments, confidence.unwrap_or(0)))
            }
            PROPOSE_DESIGNS => {
                let text = text_of(arguments, "reply");
                (!text.is_empty()).then_some(ToolCard::Reply { text })
            }
            TEST_NETWORK => {
                self.tests
                    .insert(id.to_string(), text_of(arguments, "entry"));
                None
            }
            _ => None,
        }
    }

    pub fn result(
        &mut self,
        name: &str,
        id: &str,
        content: &Value,
        is_error: bool,
    ) -> Option<ToolCard> {
        match name {
            SET_SKETCH if !is_error && self.interviewed && !self.confirmed => {
                self.confirmed = true;
                Some(ToolCard::Confirmed {
                    confidence: self.confidence,
                })
            }
            TEST_NETWORK if !is_error => {
                let report = match content {
                    Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
                    other => other.clone(),
                };
                let passed = report["passed"].as_bool()?;
                Some(ToolCard::Test {
                    entry: self.tests.remove(id).unwrap_or_default(),
                    passed,
                    answer: report["answer"].as_str().unwrap_or_default().to_string(),
                })
            }
            _ => None,
        }
    }
}

fn interview_card(arguments: &Value, confidence: u8) -> ToolCard {
    let reply = text_of(arguments, "reply");
    let question = text_of(arguments, "question");
    let guess = text_of(arguments, "guess");
    if !question.is_empty() && !guess.is_empty() {
        let intro = reply
            .split("Question:")
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        return ToolCard::Interview {
            intro,
            confidence,
            missing: text_of(arguments, "missing"),
            question,
            guess,
        };
    }
    let facts: Vec<DraftFact> = arguments["facts"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|fact| DraftFact {
            label: text_of(fact, "label"),
            text: text_of(fact, "text"),
            state: fact_state(fact["state"].as_str().unwrap_or_default()),
            previous: fact["previous"]
                .as_str()
                .map(str::to_string)
                .filter(|previous| !previous.is_empty()),
        })
        .filter(|fact| !fact.label.is_empty())
        .collect();
    if !facts.is_empty() && reply.to_lowercase().contains("yes, no, or refine") {
        let first = reply.lines().next().unwrap_or_default().trim();
        let intro = if first.starts_with('-') || first.starts_with('*') {
            String::new()
        } else {
            first.to_string()
        };
        return ToolCard::Restate { intro, facts };
    }
    ToolCard::Reply { text: reply }
}

fn push_message(
    views: &mut Vec<EntryView>,
    cards: &mut Cards,
    author: &str,
    message: &ChatMessage,
    took: Option<u64>,
    at: i64,
) {
    match message {
        ChatMessage::User { .. } if author.starts_with("context:") => {}
        ChatMessage::User { content, .. } if author.starts_with("error:") => {
            views.push(EntryView::Failed {
                author: author.trim_start_matches("error:").to_string(),
                error: content.clone(),
            })
        }
        ChatMessage::User { content, images } => views.push(EntryView::User {
            text: content.clone(),
            at: Some(at),
            images: images.clone(),
        }),
        ChatMessage::Assistant {
            content,
            tool_calls,
            ..
        } => {
            if let Some(text) = content.as_ref().filter(|text| !text.trim().is_empty()) {
                views.push(EntryView::Agent {
                    author: author.to_string(),
                    text: text.clone(),
                });
            }
            views.extend(tool_calls.iter().map(|call| EntryView::Tool {
                id: call.id.clone(),
                author: author.to_string(),
                name: call.name.clone(),
                state: ToolCallState::Pending,
                summary: summarize(&call.arguments),
                ms: None,
                card: cards.call(&call.name, &call.arguments, &call.id),
                span: None,
                input: value_fields(&call.arguments),
                error: None,
                needs_sign_in: None,
                output: Vec::new(),
            }));
        }
        ChatMessage::ToolResult {
            tool_call_id,
            content,
            is_error,
        } => {
            let pending = views
                .iter_mut()
                .rev()
                .find(|view| matches!(view, EntryView::Tool { id, .. } if id == tool_call_id));
            if let Some(EntryView::Tool {
                name,
                state,
                ms,
                card,
                error,
                needs_sign_in,
                output,
                ..
            }) = pending
            {
                *error = is_error.then(|| error_text(content));
                *needs_sign_in = content["needs_sign_in"].as_str().map(str::to_string);
                if !*is_error {
                    *output = value_fields(content);
                }
                *state = if *is_error {
                    ToolCallState::Failed
                } else {
                    ToolCallState::Done
                };
                *ms = took;
                if let Some(found) = cards.result(name, tool_call_id, content, *is_error) {
                    *card = Some(found);
                }
            }
        }
    }
}

pub fn agents(runtime: &Runtime) -> Vec<AgentSummary> {
    let context = runtime.list_context_or_default();
    let mut agents: Vec<AgentSummary> = runtime
        .agent_set()
        .iter()
        .map(|doc| AgentSummary {
            scope: crate::catalog::agent_scope(&context, &doc),
            missing: crate::catalog::agent_missing(&context, &doc.name),
            name: doc.name.clone(),
            description: doc.description.clone(),
            source: match &doc.source {
                AgentSource::Builtin => "Built-in".to_string(),
                AgentSource::File(path) => crate::workspace::abbreviate(path),
                AgentSource::Pack { source, .. } => format!("{} pack", source.name),
                AgentSource::Catalog { .. } => doc.source.describe(),
            },
        })
        .collect();
    agents.sort_by(|a, b| a.name.cmp(&b.name));
    agents
}

pub fn is_openable_link(url: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

pub fn session_folder(data_dir: &std::path::Path, id: &str) -> Result<std::path::PathBuf, String> {
    let plain = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !plain {
        return Err(format!("{id:?} isn't a session id"));
    }
    let folder = data_dir.join("sessions").join(id);
    if !folder.is_dir() {
        return Err(format!("{} doesn't exist", folder.display()));
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dive_llm::types::ToolCall;
    use serde_json::json;

    fn entry(seq: u64, author: &str, body: EntryBody) -> Entry {
        dive_core::NewEntry::new(author, body).into_entry(seq, "run", 0)
    }

    fn message(message: ChatMessage) -> EntryBody {
        EntryBody::Message { message }
    }

    fn nested(seq: u64, agent: &str, said: ChatMessage) -> Entry {
        dive_core::NewEntry::message(agent, said)
            .at_path(&format!("agent:{agent}"), Some(seq))
            .into_entry(seq, "run", 0)
    }

    fn run_ended(seq: u64, ended: dive_core::store::RunEnded) -> Entry {
        entry(
            seq,
            dive_core::store::RUN_AUTHOR,
            EntryBody::RunEnded(ended),
        )
    }

    fn drafter_calls() -> Vec<ChatMessage> {
        vec![
            ChatMessage::Assistant {
                content: None,
                tool_calls: vec![ToolCall {
                    id: "b".into(),
                    name: "builtin__try_tool".into(),
                    arguments: json!({}),
                }],
                thinking: Default::default(),
            },
            ChatMessage::ToolResult {
                tool_call_id: "b".into(),
                content: json!({}),
                is_error: false,
            },
        ]
    }

    fn drafted(seconds: Option<f64>) -> EntryView {
        EntryView::Subagent {
            caller: "network_drafter".into(),
            agent: "tool_drafter".into(),
            finished: true,
            steps: 2,
            node: Some("crawl".into()),
            tools: vec![("builtin__try_tool".into(), Some(true))],
            status: Some("drafted".into()),
            summary: Some("Drafted and tried.".into()),
            is_error: false,
            seconds,
        }
    }

    fn drafter_run(started_ms: Option<u64>) -> Vec<Entry> {
        let mut started = entry(
            2,
            "network_drafter",
            EntryBody::AgentStarted {
                agent: "tool_drafter".into(),
                caller: "network_drafter".into(),
                input: json!({"node": "crawl"}),
            },
        );
        started.ms = started_ms;
        let mut run = vec![started];
        run.extend(
            drafter_calls()
                .into_iter()
                .map(|said| nested(2, "tool_drafter", said)),
        );
        run.push(entry(
            5,
            "network_drafter",
            EntryBody::AgentFinished {
                agent: "tool_drafter".into(),
                output: json!({"status": "drafted", "summary": "Drafted and tried."}),
                final_: true,
            },
        ));
        run
    }

    #[test]
    fn a_migrated_failed_turn_s_error_author_is_shown_as_its_agent_s_failure() {
        let session = vec![
            entry(0, "user", message(ChatMessage::user("test it"))),
            entry(
                1,
                "error:network_editor",
                message(ChatMessage::user("LLM call failed: provider returned 400")),
            ),
        ];
        let views = entries(&session, "chat", &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(
            views.last(),
            Some(&EntryView::Failed {
                author: "network_editor".into(),
                error: "LLM call failed: provider returned 400".into(),
            })
        );
    }

    #[test]
    fn persisted_entries_become_messages_tool_calls_handoffs_and_subagent_runs() {
        let entries = vec![
            entry(1, "user", message(ChatMessage::user("Notes?"))),
            entry(
                2,
                "triage",
                message(ChatMessage::Assistant {
                    content: Some("  ".into()),
                    tool_calls: vec![
                        ToolCall {
                            id: "c1".into(),
                            name: "github__tool__git_log".into(),
                            arguments: json!({}),
                        },
                        ToolCall {
                            id: "c2".into(),
                            name: "github__tool__gh_release".into(),
                            arguments: json!({}),
                        },
                    ],
                    thinking: Vec::new(),
                }),
            ),
            entry(
                3,
                "triage",
                message(ChatMessage::ToolResult {
                    tool_call_id: "c1".into(),
                    content: json!({}),
                    is_error: false,
                }),
            ),
            entry(
                4,
                "triage",
                message(ChatMessage::ToolResult {
                    tool_call_id: "c2".into(),
                    content: json!("boom"),
                    is_error: true,
                }),
            ),
            entry(
                5,
                "triage",
                EntryBody::Handoff {
                    from: "triage".into(),
                    to: "release_notes".into(),
                    message: "yours".into(),
                    via: None,
                },
            ),
            entry(
                6,
                "release_notes",
                EntryBody::AgentStarted {
                    agent: "reviewer".into(),
                    caller: "release_notes".into(),
                    input: json!({}),
                },
            ),
            nested(6, "reviewer", ChatMessage::user("check")),
            entry(
                6,
                "release_notes",
                EntryBody::AgentFinished {
                    agent: "reviewer".into(),
                    output: json!("ok"),
                    final_: true,
                },
            ),
            entry(
                7,
                "release_notes",
                message(ChatMessage::Assistant {
                    content: Some("Done.".into()),
                    tool_calls: Vec::new(),
                    thinking: Vec::new(),
                }),
            ),
            entry(
                8,
                "release_notes",
                EntryBody::Handoff {
                    from: "release_notes".into(),
                    to: "triage".into(),
                    message: String::new(),
                    via: Some("transfer_back".into()),
                },
            ),
        ];
        let views = super::entries(&entries, "chat", &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(
            views[0],
            EntryView::User {
                text: "Notes?".into(),
                at: Some(0),
                images: Vec::new(),
            }
        );
        assert!(
            matches!(&views[1], EntryView::Tool { name, state: ToolCallState::Done, .. } if name == "github__tool__git_log")
        );
        assert!(matches!(
            &views[2],
            EntryView::Tool {
                state: ToolCallState::Failed,
                ..
            }
        ));
        assert!(matches!(&views[3], EntryView::Handoff { back: false, .. }));
        assert!(matches!(
            &views[4],
            EntryView::Subagent {
                finished: true,
                steps: 1,
                ..
            }
        ));
        assert_eq!(
            views[5],
            EntryView::Agent {
                author: "release_notes".into(),
                text: "Done.".into()
            }
        );
        assert!(matches!(&views[6], EntryView::Handoff { back: true, .. }));
        assert_eq!(views.len(), 7, "blank assistant text is not shown");
    }

    #[test]
    fn only_web_and_mail_links_open() {
        assert!(is_openable_link("https://steamdb.info/app/690790"));
        assert!(is_openable_link("mailto:me@example.com"));
        assert!(!is_openable_link("file:///etc/passwd"));
        assert!(!is_openable_link("javascript:alert(1)"));
        assert!(!is_openable_link("/relative"));
    }

    #[test]
    fn a_session_folder_must_be_a_plain_id_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("sessions/abc123")).unwrap();
        assert!(session_folder(dir.path(), "abc123").is_ok());
        assert!(session_folder(dir.path(), "../abc123").is_err());
        assert!(session_folder(dir.path(), "missing").is_err());
    }

    #[test]
    fn tool_arguments_become_a_short_summary_of_their_plain_values() {
        let summary = super::summarize(&serde_json::json!({
            "base": "v0.15.0",
            "head": "HEAD",
            "limit": 20,
            "filters": {"skip": true}
        }));
        assert_eq!(summary, "base v0.15.0 \u{b7} head HEAD \u{b7} limit 20");
        let long = super::summarize(&serde_json::json!({"query": "x".repeat(200)}));
        assert!(long.chars().count() <= 90, "{long}");
        assert!(long.ends_with('\u{2026}'), "{long}");
        assert_eq!(super::summarize(&serde_json::json!("plain")), "");
    }

    #[test]
    fn usage_totals_each_agent_s_model_calls_and_prices_only_when_every_model_is_priced() {
        let used = |author: &str, model: &str, input: u64, output: u64| {
            let mut entry = entry(
                0,
                author,
                message(ChatMessage::Assistant {
                    content: Some("x".into()),
                    tool_calls: Vec::new(),
                    thinking: Vec::new(),
                }),
            );
            entry.usage = Some(dive_core::EntryUsage {
                model: model.into(),
                input_tokens: input,
                output_tokens: output,
                output_image_tokens: 0,
                cache_creation_input_tokens: 0,
                cache_read_input_tokens: 0,
            });
            entry
        };
        let entries = vec![
            used("triage", "priced", 1_000_000, 0),
            used("triage", "priced", 0, 1_000_000),
            used("release_notes", "unpriced", 10, 5),
        ];
        let prices = std::collections::BTreeMap::from([(
            "priced".to_string(),
            dive_config::ModelPrice {
                input: 3.0,
                output: 15.0,
                output_image: None,
                cache_write: None,
                cache_read: None,
                tiers: Vec::new(),
                source: None,
            },
        )]);
        let rows = super::usage(&entries, &[], &prices);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].agent.as_str(), rows[0].calls), ("triage", 2));
        assert_eq!(rows[0].cost_usd, Some(18.0));
        assert_eq!((rows[1].input_tokens, rows[1].output_tokens), (10, 5));
        assert_eq!(rows[1].cost_usd, None);
    }

    #[test]
    fn a_tool_result_s_duration_lands_on_its_call() {
        let mut result = entry(
            1,
            "triage",
            message(ChatMessage::ToolResult {
                tool_call_id: "c1".into(),
                content: json!({}),
                is_error: false,
            }),
        );
        result.ms = Some(1400);
        let views = super::entries(
            &[
                entry(
                    0,
                    "triage",
                    message(ChatMessage::Assistant {
                        content: None,
                        tool_calls: vec![dive_llm::types::ToolCall {
                            id: "c1".into(),
                            name: "t".into(),
                            arguments: json!({}),
                        }],
                        thinking: Vec::new(),
                    }),
                ),
                result,
            ],
            "chat",
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(matches!(&views[0], EntryView::Tool { ms: Some(1400), .. }));
    }

    #[test]
    fn a_model_response_with_usage_comes_before_what_it_said_with_its_time_and_price() {
        let mut said = entry(
            0,
            "researcher",
            message(ChatMessage::Assistant {
                content: Some("Hi.".into()),
                tool_calls: Vec::new(),
                thinking: Vec::new(),
            }),
        );
        said.at = 5_000;
        said.ms = Some(1400);
        said.usage = Some(dive_core::EntryUsage {
            model: "haiku".into(),
            input_tokens: 2000,
            output_tokens: 100,
            output_image_tokens: 0,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 1000,
        });
        let prices = BTreeMap::from([(
            "haiku".to_string(),
            ModelPrice {
                input: 1.0,
                output: 5.0,
                output_image: None,
                cache_write: None,
                cache_read: Some(0.0),
                tiers: Vec::new(),
                source: None,
            },
        )]);
        let views = super::entries(
            &[said],
            "chat",
            &prices,
            &BTreeMap::from([("researcher".to_string(), "chat".to_string())]),
        );
        assert_eq!(
            views[0],
            EntryView::Model {
                author: "researcher".into(),
                role: Some("chat".into()),
                model_type: ModelType::Chat,
                model: "haiku".into(),
                input_tokens: 3000,
                output_tokens: 100,
                image_tokens: 0,
                ms: Some(1400),
                cost_micros: Some(2500),
                at: Some(5_000),
                span: None,
            }
        );
        assert!(matches!(&views[1], EntryView::Agent { text, .. } if text == "Hi."));
        assert!(matches!(
            super::entries(
                std::slice::from_ref(&entry(0, "a", message(ChatMessage::user("x")))),
                "chat",
                &prices,
                &BTreeMap::new()
            )[0],
            EntryView::User { at: Some(0), .. }
        ));
    }

    fn calls(calls: Vec<(&str, &str, serde_json::Value)>) -> EntryBody {
        message(ChatMessage::Assistant {
            content: None,
            tool_calls: calls
                .into_iter()
                .map(|(id, name, arguments)| ToolCall {
                    id: id.into(),
                    name: name.into(),
                    arguments,
                })
                .collect(),
            thinking: Default::default(),
        })
    }

    fn result(id: &str, content: serde_json::Value) -> EntryBody {
        message(ChatMessage::ToolResult {
            tool_call_id: id.into(),
            content,
            is_error: false,
        })
    }

    fn card(views: &[EntryView], id: &str) -> Option<ToolCard> {
        views.iter().find_map(|view| match view {
            EntryView::Tool {
                id: found, card, ..
            } if found == id => card.clone(),
            _ => None,
        })
    }

    #[test]
    fn workbench_calls_carry_interview_restate_confirm_and_test_cards() {
        let drafter = "network_drafter";
        let session = vec![
            entry(
                1,
                drafter,
                calls(vec![(
                    "i1",
                    SET_INTERVIEW,
                    json!({
                        "reply": "My read: a research agent.\n\nQuestion: Does crawl4ai need a key?",
                        "confidence": 70,
                        "missing": "auth",
                        "question": "Does crawl4ai need a key?",
                        "guess": "No auth on either.",
                        "facts": [{"label": "Outcome", "text": "research agent", "state": "known"}]
                    }),
                )]),
            ),
            entry(2, drafter, result("i1", json!({"shown": true}))),
            entry(
                3,
                drafter,
                calls(vec![(
                    "i2",
                    SET_INTERVIEW,
                    json!({
                        "reply": "Here's what I'll build:\n- Outcome: research agent\n\nYes, no, or refine?",
                        "confidence": 90,
                        "facts": [
                            {"label": "Outcome", "text": "research agent", "state": "known"},
                            {"label": "Auth", "text": "Bearer key", "state": "guess"}
                        ]
                    }),
                )]),
            ),
            entry(4, drafter, result("i2", json!({"shown": true}))),
            entry(5, drafter, calls(vec![("s1", SET_SKETCH, json!({}))])),
            entry(6, drafter, result("s1", json!({"ok": true}))),
            entry(7, drafter, calls(vec![("s2", SET_SKETCH, json!({}))])),
            entry(8, drafter, result("s2", json!({"ok": true}))),
            entry(
                9,
                drafter,
                calls(vec![(
                    "t1",
                    TEST_NETWORK,
                    json!({"entry": "researcher", "message": "hi"}),
                )]),
            ),
            entry(
                10,
                drafter,
                result(
                    "t1",
                    json!({"passed": true, "ran": ["researcher"], "answer": "NVDA is $180."}),
                ),
            ),
        ];
        let mut session = session;
        session.insert(
            0,
            entry(
                0,
                "context:network_drafter",
                message(ChatMessage::user("## Model roles")),
            ),
        );
        let views = entries(&session, "chat", &BTreeMap::new(), &BTreeMap::new());
        assert!(!views
            .iter()
            .any(|view| matches!(view, EntryView::User { .. })));
        assert_eq!(
            card(&views, "i1"),
            Some(ToolCard::Interview {
                intro: "My read: a research agent.".into(),
                confidence: 70,
                missing: "auth".into(),
                question: "Does crawl4ai need a key?".into(),
                guess: "No auth on either.".into(),
            })
        );
        match card(&views, "i2") {
            Some(ToolCard::Restate { intro, facts }) => {
                assert_eq!(intro, "Here's what I'll build:");
                assert_eq!(facts.len(), 2);
                assert_eq!(facts[1].state, FactState::Guess);
            }
            other => panic!("expected a restate card, got {other:?}"),
        }
        assert_eq!(
            card(&views, "s1"),
            Some(ToolCard::Confirmed {
                confidence: Some(90)
            })
        );
        assert_eq!(card(&views, "s2"), None);
        assert_eq!(
            card(&views, "t1"),
            Some(ToolCard::Test {
                entry: "researcher".into(),
                passed: true,
                answer: "NVDA is $180.".into(),
            })
        );
    }

    #[test]
    fn a_migrated_subagent_pair_carries_its_node_tools_status_and_time() {
        let views = entries(
            &drafter_run(Some(4200)),
            "chat",
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert_eq!(views, vec![drafted(Some(4.2))]);
    }

    #[test]
    fn a_subagent_pair_takes_its_time_from_the_call_that_ran_it() {
        let mut session = vec![entry(
            1,
            "network_drafter",
            calls(vec![(
                "a1",
                "agent__tool_drafter",
                json!({"node": "crawl"}),
            )]),
        )];
        session.extend(drafter_run(None));
        let mut returned = entry(
            6,
            "network_drafter",
            result("a1", json!({"status": "drafted"})),
        );
        returned.ms = Some(4200);
        session.push(returned);
        let views = entries(
            &session,
            "network_drafter",
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert_eq!(views.len(), 2, "{views:?}");
        assert!(
            matches!(&views[0], EntryView::Tool { name, state: ToolCallState::Done, .. } if name == "agent__tool_drafter")
        );
        assert_eq!(views[1], drafted(Some(4.2)));
    }

    #[test]
    fn a_subagent_that_never_finished_shows_as_stopped() {
        let mut session = drafter_run(None);
        session.pop();
        session.push(entry(
            6,
            "network_drafter",
            message(ChatMessage::Assistant {
                content: Some("Moving on.".into()),
                tool_calls: Vec::new(),
                thinking: Vec::new(),
            }),
        ));
        let views = entries(
            &session,
            "network_drafter",
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(matches!(
            &views[0],
            EntryView::Subagent {
                finished: false,
                steps: 2,
                is_error: true,
                status: None,
                ..
            }
        ));
        assert!(matches!(&views[1], EntryView::Agent { text, .. } if text == "Moving on."));
    }

    #[test]
    fn a_queued_or_suspended_run_keeps_its_pending_call_and_shows_no_failure() {
        for status in [
            dive_core::store::RunStatus::Queued,
            dive_core::store::RunStatus::Suspended,
        ] {
            let session = vec![
                entry(0, "user", message(ChatMessage::user("look it up"))),
                entry(1, "chat", calls(vec![("t1", "lookup", json!({}))])),
                run_ended(2, dive_core::store::RunEnded::new(status)),
            ];
            let views = entries(&session, "chat", &BTreeMap::new(), &BTreeMap::new());
            assert!(
                views.iter().any(|view| matches!(
                    view,
                    EntryView::Tool {
                        state: ToolCallState::Pending,
                        ..
                    }
                )),
                "{status:?}: {views:?}"
            );
            assert!(
                !views
                    .iter()
                    .any(|view| matches!(view, EntryView::Failed { .. })),
                "{status:?}: {views:?}"
            );
        }
    }

    #[test]
    fn a_failed_run_s_error_is_shown_as_the_failure_of_the_agent_holding_the_turn() {
        let started = |seq| {
            entry(
                seq,
                dive_core::store::RUN_AUTHOR,
                EntryBody::RunStarted(dive_core::store::RunStarted {
                    input: Value::Null,
                    identity: dive_core::run::Identity::default(),
                    trace_id: None,
                    plan: None,
                    synthetic: false,
                    catalog: None,
                }),
            )
        };
        let session = vec![
            started(0),
            entry(1, "user", message(ChatMessage::user("draft it"))),
            entry(
                2,
                "front_desk",
                EntryBody::Handoff {
                    from: "front_desk".into(),
                    to: "network_editor".into(),
                    message: "yours".into(),
                    via: None,
                },
            ),
            entry(
                3,
                "network_editor",
                calls(vec![("t1", TEST_NETWORK, json!({"entry": "researcher"}))]),
            ),
            run_ended(
                4,
                dive_core::store::RunEnded::failed(
                    "agent 'network_editor': LLM call failed: provider returned 400",
                ),
            ),
            started(5),
            entry(6, "user", message(ChatMessage::user("stop"))),
            run_ended(
                7,
                dive_core::store::RunEnded::new(dive_core::store::RunStatus::Cancelled),
            ),
        ];
        let views = entries(&session, "front_desk", &BTreeMap::new(), &BTreeMap::new());
        assert!(
            !views
                .iter()
                .any(|view| matches!(view, EntryView::Tool { .. })),
            "a call the failed run never answered isn't left pending: {views:?}"
        );
        assert_eq!(
            views[2],
            EntryView::Failed {
                author: "network_editor".into(),
                error: "agent 'network_editor': LLM call failed: provider returned 400".into(),
            }
        );
        assert!(matches!(&views[3], EntryView::User { text, .. } if text == "stop"));
        assert_eq!(
            views.len(),
            4,
            "a cancelled run shows no failure: {views:?}"
        );
    }

    #[test]
    fn a_run_reaped_after_its_lease_lapsed_reads_as_a_lost_store() {
        let session = vec![
            entry(0, "user", message(ChatMessage::user("look it up"))),
            entry(1, "chat", calls(vec![("t1", "lookup", json!({}))])),
            run_ended(
                2,
                dive_core::store::RunEnded::failed(dive_core::store::REAPED_ERROR),
            ),
        ];
        let views = entries(&session, "chat", &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(
            views.last(),
            Some(&EntryView::Failed {
                author: "chat".into(),
                error: "Lost connection to the shared store, or the app running this turn quit; the turn was stopped after entry 1".into(),
            })
        );
    }

    #[test]
    fn a_tool_call_s_input_is_yaml_and_a_plan_failure_s_json_tail_is_unpacked() {
        assert_eq!(
            arguments_yaml(&json!({"url": "https://x.dev", "max_chars": 8000})).as_deref(),
            Some("max_chars: 8000\nurl: https://x.dev")
        );
        assert_eq!(arguments_yaml(&json!({})), None);
        let failure = json!({"error": "plan 'scored_search' failed: plan failed at step search (user__searxng_search): {\"error\":\"invalid input\",\"problems\":[\"bad time_range\"]}"});
        assert_eq!(
            error_text(&failure),
            "plan 'scored_search' failed: plan failed at step search (user__searxng_search):\nerror: invalid input\nproblems:\n- bad time_range"
        );
        assert_eq!(
            error_text(&json!({"error": "tool transport failed"})),
            "tool transport failed"
        );
        assert_eq!(
            error_text(
                &json!({"error": "mcp server 'linear' needs sign-in", "needs_sign_in": "linear"})
            ),
            "mcp server 'linear' needs sign-in"
        );
    }

    const SHOT: &str =
        "blob:sha256-4466be3b7a0e51778f8634f5e984197ec35c748caf4c3b32763f89c577d29614.png";

    #[test]
    fn files_a_tool_returns_nest_as_images_with_their_fields_under_them() {
        let fields = value_fields(&json!({
            "text": "Captured https://acme.com/pricing",
            "files": [{"ref": SHOT, "mime": "image/png", "bytes": 48213, "width": 1280, "height": 800}]
        }));
        let files = &fields[0];
        assert_eq!(files.key, "files");
        assert_eq!(
            files.preview,
            "1 image \u{b7} 1280\u{a0}\u{d7}\u{a0}800 \u{b7} PNG \u{b7} 48\u{a0}KB"
        );
        assert_eq!(files.thumb.as_deref(), Some(SHOT));
        assert!(files.file.is_none());
        let item = &files.children[0];
        assert_eq!(item.key, "0");
        assert_eq!(item.preview, "image/png \u{b7} 48\u{a0}KB");
        assert_eq!(item.file.as_ref().unwrap().blob, SHOT);
        assert!(item.file.as_ref().unwrap().is_image());
        let keys: Vec<&str> = item
            .children
            .iter()
            .map(|child| child.key.as_str())
            .collect();
        assert_eq!(keys, vec!["bytes", "height", "mime", "ref", "width"]);
        assert!(item.children.iter().all(|child| child.file.is_none()));
        assert!(fields[1].children.is_empty() && fields[1].file.is_none());
    }

    #[test]
    fn a_named_file_leads_its_summary_with_its_name() {
        let fields = value_fields(&json!({
            "files": [{"name": "page", "ref": SHOT, "mime": "image/png", "bytes": 48213}]
        }));
        assert_eq!(
            fields[0].preview,
            "1 image \u{b7} page \u{b7} PNG \u{b7} 48\u{a0}KB"
        );
    }

    #[test]
    fn a_ref_anywhere_in_a_value_shows_as_an_image_where_it_sits() {
        let fields = value_fields(&json!({
            "pages": [
                {"path": "/", "status": 200},
                {"path": "/pricing", "status": 200, "screenshot": SHOT}
            ]
        }));
        let pages = &fields[0];
        assert_eq!(pages.preview, "2 items");
        assert!(pages.children[0].children.is_empty());
        let page = &pages.children[1];
        assert_eq!(
            page.preview,
            "path: /pricing, screenshot: image, status: 200"
        );
        let shot = page
            .children
            .iter()
            .find(|child| child.key == "screenshot")
            .unwrap();
        assert_eq!(shot.preview, "image");
        assert_eq!(shot.file.as_ref().unwrap().summary, "PNG");
        assert_eq!(shot.thumb.as_deref(), Some(SHOT));
        let input = value_fields(&json!({"image": SHOT, "question": "Which plan?"}));
        assert_eq!(input[0].file.as_ref().unwrap().blob, SHOT);
        assert!(input[1].file.is_none());
    }

    #[test]
    fn a_ref_inside_text_is_named_beside_the_text() {
        let fields = value_fields(&json!({"instruction": format!("What colour fills {SHOT}?")}));
        assert!(fields[0].file.is_none());
        assert_eq!(fields[0].named.len(), 1);
        assert_eq!(fields[0].named[0].blob, SHOT);
        assert_eq!(fields[0].named[0].mime, "image/png");
    }

    #[test]
    fn a_tool_s_output_becomes_one_field_per_key_with_a_short_preview() {
        let fields = value_fields(&json!({
            "url": "https://ghostty.org",
            "chars": 15000,
            "markdown": "# Options\nnative\ntabs",
            "links": ["a", "b"]
        }));
        let previews: Vec<(&str, &str, bool)> = fields
            .iter()
            .map(|field| (field.key.as_str(), field.preview.as_str(), field.structured))
            .collect();
        assert_eq!(
            previews,
            vec![
                ("chars", "15000", false),
                ("links", "2 items", true),
                ("markdown", "text \u{b7} 3 lines \u{b7} 21 chars", false),
                ("url", "https://ghostty.org", false),
            ]
        );
        assert_eq!(fields[1].text, "- a\n- b");
        assert_eq!(value_fields(&json!("done"))[0].key, "result");
    }

    #[test]
    fn a_tool_result_names_its_span_and_nested_model_spans_count_for_the_agent_that_made_them() {
        let used = |model: &str, input: u64| dive_core::EntryUsage {
            model: model.into(),
            input_tokens: input,
            output_tokens: 10,
            output_image_tokens: 0,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 0,
        };
        let mut reply = entry(
            1,
            "network_drafter",
            message(ChatMessage::Assistant {
                content: None,
                tool_calls: vec![ToolCall {
                    id: "c1".into(),
                    name: "agent__tool_drafter".into(),
                    arguments: json!({}),
                }],
                thinking: Default::default(),
            }),
        );
        reply.usage = Some(used("sonnet", 100));
        reply.span_id = Some("round".into());
        let mut result = entry(
            2,
            "network_drafter",
            message(ChatMessage::ToolResult {
                tool_call_id: "c1".into(),
                content: json!({}),
                is_error: false,
            }),
        );
        result.span_id = Some("drafter".into());
        let span =
            |id: &str, parent: Option<&str>, kind, attributes: Value| dive_core::trace::Span {
                trace_id: "t".into(),
                span_id: id.into(),
                parent_span_id: parent.map(str::to_string),
                name: id.into(),
                kind,
                start_time_unix_nano: 0,
                end_time_unix_nano: Some(1),
                status: Default::default(),
                attributes: attributes
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
                input: None,
                output: None,
            };
        use dive_core::trace::SpanKind;
        let model = |model: &str, site: &str, input: u64| {
            json!({"gen_ai.request.model": model, "dive.site": site,
                   "gen_ai.usage.input_tokens": input, "gen_ai.usage.output_tokens": 10})
        };
        let spans = vec![
            span("turn", None, SpanKind::Turn, json!({})),
            span(
                "round",
                Some("turn"),
                SpanKind::Model,
                model("sonnet", "agent:network_drafter", 100),
            ),
            span("drafter", Some("turn"), SpanKind::Agent, json!({})),
            span(
                "drafting",
                Some("drafter"),
                SpanKind::Model,
                model("sonnet", "agent:network_drafter/agent__tool_drafter", 1000),
            ),
            span(
                "judge",
                Some("drafter"),
                SpanKind::Model,
                model("haiku", "compose_plan/E2", 500),
            ),
        ];
        let spans = spans
            .into_iter()
            .map(|mut span| {
                if span.span_id == "turn" {
                    span.name = "network_drafter".into();
                }
                span
            })
            .collect::<Vec<_>>();
        let prices = BTreeMap::from([(
            "sonnet".to_string(),
            ModelPrice {
                input: 3.0,
                output: 15.0,
                output_image: None,
                cache_write: None,
                cache_read: None,
                tiers: Vec::new(),
                source: None,
            },
        )]);
        let session = vec![reply, result];
        let views = entries(&session, "chat", &prices, &BTreeMap::new());
        let linked: Vec<Option<&str>> = views
            .iter()
            .filter_map(|view| match view {
                EntryView::Tool { span, .. } | EntryView::Model { span, .. } => {
                    Some(span.as_deref())
                }
                _ => None,
            })
            .collect();
        assert_eq!(linked, [Some("round"), Some("drafter")]);
        let rows = usage(&session, &spans, &prices);
        let calls: Vec<(&str, u64, u64, bool)> = rows
            .iter()
            .map(|row| {
                (
                    row.agent.as_str(),
                    row.calls,
                    row.input_tokens,
                    row.cost_usd.is_some(),
                )
            })
            .collect();
        assert_eq!(
            calls,
            [
                ("network_drafter", 2, 600, false),
                ("tool_drafter", 1, 1000, true)
            ]
        );
    }
}
