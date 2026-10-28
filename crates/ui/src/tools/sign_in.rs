use super::ToolsState;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use leptos::prelude::*;
use loon_dive_ipc::{McpServerInfo, McpSignIn, NeedsSignIn, SignInScope};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Waiting(Option<String>),
    Failed(String),
    Needed(NeedsSignIn),
    NeedsApp(String),
}

pub fn stage(state: ToolsState, server: &str) -> Option<Stage> {
    if let Some(signing) = state.signing_in.get().filter(|s| s.server == server) {
        return Some(Stage::Waiting(signing.address));
    }
    if let Some(problem) = state.sign_in_failures.get().get(server).cloned() {
        return Some(Stage::Failed(problem));
    }
    if let Some(callback) = state.apps_needed.get().get(server).cloned() {
        return Some(Stage::NeedsApp(callback));
    }
    state
        .connections
        .get()
        .get(server)
        .and_then(|connection| connection.needs_sign_in)
        .map(Stage::Needed)
}

pub fn headline(stage: &Stage) -> &'static str {
    match stage {
        Stage::Waiting(_) => "Waiting for browser",
        Stage::Failed(_) => "Sign-in failed",
        Stage::Needed(NeedsSignIn::First) => "Needs sign-in",
        Stage::Needed(NeedsSignIn::Expired) => "Sign-in expired",
        Stage::NeedsApp(_) => "Needs an OAuth app",
    }
}

pub fn header(stage: Stage) -> AnyView {
    match stage {
        Stage::Waiting(_) => {
            view! { <StatusLabel status=Status::Running text=headline(&stage) /> }.into_any()
        }
        Stage::Failed(_) => view! {
            <span class="server-live failed"><span class="server-dot failed" aria-hidden="true"></span>{headline(&stage)}</span>
        }
        .into_any(),
        Stage::Needed(_) | Stage::NeedsApp(_) => view! {
            <span class="server-live sign-in"><span class="server-dot sign-in" aria-hidden="true"></span>{headline(&stage)}</span>
        }
        .into_any(),
    }
}

fn default_scope_line(server: &McpServerInfo) -> &'static str {
    if server.everywhere {
        "Signs in for all projects"
    } else {
        "Signs in for this project"
    }
}

fn copy(text: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(text);
    }
}

#[component]
pub fn SignInCard(state: ToolsState, server: McpServerInfo, stage: Stage) -> impl IntoView {
    let name = server.name.clone();
    let project_only = state.catalog.get_untracked().in_project && server.everywhere;
    let sign_in = {
        let name = name.clone();
        move |scope: Option<SignInScope>| state.sign_in(name.clone(), scope)
    };
    let title = headline(&stage);
    match stage {
        Stage::Waiting(address) => {
            let cancel = {
                let name = name.clone();
                move |_| state.cancel_sign_in(name.clone())
            };
            view! {
                <div class="server-card waiting">
                    <span class="server-card-head"><StatusLabel status=Status::Running text="" /><b>"Finish signing in in your browser"</b></span>
                    <span>{format!("Your browser opened {name}'s sign-in page. Approve access there and you'll come back here.")}</span>
                    {address.map(|address| {
                        let copied = address.clone();
                        view! {
                            <span class="sign-in-link">
                                <code title=address.clone()>{address.clone()}</code>
                                <button type="button" class="ds-button secondary small" on:click=move |_| copy(&copied)>"Copy link"</button>
                            </span>
                        }
                    })}
                    <span class="sign-in-actions">
                        <button type="button" class="ds-button secondary" on:click=cancel>"Cancel"</button>
                        <span class="sign-in-hint">"Stops waiting after 5 minutes."</span>
                    </span>
                </div>
            }
            .into_any()
        }
        Stage::Failed(problem) => {
            let again = sign_in.clone();
            view! {
                <div class="server-card failed">
                    <span class="server-card-head"><span class="server-cross" aria-hidden="true">"\u{d7}"</span><b>{title}</b></span>
                    <span class="server-error">{problem}</span>
                    <span class="sign-in-actions">
                        <button type="button" class="ds-button primary" on:click=move |_| again(None)>"Try again"</button>
                    </span>
                </div>
            }
            .into_any()
        }
        Stage::NeedsApp(callback) => {
            let client_id = RwSignal::new(String::new());
            let client_secret = RwSignal::new(String::new());
            let copied = callback.clone();
            let save = {
                let name = name.clone();
                move |_| {
                    state.save_app(
                        name.clone(),
                        client_id.get_untracked(),
                        client_secret.get_untracked(),
                    )
                }
            };
            view! {
                <div class="server-card needs-sign-in">
                    <span class="server-card-head"><span class="server-dot sign-in" aria-hidden="true"></span><b>{title}</b></span>
                    <span>{format!("{name}'s sign-in doesn't let apps register themselves. Create an OAuth app in its developer settings with this callback URL, then paste its details here.")}</span>
                    <span class="sign-in-link">
                        <code>{callback}</code>
                        <button type="button" class="ds-button secondary small" on:click=move |_| copy(&copied)>"Copy"</button>
                    </span>
                    <label class="sign-in-field">
                        <span>"Client ID"</span>
                        <input
                            id="sign-in-client-id"
                            type="text"
                            autocomplete="off"
                            spellcheck="false"
                            prop:value=move || client_id.get()
                            on:input=move |event| client_id.set(event_target_value(&event))
                        />
                    </label>
                    <label class="sign-in-field">
                        <span>"Client secret"</span>
                        <input
                            id="sign-in-client-secret"
                            type="password"
                            autocomplete="off"
                            prop:value=move || client_secret.get()
                            on:input=move |event| client_secret.set(event_target_value(&event))
                        />
                        <small>"Saved as a secret, not in the server's config file."</small>
                    </label>
                    <span class="sign-in-actions">
                        <button
                            type="button"
                            class="ds-button primary"
                            disabled=move || client_id.get().trim().is_empty()
                            on:click=save
                        >"Save and sign in"</button>
                    </span>
                </div>
            }
            .into_any()
        }
        Stage::Needed(needed) => {
            let expired = needed == NeedsSignIn::Expired;
            let first = sign_in.clone();
            let here = sign_in.clone();
            let scope_line = match (expired, server.sign_in.as_ref()) {
                (true, Some(current)) => scope_label(current.scope),
                _ => default_scope_line(&server),
            };
            view! {
                <div class="server-card needs-sign-in">
                    <span class="server-card-head"><span class="server-dot sign-in" aria-hidden="true"></span><b>{title}</b></span>
                    <span>{if expired {
                        format!("{name} no longer accepts the saved sign-in. It may have been revoked, or unused for too long.")
                    } else {
                        format!("{name} asks you to sign in before agents and plans can use its tools. You'll approve access in your browser.")
                    }}</span>
                    <span class="sign-in-scope">{scope_line}</span>
                    <span class="sign-in-actions">
                        <button type="button" class="ds-button primary" on:click=move |_| first(None)>{if expired { "Sign in again" } else { "Sign in with browser" }}</button>
                        {(project_only && !expired).then(|| view! {
                            <button type="button" class="link-button" on:click=move |_| here(Some(SignInScope::Project))>"Sign in for this project only"</button>
                        })}
                    </span>
                </div>
            }
            .into_any()
        }
    }
}

fn scope_label(scope: SignInScope) -> &'static str {
    match scope {
        SignInScope::Project => "This project",
        SignInScope::Global => "Global",
    }
}

pub fn signed_in_on(seconds: u64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(seconds as f64 * 1000.0));
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{} {}, {:02}:{:02}",
        MONTHS[date.get_month() as usize % 12],
        date.get_date(),
        date.get_hours(),
        date.get_minutes()
    )
}

#[component]
pub fn SignInSection(
    state: ToolsState,
    server: McpServerInfo,
    sign_in: McpSignIn,
) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let in_project = state.catalog.get_untracked().in_project;
    let name = server.name.clone();
    let everywhere = server.everywhere;
    let here = {
        let name = name.clone();
        move |_| state.sign_in(name.clone(), Some(SignInScope::Project))
    };
    let drop_project = {
        let name = name.clone();
        move |_| state.sign_out(name.clone(), SignInScope::Project)
    };
    let drop_global = {
        let name = name.clone();
        move |_| {
            confirming.set(false);
            state.sign_out(name.clone(), SignInScope::Global)
        }
    };
    let access = if sign_in.access.is_empty() {
        None
    } else {
        Some(sign_in.access.join(" "))
    };
    view! {
        <section class="overview-section">
            <h2 class="page-section">"Sign-in"</h2>
            <div class="server-card">
                <span class="server-card-head"><b>"Signed in"</b><span class="sign-in-scope">{scope_label(sign_in.scope)}</span></span>
                {(sign_in.scope == SignInScope::Project && everywhere).then(|| view! {
                    <span>"Used in this project instead of the global sign-in."</span>
                })}
                <dl class="sign-in-facts">
                    <dt>"Since"</dt><dd>{signed_in_on(sign_in.signed_in_at)}</dd>
                    {access.map(|access| view! { <dt>"Access"</dt><dd><code>{access}</code></dd> })}
                    {(sign_in.scope == SignInScope::Global).then(|| view! {
                        <dt>"Shared with"</dt><dd>"Every project without its own sign-in"</dd>
                    })}
                </dl>
                {move || if confirming.get() {
                    let drop_global = drop_global.clone();
                    view! {
                        <div class="sign-in-confirm">
                            <span>{format!("Sign out of {name} everywhere? Every project without its own sign-in will need to sign in again, and so will the dive CLI.")}</span>
                            <span class="sign-in-actions">
                                <button type="button" class="ds-button secondary danger" on:click=drop_global>"Sign out everywhere"</button>
                                <button type="button" class="ds-button secondary" on:click=move |_| confirming.set(false)>"Cancel"</button>
                            </span>
                        </div>
                    }
                    .into_any()
                } else if sign_in.scope == SignInScope::Global {
                    let here = here.clone();
                    view! {
                        <span class="sign-in-actions">
                            {(in_project && everywhere).then(|| view! {
                                <button type="button" class="ds-button secondary" on:click=here>"Sign in for this project"</button>
                            })}
                            <button type="button" class="ds-button secondary danger" on:click=move |_| confirming.set(true)>"Sign out everywhere"</button>
                        </span>
                    }
                    .into_any()
                } else {
                    let drop_project = drop_project.clone();
                    view! {
                        <span class="sign-in-actions">
                            <button type="button" class=if everywhere { "ds-button secondary" } else { "ds-button secondary danger" } on:click=drop_project>{if everywhere { "Use global sign-in" } else { "Sign out" }}</button>
                        </span>
                    }
                    .into_any()
                }}
            </div>
        </section>
    }
}
