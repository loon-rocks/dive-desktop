use dive_core::trace::{Span, SpanKind as EngineKind};
use loon_dive_ipc::{ModelType, SpanKind, SpanModel, SpanView};
use serde_json::Value;

fn kind(kind: EngineKind) -> SpanKind {
    match kind {
        EngineKind::Turn => SpanKind::Turn,
        EngineKind::Run => SpanKind::Run,
        EngineKind::Agent => SpanKind::Agent,
        EngineKind::Plan => SpanKind::Plan,
        EngineKind::Tool => SpanKind::Tool,
        EngineKind::Model => SpanKind::Model,
    }
}

fn text<'a>(span: &'a Span, key: &str) -> Option<&'a str> {
    span.attribute(key).and_then(Value::as_str)
}

fn count(span: &Span, key: &str) -> u64 {
    span.attribute(key).and_then(Value::as_u64).unwrap_or(0)
}

fn model(span: &Span) -> Option<SpanModel> {
    if span.kind != EngineKind::Model {
        return None;
    }
    let model_type = match text(span, "gen_ai.operation.name") {
        Some("decision") => ModelType::Decision,
        Some("image") => ModelType::Image,
        _ => ModelType::Chat,
    };
    let model = text(span, "gen_ai.request.model").unwrap_or_default();
    Some(SpanModel {
        role: text(span, "dive.role").unwrap_or(model).to_string(),
        model: model.to_string(),
        model_type,
        site: text(span, "dive.site").unwrap_or_default().to_string(),
        input_tokens: count(span, "gen_ai.usage.input_tokens")
            + count(span, "gen_ai.usage.cache_read.input_tokens")
            + count(span, "gen_ai.usage.cache_creation.input_tokens"),
        output_tokens: count(span, "gen_ai.usage.output_tokens"),
        image_tokens: count(span, "dive.usage.output_image_tokens"),
        cost_micros: span
            .attribute("dive.cost_usd")
            .and_then(Value::as_f64)
            .map(|cost| (cost * 1_000_000.0).round() as u64),
        withheld: span
            .input
            .as_ref()
            .and_then(|input| input.get("images_not_sent"))
            .and_then(Value::as_array)
            .map(|refs| {
                refs.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn facts(span: &Span) -> Vec<(String, String)> {
    [
        ("step", "dive.step.path"),
        ("plan", "dive.plan.stack"),
        ("agent", "gen_ai.agent.name"),
        ("provider", "gen_ai.provider.name"),
        ("repairing", "dive.repair.reason"),
    ]
    .into_iter()
    .filter_map(|(label, key)| {
        text(span, key)
            .filter(|value| !value.is_empty())
            .map(|value| (label.to_string(), value.to_string()))
    })
    .collect()
}

fn fields(value: Option<&Value>) -> Vec<loon_dive_ipc::ValueField> {
    value.map(crate::chat::value_fields).unwrap_or_default()
}

pub fn view(span: &Span) -> SpanView {
    SpanView {
        id: span.span_id.clone(),
        trace: span.trace_id.clone(),
        parent: span.parent_span_id.clone(),
        name: span.name.clone(),
        kind: kind(span.kind),
        start_us: span.start_time_unix_nano / 1000,
        end_us: span.end_time_unix_nano.map(|end| end / 1000),
        failed: span.is_error(),
        error: span.status.message.clone(),
        input: fields(span.input.as_ref()),
        output: fields(span.output.as_ref()),
        model: model(span),
        call_id: text(span, "gen_ai.tool.call.id").map(str::to_string),
        facts: facts(span),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dive_core::trace::{Status, StatusCode};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn span(kind: EngineKind, attributes: Value) -> Span {
        let Value::Object(attributes) = attributes else {
            panic!("attributes are an object");
        };
        Span {
            trace_id: "4bf92f3577b34da6a3ce929d0e0e4736".into(),
            span_id: "00f067aa0ba902b7".into(),
            parent_span_id: Some("53995c3f42cd8ad8".into()),
            name: "chat claude-haiku-4-5".into(),
            kind,
            start_time_unix_nano: 1_767_225_600_000_000_000,
            end_time_unix_nano: Some(1_767_225_601_250_000_000),
            status: Status {
                code: StatusCode::Ok,
                message: None,
            },
            attributes: attributes.into_iter().collect::<BTreeMap<_, _>>(),
            input: Some(json!({"messages": ["hi"]})),
            output: Some(json!({"content": "hello"})),
        }
    }

    #[test]
    fn a_model_span_reads_its_role_tokens_and_cost() {
        let view = view(&span(
            EngineKind::Model,
            json!({
                "gen_ai.operation.name": "decision",
                "gen_ai.request.model": "system-one",
                "gen_ai.usage.input_tokens": 100,
                "gen_ai.usage.cache_read.input_tokens": 20,
                "gen_ai.usage.cache_creation.input_tokens": 5,
                "gen_ai.usage.output_tokens": 1,
                "dive.role": "decider",
                "dive.site": "plan__digest/E1",
                "dive.cost_usd": 0.00002,
            }),
        ));
        let model = view.model.clone().unwrap();
        assert_eq!(model.model_type, ModelType::Decision);
        assert_eq!(
            (model.role.as_str(), model.model.as_str()),
            ("decider", "system-one")
        );
        assert_eq!((model.input_tokens, model.output_tokens), (125, 1));
        assert_eq!(model.cost_micros, Some(20));
        assert_eq!(view.ms(), Some(1250));
        assert_eq!(view.input[0].key, "messages");
        assert_eq!(view.output[0].key, "content");
    }

    #[test]
    fn a_model_span_lists_the_images_its_role_was_not_sent() {
        let mut call = span(EngineKind::Model, json!({"dive.role": "judge"}));
        call.input = Some(json!({"messages": [], "images_not_sent": ["blob:sha256-aa.png"]}));
        assert_eq!(view(&call).model.unwrap().withheld, ["blob:sha256-aa.png"]);
    }

    #[test]
    fn a_repair_call_lists_why_it_ran() {
        let view = view(&span(
            EngineKind::Model,
            json!({"dive.role": "repair", "dive.repair.reason": "\"severity\" is a required property"}),
        ));
        assert_eq!(
            view.facts,
            [(
                "repairing".to_string(),
                "\"severity\" is a required property".to_string()
            )]
        );
    }

    #[test]
    fn a_step_span_lists_where_it_ran_and_its_error() {
        let mut step = span(
            EngineKind::Tool,
            json!({
                "gen_ai.tool.name": "linear__list_issues",
                "gen_ai.tool.call.id": "call_1",
                "dive.step.path": "E2",
                "dive.plan.stack": "plan__urgent",
            }),
        );
        step.status = Status {
            code: StatusCode::Error,
            message: Some("rate limited".into()),
        };
        let view = view(&step);
        assert!(view.failed && view.model.is_none());
        assert_eq!(view.error.as_deref(), Some("rate limited"));
        assert_eq!(view.call_id.as_deref(), Some("call_1"));
        assert_eq!(
            view.facts,
            [
                ("step".to_string(), "E2".to_string()),
                ("plan".to_string(), "plan__urgent".to_string())
            ]
        );
    }
}
