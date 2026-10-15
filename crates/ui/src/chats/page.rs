use super::ChatState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::identity::Avatar;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::activity::QuestionForm;
use crate::shell::transcript::{Line, ToolState};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{EntryView, ToolCallState};

#[component]
pub fn ChatPage(state: ChatState) -> impl IntoView {
    let title = move || {
        state
            .view
            .get()
            .map(|view| view.summary.title)
            .unwrap_or_else(|| "New chat".to_string())
    };
    let active = move || state.view.get().map(|view| view.summary.active);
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
    view! {
        <section class="chat" aria-label="Chat">
            <header class="chat-head">
                <h1 title=title>{title}</h1>
                {move || active().map(|name| view! { <Chip kind=Kind::Agent name /> })}
                <span class="ds-spacer"></span>
                <Show when=move || state.selected.get().is_some()>
                    <Button variant=Variant::Ghost on_click=Callback::new(delete)>"Delete"</Button>
                </Show>
            </header>
            <div class="chat-scroll">
                <div class="chat-entries">
                    {move || {
                        state
                            .view
                            .get()
                            .map(|view| view.entries)
                            .unwrap_or_default()
                            .into_iter()
                            .map(render_entry)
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
                            <div class="msg-agent live">
                                <Avatar kind=Kind::Agent />
                                <div class="msg-body">
                                    <b class="msg-author">{author}</b>
                                    {live.lines.into_iter().map(render_live).collect_view()}
                                    {(!live.finished).then(|| view! { <StatusLabel status=Status::Running text="working" /> })}
                                </div>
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

fn render_entry(entry: EntryView) -> AnyView {
    match entry {
        EntryView::User { text } => view! { <div class="msg-user">{text}</div> }.into_any(),
        EntryView::Agent { author, text } => view! {
            <div class="msg-agent">
                <Avatar kind=Kind::Agent />
                <div class="msg-body">
                    <b class="msg-author">{author}</b>
                    <p class="msg-text">{text}</p>
                </div>
            </div>
        }
        .into_any(),
        EntryView::Tool { name, state, .. } => {
            let (status, label) = match state {
                ToolCallState::Pending => (Status::Neutral, "no result"),
                ToolCallState::Done => (Status::Done, "done"),
                ToolCallState::Failed => (Status::Failed, "failed"),
            };
            view! {
                <div class="msg-tool">
                    <Chip kind=Kind::Tool name />
                    <StatusLabel status text=label />
                </div>
            }
            .into_any()
        }
        EntryView::Handoff { from, to, back, .. } => view! {
            <div class="msg-handoff">
                <Chip kind=Kind::Agent name=from />
                <span>{if back { "handed back to" } else { "handed off to" }}</span>
                <Chip kind=Kind::Agent name=to />
            </div>
        }
        .into_any(),
        EntryView::Subagent {
            caller,
            agent,
            finished,
            steps,
        } => view! {
            <div class="msg-subagent">
                <Chip kind=Kind::Agent name=caller />
                <span>"ran"</span>
                <Chip kind=Kind::Agent name=agent />
                <span class="msg-meta">
                    {format!("{steps} messages{}", if finished { "" } else { " · stopped before answering" })}
                </span>
            </div>
        }
        .into_any(),
    }
}

fn render_live(line: Line) -> AnyView {
    match line {
        Line::Text(text) => view! { <p class="msg-text">{text}</p> }.into_any(),
        Line::Tool { name, state } => {
            let status = match state {
                ToolState::Running => Status::Running,
                ToolState::Done => Status::Done,
                ToolState::Failed => Status::Failed,
            };
            view! {
                <div class="msg-tool">
                    <Chip kind=Kind::Tool name />
                    <StatusLabel status />
                </div>
            }
            .into_any()
        }
        Line::Note(text) => view! { <p class="msg-meta">{text}</p> }.into_any(),
    }
}

#[component]
fn Composer(state: ChatState) -> impl IntoView {
    let placeholder = move || {
        let agent = state
            .view
            .get()
            .map(|view| view.summary.active)
            .unwrap_or_else(|| state.agent.get());
        format!("Message {agent}")
    };
    view! {
        <form class="composer" on:submit=move |event| { event.prevent_default(); state.send(); }>
            <Show when=move || state.selected.get().is_none()>
                <label class="composer-agent">
                    <span>"Agent"</span>
                    <select
                        prop:value=move || state.agent.get()
                        on:change=move |event| state.agent.set(event_target_value(&event))
                    >
                        {move || state.agents.get().into_iter().map(|agent| {
                            let value = agent.name.clone();
                            view! { <option value=value title=agent.description.clone()>{agent.name}</option> }
                        }).collect_view()}
                    </select>
                </label>
            </Show>
            <textarea
                rows="3"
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
            <div class="composer-actions">
                <span class="composer-hint">"Enter to send · Shift+Enter for a new line"</span>
                <Show
                    when=move || state.sending.get()
                    fallback=move || view! {
                        <Button variant=Variant::Primary on_click=Callback::new(move |_| state.send())>"Send"</Button>
                    }
                >
                    <Button on_click=Callback::new(move |_| state.stop())>"Stop"</Button>
                </Show>
            </div>
        </form>
    }
}
