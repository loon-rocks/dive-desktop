use super::blocks::{
    dollars, duration, group, has_calls, is_subagent_tool, stats, tokens, Block, Call, Part,
    Subagent, TurnStats,
};
use super::network::{InterviewCard, RestateCard, SubagentBlock, TestAnswerCard};
use super::turn::{
    call_group, call_group_with, calls_label, clock, disclosure, handoff_view, markdown_view,
    model_row, nested_tool_row, open_call_button, tool_row, Disclosure, GroupRow, GroupSummary,
    TurnHead,
};
use super::CallDetail;
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::shell::activity::QuestionForm;
use crate::shell::transcript::{Line, ToolState, Transcript};
use leptos::prelude::*;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{DraftKind, NestedCall, ThreadView, ToolCallState, ToolCard};

#[component]
pub fn ThreadEntries(
    view: Signal<Option<ThreadView>>,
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
            let thread = view.as_ref().map(|view| view.summary.id.clone()).unwrap_or_default();
            let blocks = view.map(|view| group(view.entries)).unwrap_or_default();
            let ends = turn_ends(&blocks);
            blocks
                .into_iter()
                .zip(ends)
                .enumerate()
                .map(|(index, (block, end))| render_block(format!("{thread}/{index}"), block, end))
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
                    <TurnHead author />
                    {move || live.with(|live| live.as_ref().map(|live| {
                        let calls = live_calls(&live.lines);
                        let stats = stats(&[Part::Calls(calls)]).unwrap_or_default();
                        let in_flight = live.in_flight(now.get()).map(|(model, ms)| {
                            ((!model).then(|| live.running_kind()), ms)
                        });
                        view! {
                            {waterfall(open, toggle, &stats, in_flight)}
                            {totals(Some(&stats), in_flight, None)}
                        }
                    }))}
                    {render_live(format!("live/{}", current.run_id.unwrap_or_default()), current.lines, open)}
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

fn turn_ends(blocks: &[Block]) -> Vec<Option<TurnEnd>> {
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
                stats: stats(parts),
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

fn render_block(key: String, block: Block, end: Option<TurnEnd>) -> AnyView {
    match block {
        Block::User { text, sent, images } => view! {
            {user_message(text, images)}
            {sent.map(|at| stamp("Sent", at, "msg-time sent"))}
        }
        .into_any(),
        Block::Handoff { from, to, back, .. } => handoff_view(Some(from), to, String::new(), back),
        Block::Agent { author, parts, .. } => {
            let summary = stats(&parts);
            let Disclosure { open, toggle } = disclosure(format!("{key}/legend"));
            let folded = summary.is_some();
            view! {
                <div class="turn">
                    <TurnHead author=author.clone() />
                    {summary.as_ref().map(|stats| waterfall(open, toggle, stats, None))}
                    {parts.into_iter().enumerate().map(|(index, part)| match part {
                        Part::Calls(calls) if !has_calls(&calls) => ().into_any(),
                        Part::Calls(calls) if folded => view! {
                            <div class="turn-fold" class:open=open>{call_card(format!("{key}/{index}"), &author, calls)}</div>
                        }
                        .into_any(),
                        Part::Calls(calls) => call_card(format!("{key}/{index}"), &author, calls),
                        Part::Text(text) => markdown_view(&text).into_any(),
                        Part::Card(card) => card_view(card),
                        Part::Subagent(run) => subagent_view(run),
                    }).collect_view()}
                    {end.map(|end| totals(end.stats.as_ref(), None, end.done))}
                </div>
            }
            .into_any()
        }
    }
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

fn priced(cost_micros: Option<u64>, ms: Option<u64>) -> Option<String> {
    match (cost_micros, ms) {
        (Some(cost), Some(ms)) => Some(format!("{} \u{b7} {}", dollars(cost), duration(ms))),
        (Some(cost), None) => Some(dollars(cost)),
        (None, ms) => ms.map(duration),
    }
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

fn waterfall(
    open: Signal<bool>,
    toggle: Callback<()>,
    stats: &TurnStats,
    in_flight: Option<(Option<Kind>, u64)>,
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
    let legend = view! { <div class="turn-legend">{roles}{kinds}{running}</div> };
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

fn nested_count(calls: &[NestedCall]) -> usize {
    calls
        .iter()
        .map(|call| match call {
            NestedCall::Model(_) => 1,
            NestedCall::Tool { calls, .. } => 1 + nested_count(calls),
        })
        .sum()
}

fn nested_cost(calls: &[NestedCall]) -> Option<u64> {
    calls
        .iter()
        .filter_map(|call| match call {
            NestedCall::Model(model) => model.cost_micros,
            NestedCall::Tool { calls, .. } => nested_cost(calls),
        })
        .reduce(|sum, cost| sum + cost)
}

fn nest(
    parent: &str,
    key: String,
    name: String,
    failed: bool,
    ms: Option<u64>,
    calls: Vec<NestedCall>,
    open: Option<AnyView>,
) -> AnyView {
    let took = priced(nested_cost(&calls), ms);
    let count = nested_count(&calls);
    let children = nested_views(parent, &key, &name, calls);
    nested_tool_row(key, name, failed, count, took, open, children)
}

pub struct ModelCall {
    pub role: String,
    pub model: String,
    pub model_type: ModelType,
    pub site: String,
    pub input: u64,
    pub output: u64,
    pub ms: Option<u64>,
    pub cost_micros: Option<u64>,
}

pub fn model_detail(id: String, author: String, call: ModelCall) -> CallDetail {
    let mut facts = vec![
        ("model".to_string(), call.model),
        ("role".to_string(), call.role.clone()),
    ];
    if !call.site.is_empty() {
        facts.push(("site".to_string(), call.site));
    }
    facts.push((
        "tokens".to_string(),
        format!(
            "{} in \u{b7} {} out",
            tokens(call.input),
            tokens(call.output)
        ),
    ));
    if let Some(cost) = call.cost_micros {
        facts.push(("cost".to_string(), dollars(cost)));
    }
    CallDetail {
        id,
        author,
        name: call.role,
        failed: false,
        ms: call.ms,
        input: Vec::new(),
        error: None,
        output: Vec::new(),
        finished: true,
        facts,
        model: Some(call.model_type),
        recorded: false,
    }
}

pub fn nested_tool_detail(
    id: String,
    caller: String,
    name: String,
    failed: bool,
    ms: u64,
    calls: &[NestedCall],
) -> CallDetail {
    let mut facts = vec![
        ("tool".to_string(), name.clone()),
        (
            "status".to_string(),
            if failed { "failed" } else { "done" }.to_string(),
        ),
    ];
    if !calls.is_empty() {
        facts.push(("calls made".to_string(), nested_count(calls).to_string()));
    }
    if let Some(cost) = nested_cost(calls) {
        facts.push(("cost".to_string(), dollars(cost)));
    }
    CallDetail {
        id,
        author: caller,
        name,
        failed,
        ms: Some(ms),
        input: Vec::new(),
        error: None,
        output: Vec::new(),
        finished: true,
        facts,
        model: None,
        recorded: false,
    }
}

fn nested_views(parent: &str, key: &str, caller: &str, calls: Vec<NestedCall>) -> Vec<AnyView> {
    calls
        .into_iter()
        .enumerate()
        .map(|(index, call)| {
            let id = format!("{parent}/{index}");
            match call {
                NestedCall::Model(model) => {
                    let detail = format!(
                        "{} \u{2192} {}",
                        tokens(model.input_tokens),
                        tokens(model.output_tokens)
                    );
                    let took = priced(model.cost_micros, Some(model.ms));
                    let open = open_call_button(model_detail(
                        id,
                        caller.to_string(),
                        ModelCall {
                            role: model.role.clone(),
                            model: model.model.clone(),
                            model_type: model.model_type,
                            site: model.site,
                            input: model.input_tokens,
                            output: model.output_tokens,
                            ms: Some(model.ms),
                            cost_micros: model.cost_micros,
                        },
                    ));
                    model_row(
                        model.role,
                        model.model,
                        model.model_type,
                        detail,
                        open,
                        took,
                    )
                }
                NestedCall::Tool {
                    name,
                    ms,
                    failed,
                    calls,
                } => {
                    let open = open_call_button(nested_tool_detail(
                        id.clone(),
                        caller.to_string(),
                        name.clone(),
                        failed,
                        ms,
                        &calls,
                    ));
                    if calls.is_empty() {
                        let (glyph, class, label) = if failed {
                            (Glyph::Cross, "call-status failed", "failed")
                        } else {
                            (Glyph::Check, "call-status done", "done")
                        };
                        tool_row(name, Some(glyph), class, label, open, Some(duration(ms)))
                    } else {
                        nest(
                            &id,
                            format!("{key}/{index}"),
                            name,
                            failed,
                            Some(ms),
                            calls,
                            open,
                        )
                    }
                }
            }
        })
        .collect()
}

fn call_card(key: String, author: &str, calls: Vec<Call>) -> AnyView {
    let part_stats = stats(&[Part::Calls(calls.clone())]);
    let tool_names: Vec<String> = calls
        .iter()
        .filter_map(|call| match call {
            Call::Tool {
                name,
                hidden: false,
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let custom = part_stats.map(|part| {
        let took = format!(
            "{} \u{b7} {}",
            dollars(part.cost_micros),
            duration(part.wall_ms())
        );
        GroupSummary {
            label: calls_label(&tool_names, part.model_calls),
            took,
        }
    });
    let rows = calls
        .into_iter()
        .enumerate()
        .filter(|(_, call)| {
            !matches!(
                call,
                Call::Tool { hidden: true, .. } | Call::Model { nested: true, .. }
            )
        })
        .map(|(index, call)| match call {
            Call::Tool {
                id,
                name,
                state,
                ms,
                nested,
                input,
                error,
                output,
                ..
            } if !nested.is_empty() => {
                let failed = state == ToolCallState::Failed;
                let open = open_call_button(CallDetail {
                    id: id.clone(),
                    author: author.to_string(),
                    name: name.clone(),
                    failed,
                    ms,
                    input,
                    error,
                    output,
                    finished: state != ToolCallState::Pending,
                    facts: Vec::new(),
                    model: None,
                    recorded: true,
                });
                GroupRow {
                    view: nest(
                        &id,
                        format!("{key}/{index}"),
                        name,
                        failed,
                        ms,
                        nested,
                        open,
                    ),
                    running: false,
                    failed,
                    ms,
                }
            }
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
                let detail = format!("{} \u{2192} {}", tokens(input), tokens(output));
                let role = role.unwrap_or_else(|| model.clone());
                let open = open_call_button(model_detail(
                    format!("{key}/{index}"),
                    author.to_string(),
                    ModelCall {
                        role: role.clone(),
                        model: model.clone(),
                        model_type,
                        site,
                        input,
                        output,
                        ms,
                        cost_micros,
                    },
                ));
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
        })
        .collect();
    match custom {
        Some(custom) => call_group_with(key, rows, Some(custom)),
        None => call_group(key, rows),
    }
}

fn live_calls(lines: &[Line]) -> Vec<Call> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Model {
                role,
                model_type,
                model,
                input,
                output,
                image_tokens,
                ms,
                cost_micros,
                nested,
            } => Some(Call::Model {
                site: String::new(),
                role: Some(role.clone()),
                model_type: *model_type,
                model: model.clone(),
                input: *input,
                output: *output,
                image_tokens: *image_tokens,
                ms: Some(*ms),
                cost_micros: *cost_micros,
                nested: *nested,
            }),
            Line::Tool {
                name,
                state: ToolState::Done | ToolState::Failed,
                ms,
                ..
            } => Some(Call::Tool {
                id: String::new(),
                name: name.clone(),
                state: match line {
                    Line::Tool {
                        state: ToolState::Failed,
                        ..
                    } => ToolCallState::Failed,
                    _ => ToolCallState::Done,
                },
                summary: String::new(),
                ms: *ms,
                hidden: is_subagent_tool(name),
                nested: Vec::new(),
                input: Vec::new(),
                error: None,
                output: Vec::new(),
            }),
            _ => None,
        })
        .collect()
}

enum LiveRow {
    Tool(String, ToolState, Option<u64>),
    Model(String, String, ModelType, String, u64, Option<u64>),
}

fn render_live(key: String, lines: Vec<Line>, open: Signal<bool>) -> impl IntoView {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut rows: Vec<LiveRow> = Vec::new();
    let mut models = 0usize;
    let mut tools = 0usize;
    let flush = |rows: &mut Vec<LiveRow>,
                 parts: &mut Vec<AnyView>,
                 models: &mut usize,
                 tools: &mut usize| {
        if *tools == 0 {
            rows.clear();
            *models = 0;
            return;
        }
        let names: Vec<String> = rows
            .iter()
            .filter_map(|row| match row {
                LiveRow::Tool(name, ..) => Some(name.clone()),
                LiveRow::Model(..) => None,
            })
            .collect();
        let custom = (*models > 0).then(|| GroupSummary {
            label: calls_label(&names, *models),
            took: String::new(),
        });
        let group_rows = std::mem::take(rows)
            .into_iter()
            .map(|row| match row {
                LiveRow::Tool(name, state, ms) => {
                    let (glyph, class, label) = match state {
                        ToolState::Running => (Glyph::Spin, "call-status running", "running"),
                        ToolState::Done => (Glyph::Check, "call-status done", "done"),
                        ToolState::Failed => (Glyph::Cross, "call-status failed", "failed"),
                    };
                    GroupRow {
                        view: tool_row(name, Some(glyph), class, label, None, ms.map(duration)),
                        running: state == ToolState::Running,
                        failed: state == ToolState::Failed,
                        ms,
                    }
                }
                LiveRow::Model(role, model, model_type, detail, ms, cost) => GroupRow {
                    view: model_row(
                        role,
                        model,
                        model_type,
                        detail,
                        None,
                        priced(cost, Some(ms)),
                    ),
                    running: false,
                    failed: false,
                    ms: Some(ms),
                },
            })
            .collect();
        let group = call_group_with(format!("{key}/{}", parts.len()), group_rows, custom);
        parts.push(view! { <div class="turn-fold" class:open=open>{group}</div> }.into_any());
        *models = 0;
        *tools = 0;
    };
    for line in lines {
        match line {
            Line::Tool { name, .. } if is_subagent_tool(&name) => {}
            Line::Tool { name, state, ms } => {
                tools += 1;
                rows.push(LiveRow::Tool(name, state, ms));
            }
            Line::Model { nested: true, .. } => {}
            Line::Model {
                role,
                model_type,
                model,
                input,
                output,
                ms,
                cost_micros,
                ..
            } => {
                models += 1;
                let detail = format!("{} \u{2192} {}", tokens(input), tokens(output));
                rows.push(LiveRow::Model(
                    role,
                    model,
                    model_type,
                    detail,
                    ms,
                    cost_micros,
                ));
            }
            Line::Text(text) => {
                flush(&mut rows, &mut parts, &mut models, &mut tools);
                parts.push(markdown_view(&text).into_any());
            }
            Line::Note(text) => {
                flush(&mut rows, &mut parts, &mut models, &mut tools);
                parts.push(view! { <p class="msg-meta">{text}</p> }.into_any());
            }
            Line::Handoff { from, to } => {
                flush(&mut rows, &mut parts, &mut models, &mut tools);
                parts.push(handoff_view(Some(from), to, String::new(), false));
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
                flush(&mut rows, &mut parts, &mut models, &mut tools);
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
    flush(&mut rows, &mut parts, &mut models, &mut tools);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::NestedModel;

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
        let ends: Vec<Option<i64>> = turn_ends(&blocks)
            .into_iter()
            .map(|end| end.and_then(|end| end.done))
            .collect();
        assert_eq!(ends, [None, None, None, Some(9), None, Some(12)]);
    }

    fn decide() -> NestedCall {
        NestedCall::Model(NestedModel {
            agent: "researcher".into(),
            site: "gate".into(),
            role: "decider".into(),
            model_type: ModelType::Decision,
            model: "system-one".into(),
            input_tokens: 400,
            output_tokens: 1,
            image_tokens: 0,
            ms: 90,
            cost_micros: Some(20),
        })
    }

    #[test]
    fn model_and_decision_calls_have_details_but_no_edit_evidence() {
        let detail = model_detail(
            "t/0/1".into(),
            "researcher".into(),
            ModelCall {
                role: "decider".into(),
                model: "system-one".into(),
                model_type: ModelType::Decision,
                site: "gate".into(),
                input: 400,
                output: 1,
                ms: Some(90),
                cost_micros: Some(20),
            },
        );
        assert!(detail.shows_anything());
        assert_eq!(detail.model, Some(ModelType::Decision));
        assert!(!detail.recorded);
        assert!(detail
            .facts
            .iter()
            .any(|(key, value)| key == "site" && value == "gate"));
    }

    #[test]
    fn nested_tools_have_details_with_or_without_calls_of_their_own() {
        let leaf = nested_tool_detail(
            "call_1/0".into(),
            "plan__research".into(),
            "user__searxng_search".into(),
            false,
            300,
            &[],
        );
        assert!(leaf.shows_anything());
        assert!(!leaf.recorded);
        let parent = nested_tool_detail(
            "call_1/1".into(),
            "plan__research".into(),
            "plan__rank".into(),
            true,
            900,
            &[decide(), decide()],
        );
        assert!(parent.shows_anything());
        assert!(parent
            .facts
            .iter()
            .any(|(key, value)| key == "calls made" && value == "2"));
    }
}
