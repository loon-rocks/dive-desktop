use super::blocks::{
    dollars, duration, group, stats, tokens, tops, Block, Call, Part, Subagent, TurnStats,
};
use super::network::{InterviewCard, RestateCard, SubagentBlock, TestAnswerCard};
use super::spans::{self, priced, Spans};
use super::turn::{
    call_group, call_group_with, calls_label, clock, disclosure, handoff_view, markdown_view,
    model_row, open_call_button, tool_row, Disclosure, GroupRow, GroupSummary, TurnHead,
};
use super::CallDetail;
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::shell::activity::QuestionForm;
use crate::shell::transcript::{Line, Transcript};
use leptos::prelude::*;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{DraftKind, SessionView, SpanKind, SpanView, ToolCallState, ToolCard};

#[component]
pub fn SessionEntries(
    view: Signal<Option<SessionView>>,
    pending: Signal<Option<String>>,
    live: Signal<Option<Transcript>>,
    author: Signal<String>,
    #[prop(optional, into)] pending_images: Option<Signal<Vec<String>>>,
) -> impl IntoView {
    let now = RwSignal::new(js_sys::Date::now());
    let ticker = set_interval_with_handle(
        move || {
            if live.with_untracked(|live| live.as_ref().is_some_and(|live| !live.finished)) {
                now.set(js_sys::Date::now());
            }
        },
        std::time::Duration::from_millis(200),
    )
    .ok();
    on_cleanup(move || {
        if let Some(ticker) = ticker {
            ticker.clear();
        }
    });
    view! {
        {move || {
            let view = view.get();
            let session = view.as_ref().map(|view| view.summary.id.clone()).unwrap_or_default();
            let (spans, entries) = view
                .map(|view| (Spans::new(view.spans), view.entries))
                .unwrap_or_default();
            let blocks = group(&spans, entries);
            let ends = turn_ends(&blocks, &spans);
            blocks
                .into_iter()
                .zip(ends)
                .enumerate()
                .map(|(index, (block, end))| render_block(format!("{session}/{index}"), block, end, &spans))
                .collect_view()
        }}
        {move || pending.get().map(|text| {
            user_message(text, pending_images.map(|images| images.get()).unwrap_or_default())
        })}
        {move || live.get().map(|current| {
            let author = author.get();
            let Disclosure { open, toggle } = disclosure(format!("live/{}/legend", current.run_id.unwrap_or_default()));
            view! {
                <div class="turn live">
                    <TurnHead author=author.clone() />
                    {move || live.with(|live| live.as_ref().map(|live| {
                        let spans = Spans::new(live.spans.clone());
                        let top: Vec<&SpanView> = live.top().into_iter().filter_map(|span| spans.get(&span.id)).collect();
                        let stats = spans::stats(&spans, &top).unwrap_or_default();
                        let in_flight = live.in_flight(now.get());
                        view! {
                            {waterfall(open, toggle, &stats, in_flight, None)}
                            {totals(Some(&stats), in_flight, None)}
                        }
                    }))}
                    {render_live(
                        format!("live/{}", current.run_id.unwrap_or_default()),
                        current.lines,
                        open,
                        &Spans::new(current.spans),
                        &author,
                    )}
                    {(!current.finished).then(|| view! { <StatusLabel status=Status::Running text="working" /> })}
                </div>
                {current.question.map(|question| view! { <QuestionForm question /> })}
            }
        })}
    }
}

pub fn node_kind(agent: &str) -> Option<DraftKind> {
    match agent {
        "tool_drafter" => Some(DraftKind::Tool),
        "plan_drafter" => Some(DraftKind::Plan),
        "agent_drafter" => Some(DraftKind::Agent),
        _ => None,
    }
}

fn subagent_view(run: Subagent) -> AnyView {
    let node_kind = node_kind(&run.agent);
    view! {
        <SubagentBlock
            agent=run.agent
            node=run.node
            node_kind
            tools=run.tools
            status=run.status
            summary=run.summary
            is_error=run.is_error
            seconds=run.seconds
        />
    }
    .into_any()
}

fn card_view(card: ToolCard) -> AnyView {
    match card {
        ToolCard::Interview {
            intro,
            confidence,
            missing,
            question,
            guess,
        } => view! { <InterviewCard intro confidence missing question guess /> }.into_any(),
        ToolCard::Restate { intro, facts } => view! { <RestateCard intro facts /> }.into_any(),
        ToolCard::Reply { text } => markdown_view(&text).into_any(),
        ToolCard::Confirmed { confidence } => {
            let text = match confidence {
                Some(confidence) => {
                    format!("You confirmed the restate \u{b7} {confidence}% confident")
                }
                None => "You confirmed the restate".to_string(),
            };
            view! { <div class="msg-divider"><span>{text}</span></div> }.into_any()
        }
        ToolCard::Test {
            entry,
            passed,
            answer,
        } => view! { <TestAnswerCard entry passed answer /> }.into_any(),
    }
}

pub struct TurnEnd {
    stats: Option<TurnStats>,
    done: Option<i64>,
}

fn turn_ends(blocks: &[Block], spans: &Spans) -> Vec<Option<TurnEnd>> {
    let mut ends: Vec<Option<TurnEnd>> = blocks.iter().map(|_| None).collect();
    let mut parts: Vec<Part> = Vec::new();
    let mut done: Option<i64> = None;
    let mut last: Option<usize> = None;
    let close = |ends: &mut Vec<Option<TurnEnd>>,
                 parts: &mut Vec<Part>,
                 done: &mut Option<i64>,
                 last: &mut Option<usize>| {
        if let Some(index) = last.take() {
            ends[index] = Some(TurnEnd {
                stats: stats(parts, spans),
                done: done.take(),
            });
        }
        parts.clear();
        *done = None;
    };
    for (index, block) in blocks.iter().enumerate() {
        match block {
            Block::User { .. } => close(&mut ends, &mut parts, &mut done, &mut last),
            Block::Agent {
                parts: block_parts,
                done: block_done,
                ..
            } => {
                parts.extend(block_parts.iter().cloned());
                done = done.max(*block_done);
                last = Some(index);
            }
            Block::Handoff { .. } => {}
        }
    }
    close(&mut ends, &mut parts, &mut done, &mut last);
    ends
}

fn render_block(key: String, block: Block, end: Option<TurnEnd>, spans: &Spans) -> AnyView {
    match block {
        Block::User { text, sent, images } => view! {
            {user_message(text, images)}
            {sent.map(|at| stamp("Sent", at, "msg-time sent"))}
        }
        .into_any(),
        Block::Handoff { from, to, back, .. } => handoff_view(Some(from), to, String::new(), back),
        Block::Agent { author, parts, .. } => {
            let summary = stats(&parts, spans);
            let Disclosure { open, toggle } = disclosure(format!("{key}/legend"));
            let folded = summary.is_some();
            let improve = turn_improve(&parts, spans);
            view! {
                <div class="turn">
                    <TurnHead author=author.clone() />
                    {summary.as_ref().map(|stats| waterfall(open, toggle, stats, None, improve))}
                    {parts.into_iter().enumerate().map(|(index, part)| match part {
                        Part::Calls(calls) if calls.is_empty() => ().into_any(),
                        Part::Calls(calls) if folded => view! {
                            <div class="turn-fold" class:open=open>{call_card(format!("{key}/{index}"), &author, calls, spans)}</div>
                        }
                        .into_any(),
                        Part::Calls(calls) => call_card(format!("{key}/{index}"), &author, calls, spans),
                        Part::Text(text) => markdown_view(&text).into_any(),
                        Part::Card(card) => card_view(card),
                        Part::Subagent(run) => subagent_view(run),
                        Part::Failed(error) => view! { <p class="run-error">{error}</p> }.into_any(),
                        Part::SignIn(server) => sign_in_notice(server),
                    }).collect_view()}
                    {end.map(|end| totals(end.stats.as_ref(), None, end.done))}
                </div>
            }
            .into_any()
        }
    }
}

fn sign_in_notice(server: String) -> AnyView {
    let opener = use_context::<crate::tools::SignInOpener>();
    let target = server.clone();
    view! {
        <div class="turn-sign-in" role="status">
            <span class="turn-sign-in-head"><span class="server-dot sign-in" aria-hidden="true"></span>{format!("{server} needs sign-in")}</span>
            <span>{format!("A call to {server} couldn't run because it isn't signed in here. Sign in, then send your message again.")}</span>
            {opener.map(|opener| view! {
                <span class="sign-in-actions">
                    <button type="button" class="ds-button primary small" on:click=move |_| opener.0.run(target.clone())>{format!("Sign in to {server}")}</button>
                </span>
            })}
        </div>
    }
    .into_any()
}

fn user_message(text: String, images: Vec<String>) -> AnyView {
    let images = (!images.is_empty()).then(|| {
        view! {
            <div class="msg-images">
                {images.into_iter().map(|blob| {
                    let opened = blob.clone();
                    view! {
                        <button
                            type="button"
                            class="msg-image"
                            title="Open image"
                            on:click=move |_| {
                                let blob = opened.clone();
                                leptos::task::spawn_local(async move {
                                    let _ = crate::ipc::open_file(&blob).await;
                                });
                            }
                        >
                            <crate::ds::file::FileImage blob alt="Attached image" />
                        </button>
                    }
                }).collect_view()}
            </div>
        }
    });
    view! {
        {images}
        {(!text.trim().is_empty()).then(|| view! { <div class="msg-user">{text}</div> })}
    }
    .into_any()
}

fn stamp(word: &'static str, at: i64, class: &'static str) -> AnyView {
    let (time, full) = clock(at);
    view! { <time class=class title=full>{format!("{word} {time}")}</time> }.into_any()
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn type_class(model_type: ModelType) -> &'static str {
    match model_type {
        ModelType::Chat => "",
        ModelType::Decision => " decide",
        ModelType::Image => " image",
    }
}

fn kind_class(kind: Kind) -> &'static str {
    match kind {
        Kind::Plan => "plan",
        Kind::Agent => "agent",
        Kind::Tool => "tool",
    }
}

fn turn_improve(parts: &[Part], spans: &Spans) -> Option<AnyView> {
    let state = use_context::<super::ChatState>()?;
    let turn = tops(parts, spans)
        .first()
        .and_then(|span| spans.root_of(&span.id))
        .filter(|root| root.kind == SpanKind::Turn)?;
    let target = state.improve_target(&turn.id)?;
    let failed = spans.descendants(&turn.id).iter().any(|span| span.failed);
    let (verb, icon) = super::detail::verb_icon(failed);
    Some(
        view! {
            <button type="button" class="turn-improve" class:fix=failed title=format!("{verb} this turn (\u{2318}E)") on:click=move |_| state.edit_target(&target)>
                {icon}{format!("{verb} this turn")}
            </button>
        }
        .into_any(),
    )
}

fn waterfall(
    open: Signal<bool>,
    toggle: Callback<()>,
    stats: &TurnStats,
    in_flight: Option<(Option<Kind>, u64)>,
    improve: Option<AnyView>,
) -> AnyView {
    let last_shade = stats
        .segments
        .iter()
        .rev()
        .find(|segment| segment.model)
        .map_or(0, |segment| segment.shade % 4);
    let pending = in_flight.map(|(running, ms)| {
        let class = match running {
            None => format!("turn-strip-seg model shade-{last_shade} pending"),
            Some(kind) => format!("turn-strip-seg {} pending", kind_class(kind)),
        };
        view! { <span class=class style=format!("flex-grow: {}", ms.max(1))></span> }
    });
    let segments = stats
        .segments
        .iter()
        .map(|segment| {
            let class = match (segment.model, segment.failed) {
                (true, _) => format!(
                    "turn-strip-seg model shade-{}{}",
                    segment.shade % 4,
                    type_class(segment.model_type)
                ),
                (false, true) => "turn-strip-seg failed".to_string(),
                (false, false) => format!("turn-strip-seg {}", kind_class(segment.kind)),
            };
            view! { <span class=class style=format!("flex-grow: {}", segment.ms.max(1)) title=segment.label.clone()></span> }
        })
        .collect_view();
    let roles = stats
        .roles
        .iter()
        .enumerate()
        .map(|(index, role)| {
            let hover = format!("{} role \u{b7} {}", role.role, role.models.join(", "));
            let numbers = format!(
                "{} \u{b7} {} \u{b7} {}",
                duration(role.ms),
                plural(role.calls, "call", "calls"),
                dollars(role.cost_micros)
            );
            view! {
                <span class="turn-legend-item" title=hover>
                    <span class=format!("turn-key-icon shade-{}{}", index % 4, type_class(role.model_type))><crate::ds::icons::ModelIcon kind=role.model_type size=11 /></span>
                    {role.role.clone()}
                    <span class="turn-legend-numbers">{numbers}</span>
                </span>
            }
        })
        .collect_view();
    let kinds = stats
        .kinds
        .iter()
        .filter(|kind| kind.calls > 0)
        .map(|kind| {
            let name = match kind.kind {
                Kind::Plan => "plans",
                Kind::Agent => "agents",
                Kind::Tool => "tools",
            };
            let numbers = format!(
                "{} \u{b7} {}",
                duration(kind.ms),
                plural(kind.calls, "call", "calls")
            );
            view! {
                <span class="turn-legend-item">
                    <span class=format!("turn-key {}", kind_class(kind.kind)) aria-hidden="true"></span>
                    {name}
                    <span class="turn-legend-numbers">{numbers}</span>
                </span>
            }
        })
        .collect_view();
    let running = in_flight.map(|(running, ms)| {
        let (mark, name) = match running {
            None => (
                view! { <span class=format!("turn-key-icon shade-{last_shade}")><crate::ds::icons::ModelIcon kind=ModelType::Chat size=11 /></span> }.into_any(),
                "model call",
            ),
            Some(kind) => (
                view! { <span class=format!("turn-key {} pending", kind_class(kind)) aria-hidden="true"></span> }.into_any(),
                match kind {
                    Kind::Plan => "plan",
                    Kind::Agent => "agent",
                    Kind::Tool => "tool",
                },
            ),
        };
        view! {
            <span class="turn-legend-item">
                {mark}
                {name}
                <span class="turn-legend-numbers">{format!("running \u{b7} {}", duration(ms))}</span>
            </span>
        }
    });
    let legend = view! { <div class="turn-legend">{roles}{kinds}{running}{improve}</div> };
    view! {
        <div class="turn-timing">
            <button
                type="button"
                class="turn-strip"
                aria-expanded=move || open.get().to_string()
                aria-label="Show this turn's calls, and where its time and cost went"
                on:click=move |_| toggle.run(())
            >
                {segments}{pending}
            </button>
            <div class="turn-fold" class:open=open>{legend}</div>
        </div>
    }
    .into_any()
}

fn totals(
    stats: Option<&TurnStats>,
    in_flight: Option<(Option<Kind>, u64)>,
    done: Option<i64>,
) -> AnyView {
    let done = done.map(|at| {
        let (time, full) = clock(at);
        view! { <span title=full>{format!("Done {time}")}</span> }
    });
    let numbers = stats.map(|stats| {
        let wall = stats.wall_ms() + in_flight.map_or(0, |(_, ms)| ms);
        let priced = stats.model_calls > 0;
        let tokens_line = format!(
            "Tokens {} in \u{b7} {} out",
            tokens(stats.input),
            tokens(stats.output)
        );
        let cost = format!("Cost {}", dollars(stats.cost_micros));
        view! {
            <span>{format!("Turn {}", duration(wall))}</span>
            {priced.then(|| view! { <span>{tokens_line}</span><span>{cost}</span> })}
        }
    });
    if done.is_none() && numbers.is_none() {
        return ().into_any();
    }
    view! { <div class="msg-time done turn-totals">{done}{numbers}</div> }.into_any()
}

fn fallback_row(key: &str, index: usize, author: &str, call: Call) -> GroupRow {
    match call {
        Call::Tool {
            id,
            name,
            state,
            ms,
            input,
            error,
            output,
            ..
        } => {
            let (glyph, class, label) = match state {
                ToolCallState::Done => (Some(Glyph::Check), "call-status done", "done"),
                ToolCallState::Failed => (Some(Glyph::Cross), "call-status failed", "failed"),
                ToolCallState::Pending => (None, "call-status pending", "no result"),
            };
            let open = open_call_button(CallDetail {
                id,
                author: author.to_string(),
                name: name.clone(),
                failed: state == ToolCallState::Failed,
                ms,
                input,
                error,
                output,
                finished: state != ToolCallState::Pending,
                facts: Vec::new(),
                model: None,
                recorded: true,
                not_sent: Vec::new(),
            });
            GroupRow {
                view: tool_row(name, glyph, class, label, open, ms.map(duration)),
                running: false,
                failed: state == ToolCallState::Failed,
                ms,
            }
        }
        Call::Model {
            site,
            role,
            model_type,
            model,
            input,
            output,
            ms,
            cost_micros,
            ..
        } => {
            let role = role.unwrap_or_else(|| model.clone());
            let mut facts = vec![
                ("model".to_string(), model.clone()),
                ("role".to_string(), role.clone()),
                ("site".to_string(), site),
                (
                    "tokens".to_string(),
                    format!("{} in \u{b7} {} out", tokens(input), tokens(output)),
                ),
            ];
            if let Some(cost) = cost_micros {
                facts.push(("cost".to_string(), dollars(cost)));
            }
            let open = open_call_button(CallDetail {
                id: format!("{key}/{index}"),
                author: author.to_string(),
                name: role.clone(),
                failed: false,
                ms,
                input: Vec::new(),
                error: None,
                output: Vec::new(),
                finished: true,
                facts,
                model: Some(model_type),
                recorded: false,
                not_sent: Vec::new(),
            });
            let detail = format!("{} \u{2192} {}", tokens(input), tokens(output));
            GroupRow {
                view: model_row(
                    role,
                    model,
                    model_type,
                    detail,
                    open,
                    priced(cost_micros, ms),
                ),
                running: false,
                failed: false,
                ms,
            }
        }
    }
}

fn summary_of(spans: &Spans, top: &[&SpanView]) -> Option<GroupSummary> {
    let names: Vec<String> = top
        .iter()
        .filter(|span| span.kind != SpanKind::Model)
        .map(|span| span.name.clone())
        .collect();
    let models = top
        .iter()
        .filter(|span| span.kind == SpanKind::Model)
        .count();
    if models == 0 {
        return None;
    }
    let finished = top.iter().all(|span| span.finished());
    let took = spans::stats(spans, top)
        .filter(|_| finished)
        .map(|stats| {
            format!(
                "{} \u{b7} {}",
                dollars(stats.cost_micros),
                duration(stats.wall_ms())
            )
        })
        .unwrap_or_default();
    Some(GroupSummary {
        label: calls_label(&names, models),
        took,
    })
}

fn call_card(key: String, author: &str, calls: Vec<Call>, spans: &Spans) -> AnyView {
    let top = tops(&[Part::Calls(calls.clone())], spans);
    let custom = summary_of(spans, &top).or_else(|| {
        let models = calls
            .iter()
            .filter(|call| matches!(call, Call::Model { .. }))
            .count();
        let names: Vec<String> = calls
            .iter()
            .filter_map(|call| match call {
                Call::Tool { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        (models > 0).then(|| GroupSummary {
            label: calls_label(&names, models),
            took: String::new(),
        })
    });
    let rows = calls
        .into_iter()
        .enumerate()
        .map(
            |(index, call)| match call.span().and_then(|id| spans.get(id)) {
                Some(span) => spans::group_row(spans, span, author),
                None => fallback_row(&key, index, author, call),
            },
        )
        .collect();
    match custom {
        Some(custom) => call_group_with(key, rows, Some(custom)),
        None => call_group(key, rows),
    }
}

fn render_live(
    key: String,
    lines: Vec<Line>,
    open: Signal<bool>,
    spans: &Spans,
    author: &str,
) -> impl IntoView {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let flush = |ids: &mut Vec<String>, parts: &mut Vec<AnyView>| {
        let top: Vec<&SpanView> = ids.drain(..).filter_map(|id| spans.get(&id)).collect();
        if top.is_empty() {
            return;
        }
        let custom = summary_of(spans, &top);
        let rows = top
            .iter()
            .map(|span| spans::group_row(spans, span, author))
            .collect();
        let group = call_group_with(format!("{key}/{}", parts.len()), rows, custom);
        parts.push(view! { <div class="turn-fold" class:open=open>{group}</div> }.into_any());
    };
    for line in lines {
        match line {
            Line::Call(id) => ids.push(id),
            Line::Text(text) => {
                flush(&mut ids, &mut parts);
                parts.push(markdown_view(&text).into_any());
            }
            Line::Note(text) => {
                flush(&mut ids, &mut parts);
                parts.push(view! { <p class="msg-meta">{text}</p> }.into_any());
            }
            Line::Handoff { from, to } => {
                flush(&mut ids, &mut parts);
                parts.push(handoff_view(Some(from), to, String::new(), false));
            }
            Line::Tested { detail, approval } => {
                flush(&mut ids, &mut parts);
                parts.push(
                    view! { <crate::shell::test_run::TestedLine detail=*detail approval /> }
                        .into_any(),
                );
            }
            Line::Subagent {
                agent,
                node,
                tools: used,
                status,
                summary,
                is_error,
                seconds,
                ..
            } => {
                flush(&mut ids, &mut parts);
                parts.push(subagent_view(Subagent {
                    agent,
                    node,
                    tools: used,
                    status,
                    summary,
                    is_error,
                    seconds,
                }));
            }
        }
    }
    flush(&mut ids, &mut parts);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(author: &str, done: i64) -> Block {
        Block::Agent {
            author: author.into(),
            parts: vec![Part::Text("hi".into())],
            done: Some(done),
        }
    }

    #[test]
    fn a_turn_gets_one_totals_line_on_its_last_agent_block_even_across_a_handoff() {
        let blocks = vec![
            Block::User {
                text: "build it".into(),
                sent: Some(1),
                images: Vec::new(),
            },
            agent("front_desk", 5),
            Block::Handoff {
                from: "front_desk".into(),
                to: "network_drafter".into(),
                message: "note".into(),
                back: false,
            },
            agent("network_drafter", 9),
            Block::User {
                text: "yes".into(),
                sent: Some(10),
                images: Vec::new(),
            },
            agent("network_drafter", 12),
        ];
        let ends: Vec<Option<i64>> = turn_ends(&blocks, &Spans::default())
            .into_iter()
            .map(|end| end.and_then(|end| end.done))
            .collect();
        assert_eq!(ends, [None, None, None, Some(9), None, Some(12)]);
    }
}
