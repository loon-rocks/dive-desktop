use super::conversation::{ChatHead, ComposerField, Conversation};
use super::ChatState;
use crate::ds::button::{Button, Variant};
use crate::ds::dialog::ConfirmDialog;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn ChatPage(state: ChatState, show_detail: Callback<()>) -> impl IntoView {
    provide_context(state);
    provide_context(crate::shell::activity::TestApprovals(Callback::new(
        move |_| state.approve_tests(),
    )));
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
            .unwrap_or_else(|| match state.seed.get() {
                Some(start) if start.is_edit() => {
                    super::edit_title(&start, state.evidence().as_ref())
                }
                Some(_) => "New draft".to_string(),
                None => "New chat".to_string(),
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
                if ipc::delete_session(&id).await.is_ok() {
                    state.new_chat();
                    state.refresh_sessions();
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
        state.lost.track();
    });
    Effect::new(move |_| {
        state.selected.track();
        follow.pin();
    });
    view! {
        <Show
            when=move || !super::start::chat_blank(state)
            fallback=move || if state.seed.get().is_some_and(|start| start.is_edit()) {
                view! { <super::start::DraftStartPage state /> }.into_any()
            } else {
                view! { <super::start::ChatStart state /> }.into_any()
            }
        >
        <section class="chat" aria-label="Chat">
            <ChatHead
                title=Signal::derive(title)
                route=Signal::derive(agents)
                deletable=Signal::derive(move || state.selected.get().is_some() && !matches!(state.composer_lock(), Some(super::ComposerLock::Live(_))))
                on_delete=Callback::new(move |_| confirming.set(true))
                source=Signal::derive(move || state.source())
                open_source=Callback::new(move |id: String| state.open(id))
            />
            <ConfirmDialog
                open=confirming
                title=Signal::derive(move || format!("Delete \u{201c}{}\u{201d}?", title()))
                detail=Signal::derive(move || if state.editing() {
                    "This deletes the session and any edits you haven't saved. Anything you saved stays saved.".to_string()
                } else if state.network().is_some() {
                    "This deletes the session and its draft network. Anything you saved stays saved.".to_string()
                } else {
                    "This deletes the session and its messages.".to_string()
                })
                confirm="Delete"
                on_confirm=Callback::new(delete)
            />
            <Conversation
                follow
                view=state.view
                pending=state.pending
                pending_images=state.pending_images
                live=state.live
                author=Signal::derive(move || state.view.get().map(|view| view.summary.active).unwrap_or_else(|| state.starting_agent()))
                error=state.error
            >
                {move || state.notes.get().into_iter().map(|note| view! { <p class="msg-meta">{note}</p> }).collect_view()}
                {move || state.lost.get().map(|lost| view! {
                    <p class="run-error">
                        {lost.message()}" "
                        <button type="button" class="link-button" on:click=move |_| state.retry()>"Retry"</button>
                    </p>
                })}
            </Conversation>
            <SecretsStrip state />
            <div class="gate-slot"><super::edit::GateStrip state /></div>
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
                    state.starting_agent()
                } else {
                    state.agent.get()
                }
            })
    };
    let placeholder = move || {
        if let Some(lock) = state.composer_lock() {
            match lock {
                super::ComposerLock::Unknown(agent) => format!("Install {agent} to reply"),
                super::ComposerLock::Live(_) => "Waiting for the turn to finish".to_string(),
            }
        } else if state
            .network()
            .is_some_and(|network| network.network.testing.is_some())
        {
            "Wait for the test to finish".to_string()
        } else if state.editing()
            && state
                .network()
                .is_some_and(|attached| attached.network.changed() > 0)
        {
            "Feedback on the edits".to_string()
        } else if state.editing()
            && state
                .network()
                .is_some_and(|attached| attached.network.restate.is_some())
        {
            "Feedback, or say build".to_string()
        } else if state.editing() {
            "Feedback, or say go".to_string()
        } else if state.selected.get().is_some() {
            format!("Reply to {}", agent())
        } else {
            format!("Message {}", agent())
        }
    };
    view! {
        <ComposerField
            state
            placeholder=Signal::derive(placeholder)
            input_id="composer"
            stoppable=true
        />
    }
}

#[component]
fn SecretsStrip(state: ChatState) -> impl IntoView {
    let secrets = use_context::<crate::settings::secrets::SecretsState>();
    let waiting = move || {
        state
            .network()
            .map(|attached| attached.network)
            .filter(|network| network.waiting_on_secrets && !network.test_secrets.is_empty())
            .map(|network| network.test_secrets)
    };
    view! {
        {move || waiting().map(|needed| {
            let missing = needed.iter().filter(|secret| !secret.set).count();
            let ready = missing == 0;
            let busy = state.sending.get();
            view! {
                <section class="secrets-strip" aria-label="Secrets the tests need">
                    <header class="secrets-strip-head">
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="15" r="4"></circle><path d="M11 12l9-9M17 6l3 3M15 8l2 2"></path></svg>
                        {if ready {
                            "Every secret the tests need is set".to_string()
                        } else {
                            format!("Tests are waiting on {missing} of {} secrets", needed.len())
                        }}
                    </header>
                    <ul class="secrets-strip-rows">
                        {needed.into_iter().map(|secret| {
                            let name = secret.name.clone();
                            let tools = secret.tools.join(", ");
                            let why = format!("{tools} needs it to run its test");
                            view! {
                                <li class="secrets-strip-row">
                                    <span class="secrets-strip-name">
                                        <span class="mono"><b>{secret.name.clone()}</b>" "<span class="muted">{format!("for {tools}")}</span></span>
                                        {secret.description.clone().map(|text| view! { <div class="secrets-strip-about">{super::turn::markdown_view(&text)}</div> })}
                                    </span>
                                    {if secret.set {
                                        view! { <span class="secrets-strip-set">"set"</span> }.into_any()
                                    } else {
                                        view! {
                                            <Button on_click=Callback::new(move |_| {
                                                if let Some(secrets) = secrets {
                                                    secrets.set(name.clone(), Some(why.clone()), false, loon_dive_ipc::SecretScope::Project);
                                                }
                                            })>"Set"</Button>
                                        }
                                        .into_any()
                                    }}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                    <footer class="secrets-strip-actions">
                        <Button
                            variant=Variant::Ghost
                            disabled=busy
                            on_click=Callback::new(move |_| state.send_text("Skip testing for now. Offer to save the build untested.".to_string()))
                        >
                            "Skip testing"
                        </Button>
                        <Button
                            variant=Variant::Primary
                            disabled=busy || !ready
                            on_click=Callback::new(move |_| state.send_text("The secrets are set. Run the test again.".to_string()))
                        >
                            "Run tests"
                        </Button>
                    </footer>
                </section>
            }
        })}
    }
}
