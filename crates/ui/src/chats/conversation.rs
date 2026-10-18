use super::follow::Follow;
use super::thread::ThreadEntries;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::Kind;
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use loon_dive_ipc::{AgentSummary, ThreadView};

#[component]
pub fn ChatHead(
    #[prop(into)] title: Signal<String>,
    #[prop(into)] route: Signal<Option<(String, String)>>,
    #[prop(into)] deletable: Signal<bool>,
    on_delete: Callback<()>,
    #[prop(optional, into)] source: Option<Signal<Option<(String, String)>>>,
    #[prop(optional)] open_source: Option<Callback<String>>,
) -> impl IntoView {
    let source = move || source.and_then(|source| source.get());
    view! {
        <header class="chat-head">
            <div class="chat-head-title">
                <h1 title=move || title.get()>{move || title.get()}</h1>
                {move || route.get().map(|(owner, active)| view! {
                    <span class="chat-route">
                        {(!owner.is_empty() && owner != active).then(|| view! {
                            <Chip kind=Kind::Agent name=owner />
                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-label="handed off to"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                        })}
                        <Chip kind=Kind::Agent name=active />
                    </span>
                })}
                {move || source().map(|(id, title)| view! {
                    <button
                        type="button"
                        class="chat-source"
                        title=format!("Open \u{201c}{title}\u{201d}")
                        on:click=move |_| if let Some(open) = open_source { open.run(id.clone()) }
                    >
                        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"></path><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"></path></svg>
                        <span class="chat-source-text">{format!("From \u{201c}{title}\u{201d}")}</span>
                    </button>
                })}
            </div>
            <Show when=move || deletable.get()>
                <Button variant=Variant::Ghost on_click=on_delete>"Delete"</Button>
            </Show>
        </header>
    }
}

#[component]
pub fn Conversation(
    follow: Follow,
    #[prop(into)] view: Signal<Option<ThreadView>>,
    #[prop(into)] pending: Signal<Option<String>>,
    #[prop(into)] live: Signal<Option<Transcript>>,
    #[prop(into)] author: Signal<String>,
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
            <div class="chat-entries">
                <ThreadEntries view pending live author />
                {children.map(|children| children())}
                {move || error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
            </div>
        </div>
    }
}

#[component]
pub fn MessageInput(
    draft: RwSignal<String>,
    #[prop(into)] placeholder: Signal<String>,
    send: Callback<()>,
    #[prop(default = 2)] rows: u32,
    #[prop(default = None)] id: Option<&'static str>,
) -> impl IntoView {
    view! {
        <textarea
            id=id
            rows=rows
            aria-label="Message"
            placeholder=move || placeholder.get()
            prop:value=move || draft.get()
            on:input=move |event| draft.set(event_target_value(&event))
            on:keydown=move |event| {
                if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                    event.prevent_default();
                    send.run(());
                }
            }
        ></textarea>
    }
}

#[component]
pub fn SendButton() -> impl IntoView {
    view! {
        <button type="submit" class="composer-send" aria-label="Send" title="Send (Enter)">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
        </button>
    }
}

#[component]
pub fn Composer(
    draft: RwSignal<String>,
    #[prop(into)] placeholder: Signal<String>,
    send: Callback<()>,
    #[prop(optional, into)] running: Signal<bool>,
    #[prop(optional)] on_stop: Option<Callback<()>>,
    #[prop(optional)] input_id: Option<&'static str>,
    children: Children,
) -> impl IntoView {
    let stoppable = move || on_stop.is_some() && running.get();
    view! {
        <form class="composer" on:submit=move |event| { event.prevent_default(); send.run(()); }>
            <div class="composer-inner">
                <div class="composer-agent">{children()}</div>
                <div class="composer-box">
                    <MessageInput draft placeholder send id=input_id />
                    <Show when=stoppable fallback=|| view! { <SendButton /> }>
                        <button
                            type="button"
                            class="composer-send"
                            aria-label="Stop"
                            title="Stop"
                            on:click=move |_| if let Some(stop) = on_stop { stop.run(()) }
                        >
                            <svg width="14" height="14" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="5" width="14" height="14" rx="2" fill="currentColor"></rect></svg>
                        </button>
                    </Show>
                </div>
            </div>
        </form>
    }
}

#[component]
pub fn AgentSelect(
    agents: RwSignal<Vec<AgentSummary>>,
    agent: RwSignal<String>,
    #[prop(optional)] id: Option<&'static str>,
) -> impl IntoView {
    view! {
        <select
            id=id
            prop:value=move || agent.get()
            on:change=move |event| agent.set(event_target_value(&event))
        >
            {move || agents.get().into_iter().map(|agent| {
                let value = agent.name.clone();
                view! { <option value=value title=agent.description.clone()>{agent.name}</option> }
            }).collect_view()}
        </select>
    }
}
