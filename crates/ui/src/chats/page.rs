use super::blocks::{
    dollars, duration, group, has_calls, stats, tokens, Block, Call, Part, TurnStats,
};
use super::turn::{
    call_group, call_group_with, clock, handoff_view, markdown_view, model_row, tool_row, GroupRow,
    GroupSummary, TurnHead,
};
use super::ChatState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::icons::{GlyphIcon, TypeIcon};
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::activity::QuestionForm;
use crate::shell::transcript::{Line, ToolState};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::ToolCallState;

#[component]
pub fn ChatPage(
    state: ChatState,
    plans: crate::plans::PlansState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    let title = move || {
        state
            .view
            .get()
            .map(|view| view.summary.title)
            .unwrap_or_else(|| "New chat".to_string())
    };
    let agents = move || {
        state
            .view
            .get()
            .map(|view| (view.summary.owner, view.summary.active))
    };
    let delete = move |_: ()| {
        if let Some(id) = state.selected.get_untracked() {
            spawn_local(async move {
                if ipc::delete_thread(&id).await.is_ok() {
                    state.new_chat();
                    state.refresh_threads();
                }
            });
        }
    };
    let now = RwSignal::new(js_sys::Date::now());
    let ticker = set_interval_with_handle(
        move || {
            if state
                .live
                .with_untracked(|live| live.as_ref().is_some_and(|live| !live.finished))
            {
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
    let follow = super::follow::Follow::new();
    follow.watch(move || {
        state.view.track();
        state.pending.track();
        state.live.track();
        state.error.track();
    });
    Effect::new(move |_| {
        state.selected.track();
        follow.pin();
    });
    view! {
        <Show
            when=move || !super::start::chat_blank(state)
            fallback=move || view! { <super::start::ChatStart state plans start_draft /> }
        >
        <section class="chat" aria-label="Chat">
            <header class="chat-head">
                <h1 title=title>{title}</h1>
                {move || agents().map(|(owner, active)| view! {
                    <span class="chat-route">
                        {(!owner.is_empty() && owner != active).then(|| view! {
                            <Chip kind=Kind::Agent name=owner />
                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-label="handed off to"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                        })}
                        <Chip kind=Kind::Agent name=active />
                    </span>
                })}
                <span class="ds-spacer"></span>
                <Show when=move || state.selected.get().is_some()>
                    <Button variant=Variant::Ghost on_click=Callback::new(delete)>"Delete"</Button>
                </Show>
            </header>
            <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
                <div class="chat-entries">
                    {move || {
                        let view = state.view.get();
                        let thread = view.as_ref().map(|view| view.summary.id.clone()).unwrap_or_default();
                        view.map(|view| group(view.entries))
                            .unwrap_or_default()
                            .into_iter()
                            .enumerate()
                            .map(|(index, block)| render_block(format!("{thread}/{index}"), block))
                            .collect_view()
                    }}
                    {move || state.pending.get().map(|text| view! { <div class="msg-user">{text}</div> })}
                    {move || state.live.get().map(|live| {
                        let author = state
                            .view
                            .get()
                            .map(|view| view.summary.active)
                            .unwrap_or_else(|| state.agent.get());
                        view! {
                            <div class="turn live">
                                <TurnHead author />
                                {move || state.live.with(|live| live.as_ref().map(|live| {
                                    let calls = live_calls(&live.lines);
                                    let stats = stats(&[Part::Calls(calls)]).unwrap_or_default();
                                    waterfall(stats, live.in_flight(now.get()))
                                }))}
                                {render_live(format!("live/{}", live.run_id.unwrap_or_default()), live.lines)}
                                {(!live.finished).then(|| view! { <StatusLabel status=Status::Running text="working" /> })}
                            </div>
                            {live.question.map(|question| view! { <QuestionForm question /> })}
                        }
                    })}
                    {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
                </div>
            </div>
            <Composer state />
        </section>
        </Show>
    }
}

fn render_block(key: String, block: Block) -> AnyView {
    match block {
        Block::User { text, sent } => view! {
            <div class="msg-user">{text}</div>
            {sent.map(|at| stamp("Sent", at, "msg-time sent"))}
        }
        .into_any(),
        Block::Handoff {
            from,
            to,
            message,
            back,
        } => handoff_view(Some(from), to, message, back),
        Block::Agent {
            author,
            parts,
            done,
        } => {
            let summary = stats(&parts);
            view! {
                <div class="turn">
                    <TurnHead author />
                    {summary.map(|stats| waterfall(stats, None))}
                    {parts.into_iter().enumerate().map(|(index, part)| match part {
                        Part::Calls(calls) if !has_calls(&calls) => ().into_any(),
                        Part::Calls(calls) => call_card(format!("{key}/{index}"), calls),
                        Part::Text(text) => markdown_view(&text).into_any(),
                    }).collect_view()}
                    {done.map(|at| stamp("Done", at, "msg-time done"))}
                </div>
            }
            .into_any()
        }
    }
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

fn waterfall(stats: TurnStats, in_flight: Option<(bool, u64)>) -> AnyView {
    let wall = stats.wall_ms() + in_flight.map_or(0, |(_, ms)| ms);
    let last_shade = stats
        .segments
        .iter()
        .rev()
        .find(|segment| segment.model)
        .map_or(0, |segment| segment.shade % 4);
    let pending = in_flight.map(|(model, ms)| {
        let class = if model {
            format!("turn-strip-seg model shade-{last_shade} pending")
        } else {
            "turn-strip-seg tool pending".to_string()
        };
        view! { <span class=class style=format!("flex-grow: {}", ms.max(1))></span> }
    });
    let segments = stats
        .segments
        .iter()
        .map(|segment| {
            let class = match (segment.model, segment.failed) {
                (true, _) => format!("turn-strip-seg model shade-{}", segment.shade % 4),
                (false, true) => "turn-strip-seg failed".to_string(),
                (false, false) => "turn-strip-seg tool".to_string(),
            };
            view! { <span class=class style=format!("flex-grow: {}", segment.ms.max(1)) title=segment.label.clone()></span> }
        })
        .collect_view();
    let usage = match stats.cost_micros {
        Some(cost) => format!(
            "{} in \u{b7} {} out \u{b7} {}",
            tokens(stats.input),
            tokens(stats.output),
            dollars(cost)
        ),
        None => format!(
            "{} in \u{b7} {} out",
            tokens(stats.input),
            tokens(stats.output)
        ),
    };
    view! {
        <div class="turn-timing">
            <div class="turn-strip-line">
                <span class="turn-strip" aria-hidden="true">{segments}{pending}</span>
                <span class="turn-took">{duration(wall)}</span>
            </div>
            <div class="turn-legend">
                {stats.roles.iter().enumerate().map(|(index, role)| {
                    let hover = format!("{} role \u{b7} {}", role.role, role.models.join(", "));
                    view! {
                        <span title=hover>
                            <span class=format!("turn-key-icon shade-{}", index % 4)><crate::ds::icons::ModelIcon decision=role.decision size=11 /></span>
                            {format!("{} {} \u{b7} {}", role.role, duration(role.ms), plural(role.calls, "call", "calls"))}
                        </span>
                    }
                }).collect_view()}
                {(stats.tool_calls > 0).then(|| view! {
                    <span><span class="turn-key tool" aria-hidden="true"></span>{format!("tools {} \u{b7} {}", duration(stats.tool_ms), plural(stats.tool_calls, "call", "calls"))}</span>
                })}
                {(stats.model_calls > 0).then(|| view! { <span class="mono">{usage}</span> })}
            </div>
        </div>
    }
    .into_any()
}

fn call_card(key: String, calls: Vec<Call>) -> AnyView {
    let part_stats = stats(&[Part::Calls(calls.clone())]);
    let tool_count = calls
        .iter()
        .filter(|call| !matches!(call, Call::Model { .. }))
        .count();
    let custom = part_stats.map(|part| {
        let took = match part.cost_micros {
            Some(cost) => format!("{} \u{b7} {}", dollars(cost), duration(part.wall_ms())),
            None => duration(part.wall_ms()),
        };
        GroupSummary {
            label: format!(
                "{} \u{b7} {}",
                plural(tool_count, "tool", "tools"),
                plural(part.model_calls, "model call", "model calls")
            ),
            took,
        }
    });
    let rows = calls
        .into_iter()
        .map(|call| match call {
            Call::Tool { name, state, summary, ms } => {
                let (glyph, class, label) = match state {
                    ToolCallState::Done => (Some(Glyph::Check), "call-status done", "done"),
                    ToolCallState::Failed => (Some(Glyph::Cross), "call-status failed", "failed"),
                    ToolCallState::Pending => (None, "call-status pending", "no result"),
                };
                GroupRow {
                    view: tool_row(name, glyph, class, label, summary, ms.map(duration)),
                    running: false,
                    failed: state == ToolCallState::Failed,
                    ms,
                }
            }
            Call::Model { role, decision, model, input, output, ms, cost_micros } => {
                let detail = format!("{} \u{2192} {}", tokens(input), tokens(output));
                GroupRow {
                    view: model_row(role.unwrap_or_else(|| model.clone()), model, decision, detail, priced(cost_micros, ms)),
                    running: false,
                    failed: false,
                    ms,
                }
            }
            Call::Subagent { agent, finished, steps } => GroupRow {
                view: view! {
                    <div class="call-row subagent">
                        <span class="call-status done">{finished.then(|| view! { <GlyphIcon glyph=Glyph::Check /> })}</span>
                        <span class="call-name">
                            <TypeIcon kind=Kind::Agent size=12 />
                            {format!("agent__{agent}")}
                            <span class="call-meta">{format!("subagent \u{b7} {steps} messages{}", if finished { "" } else { " \u{b7} stopped before answering" })}</span>
                        </span>
                    </div>
                }
                .into_any(),
                running: false,
                failed: false,
                ms: None,
            },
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
                decision,
                model,
                input,
                output,
                ms,
                cost_micros,
            } => Some(Call::Model {
                role: Some(role.clone()),
                decision: *decision,
                model: model.clone(),
                input: *input,
                output: *output,
                ms: Some(*ms),
                cost_micros: *cost_micros,
            }),
            Line::Tool {
                name,
                state: ToolState::Done | ToolState::Failed,
                ms,
                ..
            } => Some(Call::Tool {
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
            }),
            _ => None,
        })
        .collect()
}

enum LiveRow {
    Tool(String, ToolState, Option<u64>),
    Model(String, String, bool, String, u64, Option<u64>),
}

fn render_live(key: String, lines: Vec<Line>) -> impl IntoView {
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
        let custom = (*models > 0).then(|| GroupSummary {
            label: format!(
                "{} \u{b7} {}",
                plural(*tools, "tool", "tools"),
                plural(*models, "model call", "model calls")
            ),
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
                        view: tool_row(
                            name,
                            Some(glyph),
                            class,
                            label,
                            String::new(),
                            ms.map(duration),
                        ),
                        running: state == ToolState::Running,
                        failed: state == ToolState::Failed,
                        ms,
                    }
                }
                LiveRow::Model(role, model, decision, detail, ms, cost) => GroupRow {
                    view: model_row(role, model, decision, detail, priced(cost, Some(ms))),
                    running: false,
                    failed: false,
                    ms: Some(ms),
                },
            })
            .collect();
        parts.push(call_group_with(
            format!("{key}/{}", parts.len()),
            group_rows,
            custom,
        ));
        *models = 0;
        *tools = 0;
    };
    for line in lines {
        match line {
            Line::Tool { name, state, ms } => {
                tools += 1;
                rows.push(LiveRow::Tool(name, state, ms));
            }
            Line::Model {
                role,
                decision,
                model,
                input,
                output,
                ms,
                cost_micros,
            } => {
                models += 1;
                let detail = format!("{} \u{2192} {}", tokens(input), tokens(output));
                rows.push(LiveRow::Model(
                    role,
                    model,
                    decision,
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
        }
    }
    flush(&mut rows, &mut parts, &mut models, &mut tools);
    parts
}

#[component]
fn Composer(state: ChatState) -> impl IntoView {
    let agent = move || {
        state
            .view
            .get()
            .map(|view| view.summary.active)
            .unwrap_or_else(|| state.agent.get())
    };
    let placeholder = move || {
        if state.selected.get().is_some() {
            format!("Reply to {}", agent())
        } else {
            format!("Message {}", agent())
        }
    };
    view! {
        <form class="composer" on:submit=move |event| { event.prevent_default(); state.send(); }>
            <div class="composer-inner">
                <div class="composer-agent">
                    <Show
                        when=move || state.selected.get().is_none()
                        fallback=move || view! {
                            <span>"Talking to"</span>
                            <Chip kind=Kind::Agent name=agent() />
                        }
                    >
                        <label for="composer-agent">"Agent"</label>
                        <select
                            id="composer-agent"
                            prop:value=move || state.agent.get()
                            on:change=move |event| state.agent.set(event_target_value(&event))
                        >
                            {move || state.agents.get().into_iter().map(|agent| {
                                let value = agent.name.clone();
                                view! { <option value=value title=agent.description.clone()>{agent.name}</option> }
                            }).collect_view()}
                        </select>
                    </Show>
                </div>
                <div class="composer-box">
                    <textarea
                        id="composer"
                        rows="2"
                        placeholder=placeholder
                        aria-label="Message"
                        prop:value=move || state.draft.get()
                        on:input=move |event| state.draft.set(event_target_value(&event))
                        on:keydown=move |event| {
                            if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                                event.prevent_default();
                                state.send();
                            }
                        }
                    ></textarea>
                    <Show
                        when=move || state.sending.get()
                        fallback=move || view! {
                            <button type="submit" class="composer-send" aria-label="Send" title="Send (Enter)">
                                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                            </button>
                        }
                    >
                        <button type="button" class="composer-send" aria-label="Stop" title="Stop" on:click=move |_| state.stop()>
                            <svg width="14" height="14" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="5" width="14" height="14" rx="2" fill="currentColor"></rect></svg>
                        </button>
                    </Show>
                </div>
            </div>
        </form>
    }
}
