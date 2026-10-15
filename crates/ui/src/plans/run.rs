use crate::ds::button::{Button, Variant};
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ipc;
use crate::shell::ask;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{PlanRunResult, PlanView, RunEvent};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct StepLine {
    pub path: String,
    pub tool: String,
    pub done: Option<(bool, u64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub id: u64,
    pub prompt: String,
    pub schema: Value,
}

#[derive(Clone, Copy)]
pub struct PlanRun {
    pub open: RwSignal<bool>,
    pub plan: RwSignal<String>,
    pub busy: RwSignal<bool>,
    pub run_id: RwSignal<Option<u64>>,
    pub steps: RwSignal<Vec<StepLine>>,
    pub result: RwSignal<Option<PlanRunResult>>,
    pub error: RwSignal<Option<String>>,
    pub ask: RwSignal<Option<Pending>>,
}

impl PlanRun {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            plan: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
            run_id: RwSignal::new(None),
            steps: RwSignal::new(Vec::new()),
            result: RwSignal::new(None),
            error: RwSignal::new(None),
            ask: RwSignal::new(None),
        }
    }

    fn reset(self, plan: &str) {
        self.plan.set(plan.to_string());
        self.run_id.set(None);
        self.steps.set(Vec::new());
        self.result.set(None);
        self.error.set(None);
        self.ask.set(None);
    }

    pub fn record(self, event: RunEvent) {
        match event {
            RunEvent::Accepted { run_id } => self.run_id.set(Some(run_id)),
            RunEvent::StepStarted {
                path,
                tool,
                call_stack,
                ..
            } if top_level(&path, &call_stack) => self.steps.update(|steps| {
                steps.push(StepLine {
                    path,
                    tool,
                    done: None,
                })
            }),
            RunEvent::StepFinished {
                path,
                is_error,
                millis,
                call_stack,
                ..
            } if top_level(&path, &call_stack) => self.steps.update(|steps| {
                if let Some(line) = steps.iter_mut().rev().find(|l| l.path == path) {
                    line.done = Some((is_error, millis));
                }
            }),
            RunEvent::Ask {
                id, prompt, schema, ..
            } => self.ask.set(Some(Pending { id, prompt, schema })),
            _ => {}
        }
    }
}

impl Default for PlanRun {
    fn default() -> Self {
        Self::new()
    }
}

fn top_level(path: &str, call_stack: &[String]) -> bool {
    call_stack.len() <= 1 && !path.contains('/')
}

pub fn defaults(schema: Option<&Value>) -> Vec<(String, String)> {
    let Some(props) = schema
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    props
        .iter()
        .map(|(name, prop)| {
            let value = match prop.get("default") {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Null) | None => String::new(),
                Some(other) => other.to_string(),
            };
            (name.clone(), value)
        })
        .collect()
}

fn shell_quote(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@=,".contains(c))
    {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

pub fn command(identifier: &str, values: &[(String, String)]) -> String {
    let mut out = format!("graph plan run {identifier}");
    for (name, value) in values {
        if !value.trim().is_empty() {
            out.push_str(&format!(
                " --input {}",
                shell_quote(&format!("{name}={value}"))
            ));
        }
    }
    out
}

#[component]
fn AskForm(run: PlanRun, pending: Pending) -> impl IntoView {
    let fields = ask::fields(&pending.schema);
    let values = RwSignal::new(
        fields
            .iter()
            .map(|f| (f.name.clone(), String::new()))
            .collect::<Vec<_>>(),
    );
    let problem = RwSignal::new(None::<String>);
    let id = pending.id;
    let send_fields = fields.clone();
    let send = move |value: Option<Value>| {
        run.ask.set(None);
        spawn_local(async move {
            let _ = ipc::answer(id, value).await;
        });
    };
    view! {
        <div class="run-ask">
            <p>{pending.prompt.clone()}</p>
            {fields.into_iter().map(|field| {
                let key = field.name.clone();
                view! {
                    <label class="question-field">
                        <span>{field.title.clone()}{field.required.then_some(" *")}</span>
                        <input on:input=move |event| {
                            let text = event_target_value(&event);
                            values.update(|values| {
                                if let Some(entry) = values.iter_mut().find(|(n, _)| *n == key) {
                                    entry.1 = text;
                                }
                            });
                        } />
                    </label>
                }
            }).collect_view()}
            {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
            <div class="row-actions">
                <Button variant=Variant::Primary on_click=Callback::new(move |_| {
                    match ask::answer(&send_fields, &values.get_untracked()) {
                        Ok(value) => send(Some(value)),
                        Err(message) => problem.set(Some(message)),
                    }
                })>"Answer"</Button>
                <Button variant=Variant::Ghost on_click=Callback::new(move |_| send(None))>"Skip"</Button>
            </div>
        </div>
    }
}

#[component]
pub fn RunPane(run: PlanRun, view: PlanView) -> impl IntoView {
    let identifier = view.item.identifier.clone();
    if run.plan.get_untracked() != identifier && !run.busy.get_untracked() {
        run.reset(&identifier);
    }
    let mut fields = ask::fields(view.input_schema.as_ref().unwrap_or(&Value::Null));
    fields.sort_by_key(|f| !f.required);
    let descriptions: Vec<(String, String)> = view
        .input_schema
        .as_ref()
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
        .map(|props| {
            props
                .iter()
                .map(|(name, p)| {
                    (
                        name.clone(),
                        p.get("description")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let values = RwSignal::new(defaults(view.input_schema.as_ref()));
    let start_fields = fields.clone();
    let start_id = identifier.clone();
    let start = Callback::new(move |_: ()| {
        let input = match ask::answer(&start_fields, &values.get_untracked()) {
            Ok(input) => input,
            Err(message) => {
                run.error.set(Some(message));
                return;
            }
        };
        run.reset(&start_id);
        run.busy.set(true);
        let identifier = start_id.clone();
        spawn_local(async move {
            match ipc::run_plan(&identifier, &input, move |event| run.record(event)).await {
                Ok(result) => run.result.set(Some(result)),
                Err(message) => run.error.set(Some(message)),
            }
            run.busy.set(false);
            run.run_id.set(None);
        });
    });
    let stop = Callback::new(move |_: ()| {
        if let Some(id) = run.run_id.get_untracked() {
            spawn_local(async move {
                let _ = ipc::stop_run(id).await;
            });
        }
    });
    let cli_id = identifier.clone();
    view! {
        <section class="detail-panel run-pane" aria-label="Run plan">
            <div class="run-head">
                <div class="step-detail-head">
                    <span class="detail-sub">"Run"</span>
                    <h2 class="detail-title">{identifier.clone()}</h2>
                </div>
                <button type="button" class="icon-button" aria-label="Close run" title="Close run" on:click=move |_| run.open.set(false)>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
                </button>
            </div>
            <form class="try-form" on:submit=move |event| { event.prevent_default(); start.run(()); }>
                {if fields.is_empty() {
                    view! { <p class="shape-note">"This plan takes no inputs."</p> }.into_any()
                } else {
                    fields.into_iter().map(|field| {
                        let key = field.name.clone();
                        let read = key.clone();
                        let description = descriptions.iter().find(|(n, _)| *n == key).map(|(_, d)| d.clone()).unwrap_or_default();
                        let checkbox = field.kind == ask::FieldKind::Boolean;
                        let set = move |text: String| values.update(|values| {
                            if let Some(entry) = values.iter_mut().find(|(n, _)| *n == key) {
                                entry.1 = text;
                            } else {
                                values.push((key.clone(), text));
                            }
                        });
                        let current = move || values.get().into_iter().find(|(n, _)| *n == read).map(|(_, v)| v).unwrap_or_default();
                        view! {
                            <label class="question-field">
                                <span><code>{field.name.clone()}</code>{field.required.then_some(" *")}</span>
                                {if checkbox {
                                    view! { <input type="checkbox" prop:checked=move || current() == "true" on:change=move |event| set(event_target_checked(&event).to_string()) /> }.into_any()
                                } else {
                                    view! { <input prop:value=current on:input=move |event| set(event_target_value(&event)) /> }.into_any()
                                }}
                                {(!description.is_empty()).then(|| view! { <span class="input-description">{description.clone()}</span> })}
                            </label>
                        }
                    }).collect_view().into_any()
                }}
                <div class="row-actions">
                    {move || if run.busy.get() {
                        view! { <Button on_click=stop>"Stop"</Button> }.into_any()
                    } else {
                        view! { <Button variant=Variant::Primary on_click=start>"Run plan"</Button> }.into_any()
                    }}
                </div>
            </form>
            <div class="run-cli">
                <span class="detail-sub">"Same run from the terminal"</span>
                <code>{move || command(&cli_id, &values.get())}</code>
            </div>
            {move || run.ask.get().map(|pending| view! { <AskForm run pending /> })}
            {move || (!run.steps.get().is_empty()).then(|| view! {
                <ol class="run-steps">
                    {run.steps.get().into_iter().map(|line| {
                        let status = match line.done {
                            None => view! { <StatusLabel status=Status::Running /> }.into_any(),
                            Some((true, ms)) => view! { <StatusLabel status=Status::Failed text=format!("{ms} ms") /> }.into_any(),
                            Some((false, ms)) => view! { <span class="muted">{format!("{ms} ms")}</span> }.into_any(),
                        };
                        view! {
                            <li><code>{line.path.clone()}</code><span class="run-step-tool">{line.tool.clone()}</span>{status}</li>
                        }
                    }).collect_view()}
                </ol>
            })}
            {move || run.error.get().map(|message| view! { <p class="run-error">{message}</p> })}
            {move || run.result.get().map(|result| {
                let label = if result.aborted { "stopped" } else if result.is_error { "error" } else { "result" };
                view! {
                    <div class="try-result" class:error=result.is_error>
                        <span class="muted">{label}</span>
                        <pre class="yaml">{serde_json::to_string_pretty(&result.result).unwrap_or_default()}</pre>
                    </div>
                }
            })}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_prefill_the_form_and_the_command_skips_empty_values() {
        let schema = json!({ "properties": { "version": { "type": "string" }, "formats": { "type": "string", "default": "" }, "limit": { "type": "integer", "default": 5 } } });
        let mut values = defaults(Some(&schema));
        values.sort();
        assert_eq!(
            values,
            vec![
                ("formats".to_string(), String::new()),
                ("limit".to_string(), "5".to_string()),
                ("version".to_string(), String::new()),
            ]
        );
        let filled = vec![
            ("version".to_string(), "v0.17.0".to_string()),
            ("formats".to_string(), String::new()),
            ("note".to_string(), "two words".to_string()),
        ];
        assert_eq!(
            command("changelog_entry", &filled),
            "graph plan run changelog_entry --input version=v0.17.0 --input 'note=two words'"
        );
    }

    #[test]
    fn only_top_level_steps_are_listed() {
        assert!(top_level("E0", &["changelog_entry".to_string()]));
        assert!(!top_level("E2/do.0", &[]));
        assert!(!top_level("E0", &["a".to_string(), "b".to_string()]));
    }
}
