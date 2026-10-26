use super::spans::Spans;
use loon_dive_ipc::{EditItem, SpanKind, SpanView};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub span: String,
    pub label: String,
    pub items: Vec<EditItem>,
}

fn fact<'a>(span: &'a SpanView, key: &str) -> Option<&'a str> {
    span.facts
        .iter()
        .find(|(label, _)| label == key)
        .map(|(_, value)| value.as_str())
}

fn parent<'a>(spans: &'a Spans, span: &SpanView) -> Option<&'a SpanView> {
    span.parent.as_deref().and_then(|id| spans.get(id))
}

fn is_caller(span: &SpanView) -> bool {
    matches!(span.kind, SpanKind::Plan | SpanKind::Agent | SpanKind::Turn)
        || span.name.starts_with("plan__")
        || span.name.starts_with("agent__")
}

fn item_of(span: &SpanView, editable: &BTreeMap<String, EditItem>) -> Option<EditItem> {
    match span.kind {
        SpanKind::Turn => editable
            .get(&format!(
                "agent__{}",
                fact(span, "agent").unwrap_or(&span.name)
            ))
            .cloned(),
        SpanKind::Model | SpanKind::Run => None,
        _ => editable.get(&span.name).cloned(),
    }
}

fn find<'a>(spans: &'a Spans, id: &str) -> Option<&'a SpanView> {
    spans.get(id).or_else(|| {
        spans
            .all()
            .iter()
            .find(|span| span.call_id.as_deref() == Some(id))
    })
}

pub fn target(spans: &Spans, id: &str, editable: &BTreeMap<String, EditItem>) -> Option<Target> {
    let clicked = find(spans, id)?;
    if !clicked.finished() {
        return None;
    }
    if clicked.kind == SpanKind::Turn {
        let agent = item_of(clicked, editable)?;
        return Some(Target {
            span: clicked.id.clone(),
            label: "this turn".to_string(),
            items: vec![agent],
        });
    }
    let mut focused = clicked;
    while focused.kind == SpanKind::Model {
        match parent(spans, focused) {
            Some(up) if !matches!(up.kind, SpanKind::Agent | SpanKind::Turn) => focused = up,
            _ => break,
        }
    }
    let own = item_of(focused, editable);
    let mut caller = parent(spans, focused);
    while let Some(span) = caller.filter(|span| !is_caller(span)) {
        caller = parent(spans, span);
    }
    let within = caller.and_then(|span| item_of(span, editable));
    let (label, items) = match (within, own) {
        (Some(within), own) => {
            let label = match (&focused.model, fact(focused, "step"), &own) {
                (Some(_), _, _) => format!("this {} step", within.name),
                (None, Some(path), _) => format!(
                    "{} in {}",
                    path.rsplit('/').next().unwrap_or(path),
                    within.name
                ),
                (None, None, Some(own)) => format!("{} in {}", own.name, within.name),
                (None, None, None) => format!(
                    "{} in {}",
                    focused.name.rsplit("__").next().unwrap_or(&focused.name),
                    within.name
                ),
            };
            (label, std::iter::once(within).chain(own).collect())
        }
        (None, Some(own)) => (own.name.clone(), vec![own]),
        (None, None) => return None,
    };
    Some(Target {
        span: clicked.id.clone(),
        label,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::spans::tests::{model, span};
    use loon_dive_ipc::DraftKind;

    fn named(
        id: &str,
        parent: Option<&str>,
        name: &str,
        kind: SpanKind,
        step: Option<&str>,
    ) -> SpanView {
        SpanView {
            name: name.into(),
            facts: step
                .map(|step| vec![("step".to_string(), step.to_string())])
                .unwrap_or_default(),
            ..span(id, parent, kind, 1, Some(2))
        }
    }

    fn item(kind: DraftKind, name: &str) -> EditItem {
        EditItem {
            kind,
            name: name.into(),
        }
    }

    fn research() -> (Spans, BTreeMap<String, EditItem>) {
        let spans = Spans::new(vec![
            named("T", None, "research_agent", SpanKind::Turn, None),
            model("m1", "T", "chat", 1, 2, 10),
            named("P", Some("T"), "plan__research", SpanKind::Plan, None),
            named(
                "X",
                Some("P"),
                "builtin__reshape",
                SpanKind::Tool,
                Some("depth/shape"),
            ),
            named(
                "R",
                Some("X"),
                "user__crawl4ai_read",
                SpanKind::Tool,
                Some("depth/quick/read_pages"),
            ),
            named(
                "G",
                Some("P"),
                "builtin__infer",
                SpanKind::Tool,
                Some("depth/quick/extract"),
            ),
            model("GM", "G", "chat", 1, 2, 10),
            named("W", Some("T"), "user__crawl4ai_read", SpanKind::Tool, None),
            named("B", Some("T"), "builtin__web_fetch", SpanKind::Tool, None),
        ]);
        let editable = BTreeMap::from([
            (
                "agent__research_agent".to_string(),
                item(DraftKind::Agent, "research_agent"),
            ),
            (
                "plan__research".to_string(),
                item(DraftKind::Plan, "research"),
            ),
            (
                "user__crawl4ai_read".to_string(),
                item(DraftKind::Tool, "crawl4ai_read"),
            ),
        ]);
        (spans, editable)
    }

    #[test]
    fn a_step_in_a_plan_attaches_the_plan_and_its_tool_and_names_the_step() {
        let (spans, editable) = research();
        let step = target(&spans, "R", &editable).unwrap();
        assert_eq!(step.label, "read_pages in research");
        assert_eq!(
            step.items,
            vec![
                item(DraftKind::Plan, "research"),
                item(DraftKind::Tool, "crawl4ai_read")
            ]
        );
        let inferred = target(&spans, "GM", &editable).unwrap();
        assert_eq!(inferred.label, "extract in research");
        assert_eq!(inferred.items, vec![item(DraftKind::Plan, "research")]);
        assert_eq!(inferred.span, "GM");
    }

    #[test]
    fn a_call_by_the_agent_attaches_both_and_a_model_call_is_an_agent_step() {
        let (spans, editable) = research();
        let called = target(&spans, "W", &editable).unwrap();
        assert_eq!(called.label, "crawl4ai_read in research_agent");
        assert_eq!(called.items.len(), 2);
        let builtin = target(&spans, "B", &editable).unwrap();
        assert_eq!(builtin.label, "web_fetch in research_agent");
        assert_eq!(
            builtin.items,
            vec![item(DraftKind::Agent, "research_agent")]
        );
        let spoke = target(&spans, "m1", &editable).unwrap();
        assert_eq!(spoke.label, "this research_agent step");
        let turn = target(&spans, "T", &editable).unwrap();
        assert_eq!((turn.label.as_str(), turn.items.len()), ("this turn", 1));
    }

    #[test]
    fn nothing_editable_or_unfinished_has_no_target() {
        let (spans, _) = research();
        assert_eq!(target(&spans, "R", &BTreeMap::new()), None);
        let running = Spans::new(vec![span("T", None, SpanKind::Turn, 1, None)]);
        let (_, editable) = research();
        assert_eq!(target(&running, "T", &editable), None);
    }
}
