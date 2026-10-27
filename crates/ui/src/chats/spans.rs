use super::blocks::{call_kind, dollars, duration, tokens, KindTime, RoleTime, Segment, TurnStats};
use super::turn::{disclosure, labelled, open_call_button, Disclosure, GroupRow};
use super::CallDetail;
use crate::ds::icons::{GlyphIcon, ModelIcon, TypeIcon};
use crate::ds::state::Glyph;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{ModelType, SpanKind, SpanView};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
struct Index {
    list: Vec<SpanView>,
    by_id: HashMap<String, usize>,
    children: HashMap<String, Vec<usize>>,
}

#[derive(Clone, Default)]
pub struct Spans(Arc<Index>);

impl Spans {
    pub fn new(list: Vec<SpanView>) -> Self {
        let by_id: HashMap<String, usize> = list
            .iter()
            .enumerate()
            .map(|(index, span)| (span.id.clone(), index))
            .collect();
        let mut children: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, span) in list.iter().enumerate() {
            if let Some(parent) = &span.parent {
                children.entry(parent.clone()).or_default().push(index);
            }
        }
        for kids in children.values_mut() {
            kids.sort_by_key(|&index| list[index].start_us);
        }
        Spans(Arc::new(Index {
            list,
            by_id,
            children,
        }))
    }

    pub fn all(&self) -> &[SpanView] {
        &self.0.list
    }

    pub fn get(&self, id: &str) -> Option<&SpanView> {
        self.0.by_id.get(id).map(|&index| &self.0.list[index])
    }

    pub fn children(&self, id: &str) -> Vec<&SpanView> {
        self.0
            .children
            .get(id)
            .map(|kids| kids.iter().map(|&index| &self.0.list[index]).collect())
            .unwrap_or_default()
    }

    pub fn root_of(&self, id: &str) -> Option<&SpanView> {
        let mut span = self.get(id)?;
        while let Some(parent) = span.parent.as_deref().and_then(|parent| self.get(parent)) {
            span = parent;
        }
        Some(span)
    }

    pub fn descendants(&self, id: &str) -> Vec<&SpanView> {
        let mut out = Vec::new();
        let mut stack: Vec<&SpanView> = self.children(id).into_iter().rev().collect();
        while let Some(span) = stack.pop() {
            out.push(span);
            stack.extend(self.children(&span.id).into_iter().rev());
        }
        out
    }

    pub fn cost_under(&self, span: &SpanView) -> Option<u64> {
        std::iter::once(span)
            .chain(self.descendants(&span.id))
            .filter_map(|span| span.model.as_ref().and_then(|model| model.cost_micros))
            .reduce(|sum, cost| sum + cost)
    }

    pub fn self_ms(&self, span: &SpanView) -> u64 {
        let (Some(end), start) = (span.end_us, span.start_us) else {
            return 0;
        };
        let kids: Vec<(u64, u64)> = self
            .children(&span.id)
            .iter()
            .filter_map(|kid| {
                kid.end_us
                    .map(|kid_end| (kid.start_us.max(start), kid_end.min(end)))
            })
            .filter(|(from, to)| to > from)
            .collect();
        let busy: u64 = merged(kids).iter().map(|(from, to)| to - from).sum();
        (end - start).saturating_sub(busy) / 1000
    }
}

fn merged(mut intervals: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    intervals.sort();
    let mut out: Vec<(u64, u64)> = Vec::new();
    for (from, to) in intervals {
        match out.last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}

pub fn is_handoff(span: &SpanView) -> bool {
    span.name.starts_with("transfer_to_") || span.name == "transfer_back"
}

pub fn kind_of(span: &SpanView) -> Kind {
    match span.kind {
        SpanKind::Plan => Kind::Plan,
        SpanKind::Agent => Kind::Agent,
        _ => call_kind(&span.name),
    }
}

fn role_shade(stats: &mut TurnStats, span: &SpanView) -> usize {
    let Some(model) = &span.model else {
        return 0;
    };
    let shade = match stats.roles.iter().position(|seen| seen.role == model.role) {
        Some(index) => index,
        None => {
            stats.roles.push(RoleTime {
                role: model.role.clone(),
                model_type: model.model_type,
                models: Vec::new(),
                ms: 0,
                calls: 0,
                cost_micros: 0,
            });
            stats.roles.len() - 1
        }
    };
    shade
}

fn kind_time(stats: &mut TurnStats, kind: Kind) -> &mut KindTime {
    let index = match stats.kinds.iter().position(|seen| seen.kind == kind) {
        Some(index) => index,
        None => {
            stats.kinds.push(KindTime {
                kind,
                ms: 0,
                calls: 0,
            });
            stats.kinds.len() - 1
        }
    };
    &mut stats.kinds[index]
}

pub fn stats(spans: &Spans, top: &[&SpanView]) -> Option<TurnStats> {
    if top.is_empty() {
        return None;
    }
    let mut stats = TurnStats::default();
    let mut every: Vec<&SpanView> = top
        .iter()
        .flat_map(|span| std::iter::once(*span).chain(spans.descendants(&span.id)))
        .collect();
    every.sort_by_key(|span| span.start_us);
    for span in &every {
        match &span.model {
            Some(model) => {
                let shade = role_shade(&mut stats, span);
                let self_ms = spans.self_ms(span);
                let role = &mut stats.roles[shade];
                role.ms += self_ms;
                role.calls += 1;
                role.cost_micros += model.cost_micros.unwrap_or(0);
                if !role.models.contains(&model.model) {
                    role.models.push(model.model.clone());
                }
                stats.model_calls += 1;
                stats.input += model.input_tokens;
                stats.output += model.output_tokens;
                stats.cost_micros += model.cost_micros.unwrap_or(0);
                if !top.iter().any(|top| top.id == span.id) {
                    stats.nested_calls += 1;
                }
            }
            None => {
                stats.tool_calls += 1;
                let self_ms = spans.self_ms(span);
                let kind = kind_time(&mut stats, kind_of(span));
                kind.calls += 1;
                kind.ms += self_ms;
            }
        }
    }
    let mut finished: Vec<&SpanView> = top.iter().copied().filter(|span| span.finished()).collect();
    finished.sort_by_key(|span| span.start_us);
    let mut clusters: Vec<(u64, u64, Vec<&SpanView>)> = Vec::new();
    for span in finished {
        let end = span.end_us.unwrap_or(span.start_us);
        match clusters.last_mut() {
            Some((_, last, members)) if span.start_us < *last => {
                *last = (*last).max(end);
                members.push(span);
            }
            _ => clusters.push((span.start_us, end, vec![span])),
        }
    }
    for (from, to, members) in clusters {
        let ms = (to - from) / 1000;
        let label = members
            .iter()
            .map(|span| {
                let name = span.model.as_ref().map_or(span.name.clone(), |model| {
                    format!("{} \u{b7} {}", model.role, model.model)
                });
                format!("{name} \u{b7} {}", duration(span.ms().unwrap_or(0)))
            })
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        let failed = members.iter().any(|span| span.failed);
        let segment = match members.iter().find(|span| span.model.is_some()) {
            Some(model) => {
                stats.model_ms += ms;
                Segment {
                    model: true,
                    kind: Kind::Agent,
                    failed,
                    ms,
                    label,
                    shade: role_shade(&mut stats, model),
                    model_type: model
                        .model
                        .as_ref()
                        .map_or(ModelType::Chat, |model| model.model_type),
                }
            }
            None => {
                stats.tool_ms += ms;
                let longest = members
                    .iter()
                    .max_by_key(|span| span.ms().unwrap_or(0))
                    .map_or(Kind::Tool, |span| kind_of(span));
                Segment {
                    model: false,
                    kind: longest,
                    failed,
                    ms,
                    label,
                    shade: 0,
                    model_type: ModelType::Chat,
                }
            }
        };
        stats.segments.push(segment);
    }
    Some(stats)
}

pub fn priced(cost_micros: Option<u64>, ms: Option<u64>) -> Option<String> {
    match (cost_micros, ms) {
        (Some(cost), Some(ms)) => Some(format!("{} \u{b7} {}", dollars(cost), duration(ms))),
        (Some(cost), None) => Some(dollars(cost)),
        (None, ms) => ms.map(duration),
    }
}

pub fn detail(spans: &Spans, span: &SpanView, author: &str) -> CallDetail {
    let top = span
        .parent
        .as_deref()
        .and_then(|parent| spans.get(parent))
        .is_some_and(SpanView::is_root);
    let recorded = top && span.call_id.is_some();
    let mut facts = Vec::new();
    if let Some(model) = &span.model {
        facts.push(("model".to_string(), model.model.clone()));
        facts.push(("role".to_string(), model.role.clone()));
        if !model.site.is_empty() {
            facts.push(("site".to_string(), model.site.clone()));
        }
        facts.push((
            "tokens".to_string(),
            format!(
                "{} in \u{b7} {} out",
                tokens(model.input_tokens),
                tokens(model.output_tokens)
            ),
        ));
    } else {
        facts.push(("tool".to_string(), span.name.clone()));
    }
    facts.extend(span.facts.iter().cloned());
    let calls = spans.descendants(&span.id).len();
    if calls > 0 {
        facts.push(("calls made".to_string(), calls.to_string()));
    }
    if let Some(cost) = spans.cost_under(span) {
        facts.push(("cost".to_string(), dollars(cost)));
    }
    let mut not_sent: Vec<(String, String)> = Vec::new();
    for model in std::iter::once(span)
        .chain(spans.descendants(&span.id))
        .filter_map(|span| span.model.as_ref())
    {
        for blob in &model.withheld {
            if !not_sent.iter().any(|(seen, _)| seen == blob) {
                not_sent.push((blob.clone(), model.role.clone()));
            }
        }
    }
    CallDetail {
        id: match (&span.call_id, recorded) {
            (Some(call), true) => call.clone(),
            _ => span.id.clone(),
        },
        author: author.to_string(),
        name: span
            .model
            .as_ref()
            .map_or(span.name.clone(), |model| model.role.clone()),
        failed: span.failed,
        ms: span.ms(),
        input: span.input.clone(),
        error: span.error.clone().filter(|_| span.failed),
        output: span.output.clone(),
        finished: span.finished(),
        facts,
        model: span.model.as_ref().map(|model| model.model_type),
        recorded,
        not_sent,
    }
}

fn status(span: &SpanView) -> (Glyph, &'static str, &'static str) {
    if !span.finished() {
        (Glyph::Spin, "call-status running", "running")
    } else if span.failed {
        (Glyph::Cross, "call-status failed", "failed")
    } else {
        (Glyph::Check, "call-status done", "done")
    }
}

fn head(span: &SpanView) -> AnyView {
    match &span.model {
        Some(model) => {
            let hover = format!("{} role \u{b7} {}", model.role, model.model);
            let meta = format!(
                "{} \u{2192} {}",
                tokens(model.input_tokens),
                tokens(model.output_tokens)
            );
            view! {
                <span class=format!("model-mark {}", model.model_type.class()) title=hover><ModelIcon kind=model.model_type /></span>
                {model.role.clone()}
                <span class="call-meta">{meta}</span>
            }
            .into_any()
        }
        None => {
            let (kind, name) = labelled(span.name.clone());
            view! {
                <TypeIcon kind size=12 />
                {name}
            }
            .into_any()
        }
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn row(spans: &Spans, span: &SpanView, author: &str) -> AnyView {
    let children = spans.children(&span.id);
    let (glyph, class, label) = status(span);
    let open_call = open_call_button(detail(spans, span, author));
    let took = priced(spans.cost_under(span), span.ms())
        .map(|took| view! { <span class="call-took">{took}</span> });
    let row_class = if span.model.is_some() {
        "call-row model"
    } else {
        "call-row"
    };
    if children.is_empty() {
        return view! {
            <div class=row_class>
                <span class=class title=label aria-label=label><GlyphIcon glyph /></span>
                <span class="call-name">{head(span)}</span>
                {open_call}
                {took}
            </div>
        }
        .into_any();
    }
    let Disclosure { open, toggle } = disclosure(format!("span/{}", span.id));
    let count = plural(spans.descendants(&span.id).len(), "call", "calls");
    let tree = spans.clone();
    let parent = span.id.clone();
    let author = author.to_string();
    let nested = move || {
        open.get().then(|| {
            tree.children(&parent)
                .into_iter()
                .map(|child| row(&tree, child, &author))
                .collect_view()
        })
    };
    view! {
        <div class="call-nest">
            <div class=format!("{row_class} call-nest-head") on:click=move |_| toggle.run(())>
                <span class=class title=label aria-label=label><GlyphIcon glyph /></span>
                <button
                    type="button"
                    class="call-name call-nest-toggle"
                    aria-expanded=move || open.get().to_string()
                    on:click=move |event| {
                        event.stop_propagation();
                        toggle.run(());
                    }
                >
                    <svg class="call-group-chev" class:open=open width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M9 6l6 6-6 6" />
                    </svg>
                    {head(span)}
                    <span class="call-meta">{count}</span>
                </button>
                {open_call}
                {took}
            </div>
            <div class="call-nest-rows" class:open=open>{nested}</div>
        </div>
    }
    .into_any()
}

pub fn group_row(spans: &Spans, span: &SpanView, author: &str) -> GroupRow {
    GroupRow {
        view: row(spans, span, author),
        running: !span.finished(),
        failed: span.failed,
        ms: span.ms(),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use loon_dive_ipc::SpanModel;

    pub fn span(
        id: &str,
        parent: Option<&str>,
        kind: SpanKind,
        from: u64,
        to: Option<u64>,
    ) -> SpanView {
        SpanView {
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
        }
    }

    pub fn model(id: &str, parent: &str, role: &str, from: u64, to: u64, cost: u64) -> SpanView {
        SpanView {
            model: Some(SpanModel {
                role: role.into(),
                model: "haiku".into(),
                model_type: ModelType::Chat,
                site: String::new(),
                input_tokens: 100,
                output_tokens: 10,
                image_tokens: 0,
                cost_micros: Some(cost),
                withheld: Vec::new(),
            }),
            ..span(id, Some(parent), SpanKind::Model, from, Some(to))
        }
    }

    fn turn() -> Spans {
        Spans::new(vec![
            span("turn", None, SpanKind::Turn, 0, Some(1000)),
            model("m1", "turn", "chat", 0, 100, 30),
            span("plan__digest", Some("turn"), SpanKind::Plan, 100, Some(700)),
            span(
                "search",
                Some("plan__digest"),
                SpanKind::Tool,
                120,
                Some(320),
            ),
            model("judge", "plan__digest", "judge", 400, 600, 5),
            span("user__echo", Some("turn"), SpanKind::Tool, 150, Some(250)),
            model("m2", "turn", "chat", 700, 900, 40),
        ])
    }

    #[test]
    fn children_come_in_start_order_and_descendants_go_depth_first() {
        let spans = turn();
        let kids: Vec<&str> = spans
            .children("turn")
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(kids, ["m1", "plan__digest", "user__echo", "m2"]);
        let under: Vec<&str> = spans
            .descendants("turn")
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(
            under,
            ["m1", "plan__digest", "search", "judge", "user__echo", "m2"]
        );
        assert_eq!(spans.root_of("judge").unwrap().id, "turn");
        assert_eq!(
            spans.cost_under(spans.get("plan__digest").unwrap()),
            Some(5)
        );
    }

    #[test]
    fn a_span_s_self_time_leaves_out_its_children() {
        let spans = turn();
        assert_eq!(spans.self_ms(spans.get("plan__digest").unwrap()), 200);
        assert_eq!(spans.self_ms(spans.get("search").unwrap()), 200);
    }

    #[test]
    fn overlapping_calls_share_a_segment_and_totals_count_every_depth() {
        let spans = turn();
        let top = spans.children("turn");
        let stats = stats(&spans, &top).unwrap();
        let segments: Vec<(bool, Kind, u64)> = stats
            .segments
            .iter()
            .map(|segment| (segment.model, segment.kind, segment.ms))
            .collect();
        assert_eq!(
            segments,
            [
                (true, Kind::Agent, 100),
                (false, Kind::Plan, 600),
                (true, Kind::Agent, 200)
            ]
        );
        assert_eq!((stats.model_calls, stats.nested_calls), (3, 1));
        assert_eq!(stats.cost_micros, 75);
        assert_eq!(stats.wall_ms(), 900);
        let roles: Vec<(&str, u64, usize)> = stats
            .roles
            .iter()
            .map(|role| (role.role.as_str(), role.ms, role.calls))
            .collect();
        assert_eq!(roles, [("chat", 300, 2), ("judge", 200, 1)]);
        let plan = stats
            .kinds
            .iter()
            .find(|kind| kind.kind == Kind::Plan)
            .unwrap();
        assert_eq!((plan.calls, plan.ms), (1, 200));
    }

    #[test]
    fn a_running_span_stays_out_of_the_segments() {
        let spans = Spans::new(vec![
            span("turn", None, SpanKind::Turn, 0, None),
            model("m1", "turn", "chat", 0, 100, 30),
            span("user__slow", Some("turn"), SpanKind::Tool, 100, None),
        ]);
        let top = spans.children("turn");
        let stats = stats(&spans, &top).unwrap();
        assert_eq!(stats.segments.len(), 1);
        assert_eq!(stats.tool_calls, 1);
    }

    #[test]
    fn a_top_level_tool_call_is_edit_evidence_and_a_nested_one_is_not() {
        let mut spans = turn().0.list.clone();
        spans[5].call_id = Some("call_7".into());
        spans[3].call_id = Some("call_9".into());
        let spans = Spans::new(spans);
        let top = detail(&spans, spans.get("user__echo").unwrap(), "chat");
        assert!(top.recorded && top.id == "call_7");
        let nested = detail(&spans, spans.get("search").unwrap(), "chat");
        assert!(!nested.recorded && nested.id == "search");
        let plan = detail(&spans, spans.get("plan__digest").unwrap(), "chat");
        assert!(plan
            .facts
            .iter()
            .any(|(key, value)| key == "calls made" && value == "2"));
        let judge = detail(&spans, spans.get("judge").unwrap(), "chat");
        assert_eq!(judge.model, Some(ModelType::Chat));
        assert_eq!(judge.name, "judge");
    }
}
