use super::{ago, ChatState};
use crate::ds::button::{Button, Variant};
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{RunIdentity, SessionQuery, SessionSummary};

const MORE_WITHIN_PX: i32 = 240;

pub fn row_meta(session: &SessionSummary, me: &RunIdentity, now: f64) -> String {
    let route = if is_draft(&session.owner) {
        format!("draft \u{b7} {}", session.active)
    } else {
        super::route(&session.owner, &session.active)
    };
    session
        .running
        .then(|| "live".to_string())
        .into_iter()
        .chain(session.other_user(me).map(str::to_string))
        .chain(session.other_origin(me))
        .chain([route, ago(now, session.updated_at)])
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

#[component]
pub fn SessionList(
    state: ChatState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    let now = js_sys::Date::now();
    let filtering = state.filtering;
    let near_end = move |event: leptos::ev::Event| {
        let list = event_target::<web_sys::HtmlElement>(&event);
        if list.scroll_top() + list.client_height() + MORE_WITHIN_PX >= list.scroll_height() {
            state.load_more();
        }
    };
    view! {
        <div class="sessions">
            <div class="sessions-head">
                <span>"Sessions"</span>
                <Show when=move || state.shared.get()>
                    {move || {
                        let on = state.query.with(SessionQuery::filters_on);
                        let label = if on == 0 { "Filters".to_string() } else { format!("Filters, {on} on") };
                        view! {
                            <button
                                type="button"
                                class="icon-button sessions-filter"
                                class:on={on > 0}
                                aria-label=label.clone()
                                title=label
                                aria-haspopup="dialog"
                                on:click=move |_| filtering.set(true)
                            >
                                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 5h18l-7 8v6l-4 2v-8z"></path></svg>
                                {(on > 0).then(|| view! { <span class="sessions-filter-count">{on}</span> })}
                            </button>
                        }
                    }}
                </Show>
            </div>
            {move || state.shared.get().then(|| state.query.with(SessionQuery::describe)).flatten().map(|line| view! {
                <p class="sessions-scope">{line}</p>
            })}
            <div class="sessions-list" on:scroll=near_end>
                {move || {
                    let sessions = state.sessions.get();
                    if sessions.is_empty() {
                        let empty = if state.query.with(|query| query.filters_on() > 0) { "No sessions match." } else { "No sessions yet." };
                        return view! { <p class="sessions-empty">{empty}</p> }.into_any();
                    }
                    let me = state.me.get();
                    sessions
                        .into_iter()
                        .map(|session| {
                            let id = session.id.clone();
                            let draft = is_draft(&session.owner);
                            let selected = {
                                let id = id.clone();
                                move || state.selected.get().as_deref() == Some(id.as_str())
                            };
                            view! {
                                <button
                                    type="button"
                                    class="session-row"
                                    class:selected=selected
                                    title=session.title.clone()
                                    on:click=move |_| {
                                        if draft {
                                            state.selected.set(Some(id.clone()));
                                            start_draft.run(loon_dive_ipc::DraftStart { kind: None, name: None, session: Some(id.clone()), ..Default::default() });
                                        } else {
                                            state.open(id.clone());
                                        }
                                    }
                                >
                                    <span class="session-title">{session.title.clone()}</span>
                                    <span class="session-meta">{row_meta(&session, &me, now)}</span>
                                </button>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
                <Show when=move || state.more.get() && !state.sessions.with(Vec::is_empty)>
                    <p class="sessions-empty">{move || if state.loading.get() { "Loading\u{2026}" } else { "Scroll for more" }}</p>
                </Show>
            </div>
            <FilterDialog state open=filtering />
        </div>
    }
}

#[component]
fn FilterDialog(state: ChatState, open: RwSignal<bool>) -> impl IntoView {
    let draft = RwSignal::new(SessionQuery::default());
    let origins = state.origins;
    Effect::new(move |_| {
        if !open.get() {
            return;
        }
        draft.set(state.query.get_untracked());
        spawn_local(async move {
            if let Ok(found) = ipc::session_origins().await {
                origins.update(|known| super::merge_origins(known, found));
            }
        });
    });
    let close = move || open.set(false);
    let apply = move |_| {
        close();
        state.filter(draft.get_untracked());
    };
    let choices = move || {
        let mut shown = origins.get();
        if let Some(chosen) = draft.with(|d| d.origin.clone()) {
            if !shown.contains(&chosen) {
                shown.push(chosen);
            }
        }
        shown
    };
    view! {
        <Show when=move || open.get()>
            <div class="ds-scrim" on:click=move |_| close()>
                <div
                    class="ds-dialog sessions-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-labelledby="sessions-filter-title"
                    on:click=|event| event.stop_propagation()
                    on:keydown=move |event| if event.key() == "Escape" { close() }
                >
                    <h2 id="sessions-filter-title">"Filter sessions"</h2>
                    <div class="sessions-dialog-row">
                        <span class="pm-field-label">"Started by"</span>
                        <div class="segmented" role="radiogroup" aria-label="Started by">
                            {[(false, "Me"), (true, "Everyone")].into_iter().map(|(everyone, label)| view! {
                                <button
                                    type="button"
                                    role="radio"
                                    aria-checked=move || (draft.with(|d| d.everyone) == everyone).to_string()
                                    on:click=move |_| draft.update(|d| d.everyone = everyone)
                                >
                                    {label}
                                </button>
                            }).collect_view()}
                        </div>
                    </div>
                    <fieldset class="sessions-dialog-from">
                        <legend class="pm-field-label">"From"</legend>
                        <label>
                            <input type="radio" name="sessions-from" prop:checked=move || draft.with(|d| d.origin.is_none()) on:change=move |_| draft.update(|d| d.origin = None) />
                            "Anywhere"
                        </label>
                        {move || choices().into_iter().map(|origin| {
                            let label = origin.label();
                            let picked = origin.clone();
                            let checked = move || draft.with(|d| d.origin.as_ref() == Some(&origin));
                            view! {
                                <label>
                                    <input type="radio" name="sessions-from" prop:checked=checked on:change=move |_| draft.update(|d| d.origin = Some(picked.clone())) />
                                    {label}
                                </label>
                            }
                        }).collect_view()}
                    </fieldset>
                    <div class="ds-dialog-actions">
                        <Button variant=Variant::Ghost on_click=Callback::new(move |_| draft.set(SessionQuery::default()))>"Clear all"</Button>
                        <span class="sessions-dialog-gap"></span>
                        <Button variant=Variant::Ghost on_click=Callback::new(move |_| close())>"Cancel"</Button>
                        <Button variant=Variant::Primary on_click=Callback::new(apply)>"Show sessions"</Button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

pub fn is_draft(owner: &str) -> bool {
    loon_dive_ipc::WORKBENCH_AGENTS.contains(&owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workbench_sessions_open_as_drafts() {
        assert!(is_draft("network_drafter"));
        assert!(is_draft("front_desk"));
        assert!(!is_draft("chat"));
        assert!(!is_draft("triage"));
    }

    #[test]
    fn a_row_shows_who_and_where_only_when_it_is_not_mine() {
        let me = RunIdentity {
            user: "ada@example.com".into(),
            tenant: "acme".into(),
            deployment: "desktop".into(),
            environment: "local".into(),
        };
        let now = 1_000_000_000_000.0;
        let mine = SessionSummary {
            owner: "chat".into(),
            active: "chat".into(),
            user: me.user.clone(),
            deployment: "desktop".into(),
            environment: "local".into(),
            updated_at: now as i64,
            ..SessionSummary::default()
        };
        assert_eq!(row_meta(&mine, &me, now), "chat \u{b7} now");
        let theirs = SessionSummary {
            owner: "support".into(),
            active: "billing".into(),
            user: "bo@example.com".into(),
            deployment: "api".into(),
            environment: "production".into(),
            running: true,
            ..mine
        };
        assert_eq!(
            row_meta(&theirs, &me, now),
            "live \u{b7} bo@example.com \u{b7} api \u{b7} production \u{b7} support \u{2192} billing \u{b7} now"
        );
    }
}
