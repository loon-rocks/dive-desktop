use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::ask;
use crate::shell::transcript::{Line, ToolState, Transcript};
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
pub fn ActivityPanel() -> impl IntoView {
    let transcript = RwSignal::new(Transcript::default());
    let message = RwSignal::new(String::from("Say hello in five words."));
    let running = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let run = move |_| {
        if running.get_untracked() {
            return;
        }
        running.set(true);
        error.set(None);
        transcript.set(Transcript::default());
        let text = message.get_untracked();
        spawn_local(async move {
            let result =
                ipc::smoke_run(&text, move |event| transcript.update(|t| t.apply(event))).await;
            match result {
                Err(problem) if problem == "cancelled" => transcript.update(|t| {
                    t.lines.push(Line::Note("Stopped.".to_string()));
                }),
                Err(problem) => error.set(Some(problem)),
                Ok(()) => {}
            }
            running.set(false);
        });
    };
    let stop = move || {
        if let Some(id) = transcript.get_untracked().run_id {
            spawn_local(async move {
                let _ = ipc::stop_run(id).await;
            });
        }
    };
    view! {
        <section class="activity-panel" aria-label="Activity">
            <h2>"Activity"</h2>
            {cfg!(debug_assertions).then(|| view! {
                <form class="smoke" on:submit=move |event| { event.prevent_default(); run(()); }>
                    <label for="smoke-message">"Smoke run (dev builds)"</label>
                    <div class="smoke-row">
                        <input
                            id="smoke-message"
                            prop:value=move || message.get()
                            on:input=move |event| message.set(event_target_value(&event))
                        />
                        <Show
                            when=move || running.get()
                            fallback=move || view! {
                                <Button variant=Variant::Primary on_click=Callback::new(move |_| run(()))>"Run"</Button>
                            }
                        >
                            <Button on_click=Callback::new(move |_| stop())>"Stop"</Button>
                        </Show>
                    </div>
                </form>
            })}
            <div class="transcript">
                {move || transcript.get().lines.into_iter().map(render_line).collect_view()}
            </div>
            {move || transcript.get().question.map(|question| view! { <QuestionForm question /> })}
            {move || error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
        </section>
    }
}

fn render_line(line: Line) -> impl IntoView {
    match line {
        Line::Text(text) => view! { <p class="line-text">{text}</p> }.into_any(),
        Line::Tool { name, state } => {
            let status = match state {
                ToolState::Running => Status::Running,
                ToolState::Done => Status::Done,
                ToolState::Failed => Status::Failed,
            };
            view! {
                <p class="line-tool">
                    <Chip kind=Kind::Tool name />
                    <StatusLabel status />
                </p>
            }
            .into_any()
        }
        Line::Note(text) => view! { <p class="line-note">{text}</p> }.into_any(),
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
