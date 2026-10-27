use crate::ds::icons::TypeIcon;
use crate::ds::Kind;
use crate::settings::secrets::SecretsState;
use leptos::prelude::*;
use loon_dive_ipc::{SecretScope, SecretState, TestApproval, TestRunDetail, TestRunKind};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub text: String,
    pub family: &'static str,
}

fn tag(text: impl Into<String>, family: &'static str) -> Tag {
    Tag {
        text: text.into(),
        family,
    }
}

pub fn kind_label(detail: &TestRunDetail) -> String {
    match detail.runs {
        TestRunKind::Exec => match &detail.program {
            Some(program) => format!("Shell command · {program}"),
            None => "Shell command".to_string(),
        },
        TestRunKind::Prompt => "Model call".to_string(),
        TestRunKind::Reshape => "Reshape".to_string(),
        TestRunKind::Decision => "Decision".to_string(),
        TestRunKind::Image => "Image".to_string(),
        TestRunKind::Agent => "Agent test · real models".to_string(),
        TestRunKind::Plan => "Plan run".to_string(),
    }
}

pub fn kind_of(runs: TestRunKind) -> Kind {
    match runs {
        TestRunKind::Agent => Kind::Agent,
        TestRunKind::Plan => Kind::Plan,
        _ => Kind::Tool,
    }
}

pub fn approval_label(detail: &TestRunDetail, approval: TestApproval) -> &'static str {
    match approval {
        TestApproval::Automatic if detail.runs == TestRunKind::Exec => {
            "Read-only, ran without asking"
        }
        TestApproval::Automatic => "No side effects, ran without asking",
        TestApproval::Remembered => "Approved earlier",
        TestApproval::AllInChat => "Approved all tests in this chat",
        TestApproval::Requested => "Approved when you asked for the test",
    }
}

pub fn tags(detail: &TestRunDetail) -> Vec<Tag> {
    let mut tags = vec![tag(kind_label(detail), "status-neutral")];
    match detail.effects.writes {
        Some(true) => tags.push(tag("Writes files", "status-missing")),
        Some(false) => tags.push(tag("No writes", "status-ready")),
        None => {}
    }
    match detail.effects.network {
        Some(true) => tags.push(tag("Uses network", "status-missing")),
        Some(false) => tags.push(tag("No network", "status-ready")),
        None => {}
    }
    if detail.secrets.is_empty() {
        if detail.runs == TestRunKind::Exec {
            tags.push(tag("No secrets", "status-ready"));
        }
    } else {
        tags.extend(
            detail
                .secrets
                .iter()
                .map(|name| tag(format!("Uses {name}"), "status-neutral")),
        );
    }
    tags
}

pub fn contradicts(detail: &TestRunDetail) -> bool {
    detail.read_only == Some(true)
        && (detail.effects.writes == Some(true) || detail.effects.network == Some(true))
}

pub fn short_name(tool: &str) -> &str {
    ["user__", "agent__", "plan__"]
        .iter()
        .find_map(|prefix| tool.strip_prefix(prefix))
        .unwrap_or(tool)
}

pub fn input_line(input: &Value) -> String {
    match input {
        Value::Object(map) if map.is_empty() => "none".to_string(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Null => "none".to_string(),
        other => other.to_string(),
    }
}

pub fn command_summary(detail: &TestRunDetail) -> Option<String> {
    let lines = detail.command.as_ref()?.lines().count();
    let noun = if lines == 1 { "line" } else { "lines" };
    Some(match detail.flagged.len() {
        0 => format!("Show command ({lines} {noun})"),
        flagged => format!("Show command ({lines} {noun}, {flagged} flagged)"),
    })
}

fn is_set(secrets: Option<SecretsState>, name: &str) -> bool {
    secrets.is_some_and(|secrets| {
        secrets.view.with(|view| {
            view.secrets
                .iter()
                .any(|item| item.name == name && item.state != SecretState::Missing)
        })
    })
}

#[component]
fn TestRunBody(detail: TestRunDetail, #[prop(optional)] lead: bool) -> impl IntoView {
    let name = short_name(&detail.tool).to_string();
    let open = RwSignal::new(false);
    let summary = command_summary(&detail);
    let flagged = detail.flagged.clone();
    let lines: Vec<(String, bool)> = detail
        .command
        .as_deref()
        .unwrap_or_default()
        .lines()
        .enumerate()
        .map(|(at, line)| (line.to_string(), flagged.contains(&at)))
        .collect();
    let uses = detail
        .uses
        .iter()
        .map(|tool| short_name(tool).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    view! {
        <div class="test-run-head">
            {lead.then(|| view! { <b>"Run a test of"</b> })}
            <TypeIcon kind=kind_of(detail.runs) size=13 />
            <span class="mono test-run-name">{name}</span>
            {tags(&detail).into_iter().map(|tag| view! {
                <span class=format!("ds-status {}", tag.family)>{tag.text}</span>
            }).collect_view()}
        </div>
        <dl class="test-run-facts">
            <dt>"Input"</dt>
            <dd class="mono">{input_line(&detail.input)}</dd>
            {(!uses.is_empty()).then(|| view! {
                <dt>"Tools"</dt>
                <dd class="mono">{uses}</dd>
            })}
        </dl>
        {summary.map(|summary| view! {
            <div class="test-run-command">
                <button type="button" class="test-run-toggle" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|open| *open = !*open)>
                    <span class="test-run-caret" class:open=move || open.get()>"▸"</span>
                    {move || if open.get() { "Hide command".to_string() } else { summary.clone() }}
                </button>
                <Show when=move || open.get()>
                    <pre class="test-run-code">
                        {lines.clone().into_iter().map(|(line, flagged)| view! {
                            <span class="test-run-line" class:flagged=flagged>{line}"\n"</span>
                        }).collect_view()}
                    </pre>
                </Show>
            </div>
        })}
    }
}

#[component]
pub fn TestRunCard(
    detail: TestRunDetail,
    run: Callback<()>,
    run_all: Option<Callback<()>>,
    decline: Callback<()>,
) -> impl IntoView {
    let secrets = use_context::<SecretsState>();
    let saved = RwSignal::new(Vec::<String>::new());
    if let Some(secrets) = secrets {
        let first = StoredValue::new(true);
        Effect::new(move |_| {
            let name = secrets.last_saved.get();
            if first.get_value() {
                first.set_value(false);
                return;
            }
            if let Some(name) = name {
                saved.update(|saved| {
                    if !saved.contains(&name) {
                        saved.push(name);
                    }
                });
            }
        });
    }
    let unset = detail.unset.clone();
    let missing = Memo::new(move |_| {
        unset
            .iter()
            .filter(|name| !saved.with(|saved| saved.contains(name)) && !is_set(secrets, name))
            .cloned()
            .collect::<Vec<_>>()
    });
    let blocked = move || !missing.with(Vec::is_empty);
    let class = if contradicts(&detail) {
        "question test-run caution"
    } else {
        "question test-run"
    };
    let tool = detail.tool.clone();
    let lead = detail.purpose.is_none();
    view! {
        <form class=class on:submit=move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            if !blocked() {
                run.run(());
            }
        }>
            {move || {
                let missing = missing.get();
                (!missing.is_empty()).then(|| {
                    let count = missing.len();
                    let tool = tool.clone();
                    view! {
                        <div class="secrets-needed test-run-secrets" role="status">
                            <p class="secrets-needed-head">
                                {if count == 1 { "1 secret to set before this test can run".to_string() } else { format!("{count} secrets to set before this test can run") }}
                            </p>
                            <ul>
                                {missing.into_iter().map(|secret| {
                                    let why = format!("{tool} reads {secret} from its environment.");
                                    let target = secret.clone();
                                    view! {
                                        <li>
                                            <span class="mono">{secret.clone()}</span>
                                            <span class="muted">{format!("{} reads it from its environment", short_name(&tool))}</span>
                                            <span class="ds-spacer"></span>
                                            <button type="button" class="link-button" on:click=move |_| {
                                                if let Some(secrets) = secrets {
                                                    secrets.set(target.clone(), Some(why.clone()), false, SecretScope::Project);
                                                }
                                            }>"Set it"</button>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        </div>
                    }
                })
            }}
            {detail.purpose.clone().map(|purpose| view! { <p class="question-prompt">{purpose}</p> })}
            <TestRunBody detail=detail.clone() lead />
            <div class="question-actions">
                <button type="submit" class="ds-button primary" prop:disabled=blocked>"Run test"</button>
                {run_all.map(|run_all| view! {
                    <button type="button" class="ds-button secondary" prop:disabled=blocked on:click=move |_| run_all.run(())>"Approve all tests"</button>
                })}
                <span class="ds-spacer"></span>
                <button type="button" class="ds-button ghost" on:click=move |_| decline.run(())>"Decline"</button>
            </div>
        </form>
    }
}

#[component]
pub fn TestedLine(detail: TestRunDetail, approval: TestApproval) -> impl IntoView {
    let open = RwSignal::new(false);
    let name = short_name(&detail.tool).to_string();
    let label = approval_label(&detail, approval);
    let input = input_line(&detail.input);
    view! {
        <div class="test-ran">
            <button type="button" class="test-ran-row" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|open| *open = !*open)>
                <span class="test-run-caret" class:open=move || open.get()>"▸"</span>
                <TypeIcon kind=kind_of(detail.runs) size=12 />
                <span>"Tested "<span class="mono">{name}</span>" with "<span class="mono">{input}</span></span>
                <span class="ds-status status-neutral">{label}</span>
            </button>
            <Show when=move || open.get()>
                <div class="test-ran-body">
                    {detail.purpose.clone().map(|purpose| view! { <p class="question-prompt">{purpose}</p> })}
                    <TestRunBody detail=detail.clone() />
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::TestEffects;
    use serde_json::json;

    fn detail(writes: Option<bool>, network: Option<bool>, secrets: &[&str]) -> TestRunDetail {
        TestRunDetail {
            tool: "user__read_text_file".to_string(),
            purpose: Some("Check it reads README.md.".to_string()),
            runs: TestRunKind::Exec,
            program: Some("python3".to_string()),
            command: Some("python3 -c '\nimport sys\nprint(1)\n' {{input.path}}".to_string()),
            input: json!({"path": "README.md"}),
            effects: TestEffects { writes, network },
            flagged: vec![2],
            secrets: secrets.iter().map(|name| name.to_string()).collect(),
            unset: Vec::new(),
            read_only: Some(true),
            uses: Vec::new(),
        }
    }

    #[test]
    fn tags_show_found_effects_amber_ruled_out_ones_green_and_skip_unsure_ones() {
        let texts = |detail: &TestRunDetail| -> Vec<(String, &'static str)> {
            tags(detail)
                .into_iter()
                .map(|tag| (tag.text, tag.family))
                .collect()
        };
        assert_eq!(
            texts(&detail(Some(true), None, &[])),
            vec![
                ("Shell command · python3".to_string(), "status-neutral"),
                ("Writes files".to_string(), "status-missing"),
                ("No secrets".to_string(), "status-ready"),
            ]
        );
        assert_eq!(
            texts(&detail(Some(false), Some(false), &["GITHUB_TOKEN"]))[1..],
            [
                ("No writes".to_string(), "status-ready"),
                ("No network".to_string(), "status-ready"),
                ("Uses GITHUB_TOKEN".to_string(), "status-neutral"),
            ]
        );
    }

    #[test]
    fn a_read_only_draft_the_scan_disagrees_with_is_a_contradiction() {
        assert!(contradicts(&detail(Some(true), None, &[])));
        assert!(!contradicts(&detail(Some(false), None, &[])));
        let mut undeclared = detail(Some(true), None, &[]);
        undeclared.read_only = None;
        assert!(!contradicts(&undeclared));
    }

    #[test]
    fn the_command_summary_counts_lines_and_flags() {
        assert_eq!(
            command_summary(&detail(None, None, &[])).unwrap(),
            "Show command (4 lines, 1 flagged)"
        );
        assert_eq!(
            input_line(&json!({"path": "README.md"})),
            "path: \"README.md\""
        );
        assert_eq!(input_line(&json!({})), "none");
    }
}
