use super::conversation::{AgentSelect, ChatHead, Composer, Conversation};
use super::ChatState;
use crate::ds::chip::Chip;
use crate::ds::dialog::ConfirmDialog;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn ChatPage(
    state: ChatState,
    plans: crate::plans::PlansState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
    show_detail: Callback<()>,
) -> impl IntoView {
    provide_context(super::CallOpener {
        open: Callback::new(move |call: super::CallDetail| {
            state.call.set(Some(call));
            show_detail.run(());
        }),
        current: Signal::derive(move || {
            state
                .call
                .with(|call| call.as_ref().map(|call| call.id.clone()))
        }),
    });
    let title = move || {
        state
            .view
            .get()
            .map(|view| view.summary.title)
            .unwrap_or_else(|| {
                if state.seed.get().is_some() {
                    "New draft".to_string()
                } else {
                    "New chat".to_string()
                }
            })
    };
    let confirming = RwSignal::new(false);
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
            fallback=move || if state.seed.get().is_some() {
                view! { <super::start::DraftStartPage state /> }.into_any()
            } else {
                view! { <super::start::ChatStart state plans start_draft /> }.into_any()
            }
        >
        <section class="chat" aria-label="Chat">
            <ChatHead
                title=Signal::derive(title)
                route=Signal::derive(agents)
                deletable=Signal::derive(move || state.selected.get().is_some())
                on_delete=Callback::new(move |_| confirming.set(true))
            />
            <ConfirmDialog
                open=confirming
                title=Signal::derive(move || format!("Delete \u{201c}{}\u{201d}?", title()))
                detail=Signal::derive(move || if state.network().is_some() {
                    "This deletes the thread and its draft network. Anything you saved stays saved.".to_string()
                } else {
                    "This deletes the thread and its messages.".to_string()
                })
                confirm="Delete"
                on_confirm=Callback::new(delete)
            />
            <Conversation
                follow
                view=state.view
                pending=state.pending
                live=state.live
                author=Signal::derive(move || state.view.get().map(|view| view.summary.active).unwrap_or_else(|| state.starting_agent()))
                error=state.error
            >
                {move || state.notes.get().into_iter().map(|note| view! { <p class="msg-meta">{note}</p> }).collect_view()}
            </Conversation>
            <ChatComposer state />
        </section>
        </Show>
    }
}

#[component]
fn ChatComposer(state: ChatState) -> impl IntoView {
    let agent = move || {
        state
            .view
            .get()
            .map(|view| view.summary.active)
            .unwrap_or_else(|| {
                if state.seed.get().is_some() {
                    "network_drafter".to_string()
                } else {
                    state.agent.get()
                }
            })
    };
    let drafting = move || state.seed.get().is_some() || state.network().is_some();
    let placeholder = move || {
        if state
            .network()
            .is_some_and(|network| network.network.testing.is_some())
        {
            "Wait for the test to finish".to_string()
        } else if state.selected.get().is_some() {
            format!("Reply to {}", agent())
        } else {
            format!("Message {}", agent())
        }
    };
    view! {
        <Composer
            draft=state.draft
            placeholder=Signal::derive(placeholder)
            send=Callback::new(move |_| state.send())
            running=state.sending
            on_stop=Callback::new(move |_| state.stop())
            input_id="composer"
        >
            <Show
                when=move || state.selected.get().is_none() && !drafting()
                fallback=move || view! {
                    <span>"Talking to"</span>
                    <Chip kind=Kind::Agent name=agent() />
                }
            >
                <label for="composer-agent">"Agent"</label>
                <AgentSelect agents=state.agents agent=state.agent id="composer-agent" />
            </Show>
        </Composer>
    }
}
