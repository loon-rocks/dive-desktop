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

#[component]
pub fn QuestionForm(question: crate::shell::transcript::Question) -> impl IntoView {
    let values = RwSignal::new(
        question
            .fields
            .iter()
            .map(|field| (field.name.clone(), String::new()))
            .collect::<Vec<_>>(),
    );
    let problem = RwSignal::new(None::<String>);
    let fields = question.fields.clone();
    let id = question.id;
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        match ask::answer(&fields, &values.get_untracked()) {
            Ok(value) => {
                spawn_local(async move {
                    let _ = ipc::answer(id, Some(value)).await;
                });
            }
            Err(message) => problem.set(Some(message)),
        }
    };
    let decline = move |_: ()| {
        spawn_local(async move {
            let _ = ipc::answer(id, None).await;
        });
    };
    view! {
        <form class="question" on:submit=submit>
            <p class="question-prompt">{question.prompt.clone()}</p>
            {question
                .fields
                .into_iter()
                .map(|field| {
                    let name = field.name.clone();
                    let checkbox = field.kind == ask::FieldKind::Boolean;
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
                                    <input type="checkbox" on:change=move |event| set(event_target_checked(&event).to_string()) />
                                }
                                .into_any()
                            } else {
                                view! { <input on:input=move |event| set(event_target_value(&event)) /> }.into_any()
                            }}
                        </label>
                    }
                })
                .collect_view()}
            {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
            <div class="question-actions">
                <button type="submit" class="ds-button primary">"Answer"</button>
                <Button on_click=Callback::new(decline)>"Decline"</Button>
            </div>
        </form>
    }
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
