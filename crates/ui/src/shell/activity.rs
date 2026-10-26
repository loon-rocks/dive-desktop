use crate::ds::button::Button;
use crate::ipc;
use crate::shell::ask;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{ActivityItem, RunState};

pub fn label(items: &[ActivityItem]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    if items
        .iter()
        .any(|item| item.state == RunState::WaitingOnUser)
    {
        return Some("Waiting on you".to_string());
    }
    Some(match items.len() {
        1 => "1 running".to_string(),
        n => format!("{n} running"),
    })
}

#[component]
pub fn ActivityIndicator(items: RwSignal<Vec<ActivityItem>>) -> impl IntoView {
    let waiting = move || {
        items
            .get()
            .iter()
            .any(|item| item.state == RunState::WaitingOnUser)
    };
    view! {
        {move || label(&items.get()).map(|text| view! {
            <div class="activity" class:waiting=waiting role="status">
                <span class="activity-dot"></span>
                {text}
            </div>
        })}
    }
}

#[derive(Clone, Copy)]
pub struct TestApprovals(pub Callback<()>);

#[derive(Clone, Copy)]
pub struct Answered(pub RwSignal<Vec<(u64, String)>>);

#[component]
pub fn QuestionForm(question: crate::shell::transcript::Question) -> impl IntoView {
    let approval = ask::is_approval(&question.fields);
    let attach = approval
        .then(|| crate::chats::edit::attach_request(&question.step, &question.prompt))
        .flatten();
    let approve_all = use_context::<TestApprovals>()
        .filter(|_| ask::is_test_approval(&question.step, &question.fields));
    let id = question.id;
    let shared = use_context::<Answered>().unwrap_or_else(|| Answered(RwSignal::new(Vec::new())));
    let values = RwSignal::new(ask::prefilled(&question.fields, question.default.as_ref()));
    let problem = RwSignal::new(None::<String>);
    let answered = move || {
        shared.0.with(|done| {
            done.iter()
                .find(|(seen, _)| *seen == id)
                .map(|(_, note)| note.clone())
        })
    };
    let fields = question.fields.clone();
    let default = question.default.clone();
    let send = move |value: Option<serde_json::Value>, note: &str| {
        let note = note.to_string();
        shared.0.update(|done| done.push((id, note)));
        spawn_local(async move {
            let _ = ipc::answer(id, value).await;
        });
    };
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if approval {
            send(Some(ask::approval(&fields, default.as_ref())), "Approved");
            return;
        }
        match ask::answer(&fields, &values.get_untracked()) {
            Ok(value) => send(Some(value), "Answered"),
            Err(message) => problem.set(Some(message)),
        }
    };
    let decline = move |_: ()| send(None, "Declined");
    if let Some(loon_dive_ipc::AskDetail::TestRun(detail)) = question.detail.clone() {
        let fields = question.fields.clone();
        let default = question.default.clone();
        let run = Callback::new({
            let fields = fields.clone();
            let default = default.clone();
            move |_: ()| send(Some(ask::approval(&fields, default.as_ref())), "Approved")
        });
        let run_all = approve_all.map(|TestApprovals(enable)| {
            Callback::new(move |_: ()| {
                enable.run(());
                send(
                    Some(ask::approval(&fields, default.as_ref())),
                    "Approved, with every later test in this chat",
                );
            })
        });
        return view! {
            <Show
                when=move || answered().is_none()
                fallback=move || view! { <p class="msg-meta">{move || answered().unwrap_or_default()}</p> }
            >
                <crate::shell::test_run::TestRunCard detail=(*detail).clone() run run_all decline=Callback::new(decline) />
            </Show>
        }
        .into_any();
    }
    if let Some(request) = attach {
        let fields = question.fields.clone();
        let default = question.default.clone();
        let kind = crate::chats::network::kind_of(request.item.kind);
        let pack = crate::chats::edit::pack_of(&request.item.name).map(str::to_string);
        let attached = format!(
            "Attached the {} {}",
            request.item.kind.label(),
            request.item.name
        );
        let declined = format!("Declined attaching {}", request.item.name);
        return view! {
            <Show
                when=move || answered().is_none()
                fallback=move || view! { <p class="msg-meta">{move || answered().unwrap_or_default()}</p> }
            >
                <form class="question attach" on:submit={
                    let fields = fields.clone();
                    let default = default.clone();
                    let attached = attached.clone();
                    move |event: leptos::ev::SubmitEvent| {
                        event.prevent_default();
                        send(Some(ask::approval(&fields, default.as_ref())), &attached);
                    }
                }>
                    <div class="attach-head">
                        <b class="question-prompt">"Attach another item?"</b>
                        <span class="ds-spacer"></span>
                        <crate::ds::icons::TypeIcon kind size=13 />
                        <span class="mono">{request.item.name.clone()}</span>
                        {pack.clone().map(|pack| view! { <crate::ds::tag::Tag text=format!("{pack} pack") /> })}
                    </div>
                    {(!request.reason.is_empty()).then(|| view! { <div class="attach-reason">{crate::chats::turn::markdown_view(&request.reason)}</div> })}
                    <div class="question-actions end">
                        <Button on_click=Callback::new({
                            let declined = declined.clone();
                            move |_| send(None, &declined)
                        })>"Decline"</Button>
                        <button type="submit" class="ds-button primary">"Attach"</button>
                    </div>
                </form>
            </Show>
        }
        .into_any();
    }
    let all_fields = question.fields.clone();
    let all_default = question.default.clone();
    let approve_every = move |_: ()| {
        if let Some(TestApprovals(enable)) = approve_all {
            enable.run(());
        }
        send(
            Some(ask::approval(&all_fields, all_default.as_ref())),
            "Approved, with every later test in this chat",
        );
    };
    view! {
        <Show
            when=move || answered().is_none()
            fallback=move || view! { <p class="msg-meta">{move || answered().unwrap_or_default()}</p> }
        >
            <form class="question" on:submit=submit.clone()>
                <p class="question-prompt">{question.prompt.clone()}</p>
                {(!approval).then(|| question
                    .fields
                    .clone()
                    .into_iter()
                    .map(|field| {
                        let name = field.name.clone();
                        let checkbox = field.kind == ask::FieldKind::Boolean;
                        let initial = values
                            .get_untracked()
                            .into_iter()
                            .find(|(n, _)| *n == name)
                            .map(|(_, text)| text)
                            .unwrap_or_default();
                        let set = move |text: String| {
                            values.update(|values| {
                                if let Some(entry) = values.iter_mut().find(|(n, _)| *n == name) {
                                    entry.1 = text;
                                }
                            })
                        };
                        view! {
                            <label class="question-field">
                                <span>{field.title.clone()}</span>
                                {if checkbox {
                                    view! {
                                        <input type="checkbox" prop:checked=initial == "true" on:change=move |event| set(event_target_checked(&event).to_string()) />
                                    }
                                    .into_any()
                                } else {
                                    view! { <input prop:value=initial on:input=move |event| set(event_target_value(&event)) /> }.into_any()
                                }}
                            </label>
                        }
                    })
                    .collect_view())}
                {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
                <div class="question-actions">
                    <button type="submit" class="ds-button primary">{if approval { "Approve" } else { "Answer" }}</button>
                    {approve_all.map(|_| view! {
                        <Button on_click=Callback::new(approve_every.clone())>"Approve all tests"</Button>
                    })}
                    <Button on_click=Callback::new(decline)>"Decline"</Button>
                </div>
            </form>
        </Show>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, state: RunState) -> ActivityItem {
        ActivityItem {
            id,
            label: "run".to_string(),
            state,
        }
    }

    #[test]
    fn the_indicator_counts_runs_and_waiting_wins() {
        assert_eq!(label(&[]), None);
        assert_eq!(label(&[item(1, RunState::Running)]).unwrap(), "1 running");
        assert_eq!(
            label(&[item(1, RunState::Running), item(2, RunState::Running)]).unwrap(),
            "2 running"
        );
        assert_eq!(
            label(&[item(1, RunState::Running), item(2, RunState::WaitingOnUser)]).unwrap(),
            "Waiting on you"
        );
    }
}
