use super::blocks::{duration, group, Block, Call, Part};
use super::turn::{call_group, handoff_view, markdown_view, tool_row, GroupRow, TurnHead};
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
pub fn ChatPage(state: ChatState) -> impl IntoView {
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
    }
}

fn render_block(key: String, block: Block) -> AnyView {
    match block {
        Block::User(text) => view! { <div class="msg-user">{text}</div> }.into_any(),
        Block::Handoff {
            from,
            to,
            message,
            back,
        } => handoff_view(Some(from), to, message, back),
        Block::Agent { author, parts } => view! {
            <div class="turn">
                <TurnHead author />
                {parts.into_iter().enumerate().map(|(index, part)| match part {
                    Part::Calls(calls) => call_card(format!("{key}/{index}"), calls),
                    Part::Text(text) => markdown_view(&text).into_any(),
                }).collect_view()}
            </div>
        }
        .into_any(),
    }
}

fn call_card(key: String, calls: Vec<Call>) -> AnyView {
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
    call_group(key, rows)
}

fn render_live(key: String, lines: Vec<Line>) -> impl IntoView {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut tools: Vec<(String, ToolState, Option<u64>)> = Vec::new();
    let flush = |tools: &mut Vec<(String, ToolState, Option<u64>)>, parts: &mut Vec<AnyView>| {
        if tools.is_empty() {
            return;
        }
        let rows = std::mem::take(tools)
            .into_iter()
            .map(|(name, state, ms)| {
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
            })
            .collect();
        parts.push(call_group(format!("{key}/{}", parts.len()), rows));
    };
    for line in lines {
        match line {
            Line::Tool { name, state, ms } => tools.push((name, state, ms)),
            Line::Text(text) => {
                flush(&mut tools, &mut parts);
                parts.push(markdown_view(&text).into_any());
            }
            Line::Note(text) => {
                flush(&mut tools, &mut parts);
                parts.push(view! { <p class="msg-meta">{text}</p> }.into_any());
            }
            Line::Handoff { from, to } => {
                flush(&mut tools, &mut parts);
                parts.push(handoff_view(Some(from), to, String::new(), false));
            }
        }
    }
    flush(&mut tools, &mut parts);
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
