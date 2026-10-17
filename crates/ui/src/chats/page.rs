use super::ChatState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;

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
                <div class="chat-head-title">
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
                </div>
                <Show when=move || state.selected.get().is_some()>
                    <Button variant=Variant::Ghost on_click=Callback::new(delete)>"Delete"</Button>
                </Show>
            </header>
            <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
                <div class="chat-entries">
                    <super::thread::ThreadEntries
                        view=Signal::derive(move || state.view.get())
                        pending=Signal::derive(move || state.pending.get())
                        live=Signal::derive(move || state.live.get())
                        author=Signal::derive(move || state.view.get().map(|view| view.summary.active).unwrap_or_else(|| state.agent.get()))
                    />
                    {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
                </div>
            </div>
            <Composer state />
        </section>
        </Show>
    }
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
