use super::blocks::{call_kind, dollars, duration};
use super::logs::{grouped, logs, GroupRow, Grouping, SiteRow, ToolRow};
use super::network::{kind_of, NetworkHooks, NetworkPane};
use super::spans::Spans;
use super::{CallDetail, ChatState, PaneView};
use crate::ds::button::{Button, Variant};
use crate::ds::file::{CopyText, FileFigure, FileImage};
use crate::ds::header::DetailHeader;
use crate::ds::icons::{ModelIcon, TypeIcon};
use crate::ds::source::Source;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::yaml::Yaml;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{
    AgentUsage, DraftItem, EntryView, SaveChoice, SaveScope, ThreadView, ValueField,
};

pub fn participants(view: &ThreadView) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !name.is_empty() && name != "user" && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    add(&view.summary.owner);
    for entry in &view.entries {
        match entry {
            EntryView::Agent { author, .. }
            | EntryView::Tool { author, .. }
            | EntryView::Model { author, .. } => add(author),
            EntryView::Handoff { from, to, .. } => {
                add(from);
                add(to);
            }
            EntryView::Subagent { caller, agent, .. } => {
                add(caller);
                add(agent);
            }
            EntryView::User { .. } => {}
        }
    }
    names
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Started { handed_off: bool },
    Active,
    HandedOff,
    Subagent { runs: usize },
}

pub fn roles(view: &ThreadView) -> Vec<(String, Role)> {
    let handed_away = |name: &str| {
        view.entries
            .iter()
            .any(|entry| matches!(entry, EntryView::Handoff { from, .. } if from == name))
    };
    let runs = |name: &str| {
        view.entries
            .iter()
            .filter(|entry| matches!(entry, EntryView::Subagent { agent, .. } if agent == name))
            .count()
    };
    let speaks = |name: &str| {
        name == view.summary.owner
            || view.entries.iter().any(|entry| match entry {
                EntryView::Agent { author, .. } | EntryView::Tool { author, .. } => author == name,
                EntryView::Handoff { to, .. } => to == name,
                _ => false,
            })
    };
    participants(view)
        .into_iter()
        .map(|name| {
            let role = if name == view.summary.active && name != view.summary.owner {
                Role::Active
            } else if name == view.summary.owner {
                Role::Started {
                    handed_off: handed_away(&name),
                }
            } else if !speaks(&name) {
                Role::Subagent { runs: runs(&name) }
            } else {
                Role::HandedOff
            };
            (name, role)
        })
        .collect()
}

pub fn tokens(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => format!("{:.1}k", count as f64 / 1_000.0),
        _ => format!("{:.2}M", count as f64 / 1_000_000.0),
    }
}

pub fn totals(rows: &[AgentUsage]) -> (u64, u64, u64, Option<f64>) {
    let cost = rows
        .iter()
        .filter_map(|row| row.cost_usd)
        .reduce(|sum, cost| sum + cost);
    (
        rows.iter().map(|row| row.calls).sum(),
        rows.iter().map(|row| row.input_tokens).sum(),
        rows.iter().map(|row| row.output_tokens).sum(),
        cost,
    )
}

fn turn_time(spans: &Spans) -> u64 {
    spans
        .all()
        .iter()
        .filter(|span| span.is_root())
        .filter_map(|span| span.ms())
        .sum()
}

#[component]
fn ThreadUsage(rows: Vec<AgentUsage>, wall: u64) -> impl IntoView {
    let (calls, input, output, cost) = totals(&rows);
    let image_tokens: u64 = rows.iter().map(|row| row.image_tokens).sum();
    let images: u64 = rows.iter().map(|row| row.images).sum();
    view! {
        <section class="detail-panel thread-usage" aria-labelledby="thread-usage-title">
            <h2 id="thread-usage-title">"Usage"</h2>
            {if rows.is_empty() {
                view! { <p class="hint">"No usage recorded yet. Dive records it for turns from this version on."</p> }.into_any()
            } else {
                view! {
                    <dl class="usage-facts">
                        <dt>"Model calls"</dt><dd>{calls}</dd>
                        <dt>"Tokens in / out"</dt><dd>{format!("{} / {}", tokens(input), tokens(output))}</dd>
                        {(images > 0).then(|| view! {
                            <dt>"Image tokens out"</dt><dd>{tokens(image_tokens)}</dd>
                            <dt>"Images"</dt><dd>{images}</dd>
                        })}
                        <dt>"Time"</dt><dd>{duration(wall)}</dd>
                        <dt>"Cost"</dt><dd>{cost.map(|cost| dollars((cost * 1_000_000.0).round() as u64)).unwrap_or_else(|| "not priced".to_string())}</dd>
                    </dl>
                }
                .into_any()
            }}
        </section>
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn call_numbers(
    model_type: ModelType,
    calls: usize,
    input: u64,
    output: u64,
    image_tokens: u64,
    ms: u64,
) -> String {
    if model_type == ModelType::Image {
        return format!(
            "{} \u{b7} {} \u{2192} {} image \u{b7} {}",
            plural(calls, "image", "images"),
            tokens(input),
            tokens(image_tokens),
            duration(ms)
        );
    }
    format!(
        "{} \u{b7} {} \u{2192} {} \u{b7} {}",
        plural(calls, "call", "calls"),
        tokens(input),
        tokens(output),
        duration(ms)
    )
}

fn share_of(cost: Option<u64>, total: u64) -> f64 {
    match (cost, total) {
        (Some(cost), total) if total > 0 => cost as f64 * 100.0 / total as f64,
        _ => 0.0,
    }
}

fn cost_text(cost: Option<u64>) -> String {
    cost.map(dollars)
        .unwrap_or_else(|| "not priced".to_string())
}

fn site_rows(rows: Vec<SiteRow>, total: u64) -> AnyView {
    rows.into_iter().map(|row| {
        let share = share_of(row.cost_micros, total);
        let last = row.path.len().saturating_sub(1);
        let path = row.path.into_iter().enumerate().map(|(index, segment)| view! {
            {(index > 0).then(|| view! { <span class="call-log-sep" aria-hidden="true">"\u{203a}"</span> })}
            <span class:call-log-leaf=index == last>{segment}</span>
        }).collect_view();
        let numbers = call_numbers(row.model_type, row.calls, row.input, row.output, row.image_tokens, row.ms);
        view! {
            <li class="call-log-row">
                <div class="call-log-line">
                    <span class="call-log-name"><TypeIcon kind=row.kind size=12 />{path}</span>
                    <b class="call-log-figure">{cost_text(row.cost_micros)}</b>
                </div>
                <div class=format!("call-log-role {}", row.model_type.class())>
                    <span class="call-log-mark"><ModelIcon kind=row.model_type size=12 /></span>
                    {row.role}
                    <span class="call-log-model">{row.model}</span>
                </div>
                <div class="call-log-numbers">{numbers}</div>
                <span class="call-log-share" aria-hidden="true"><span class=row.model_type.class() style=format!("width: {share:.1}%")></span></span>
            </li>
        }
    }).collect_view().into_any()
}

fn group_rows(groups: Vec<GroupRow>, total: u64, by: Grouping) -> AnyView {
    groups.into_iter().map(|group| {
        let share = share_of(group.cost_micros, total);
        let numbers = call_numbers(group.model_type, group.calls, group.input, group.output, group.image_tokens, group.ms);
        let children = group.children.into_iter().map(|child| {
            let unit = if child.model_type == ModelType::Image { ("image", "images") } else { ("call", "calls") };
            let mark = match child.kind {
                Some(kind) => view! { <TypeIcon kind size=12 /> }.into_any(),
                None => view! { <span class=format!("call-log-mark {}", child.model_type.class())><ModelIcon kind=child.model_type size=12 /></span> }.into_any(),
            };
            view! {
                <li class="call-log-child">
                    <span class="call-log-name">{mark}<span>{child.label}</span></span>
                    <span class="call-log-model">{format!("{} \u{b7} {}", plural(child.calls, unit.0, unit.1), cost_text(child.cost_micros))}</span>
                </li>
            }
        }).collect_view();
        let title_class = if by == Grouping::Models { "call-log-title mono" } else { "call-log-title" };
        view! {
            <li class="call-log-row">
                <div class=format!("call-log-line call-log-role {}", group.model_type.class())>
                    <span class="call-log-name">
                        <span class="call-log-mark"><ModelIcon kind=group.model_type size=12 /></span>
                        <b class=title_class>{group.title}</b>
                        <span class="call-log-model">{group.sub}</span>
                    </span>
                    <b class="call-log-figure">{cost_text(group.cost_micros)}</b>
                </div>
                <div class="call-log-numbers">{numbers}</div>
                <span class="call-log-share" aria-hidden="true"><span class=group.model_type.class() style=format!("width: {share:.1}%")></span></span>
                <ul class="call-log-children">{children}</ul>
            </li>
        }
    }).collect_view().into_any()
}

#[component]
fn ModelLog(rows: Vec<SiteRow>) -> impl IntoView {
    let total: u64 = rows.iter().filter_map(|row| row.cost_micros).sum();
    let by = RwSignal::new(Grouping::Sites);
    view! {
        <section class="detail-panel call-log" aria-labelledby="model-log-title">
            <div class="call-log-head"><h2 id="model-log-title">"Model calls"</h2><span class="hint">"by cost"</span></div>
            <div class="call-log-tabs" role="tablist" aria-label="Group model calls by">
                {Grouping::ALL.into_iter().map(|choice| view! {
                    <button type="button" role="tab" class="call-log-tab" aria-selected=move || (by.get() == choice).to_string() on:click=move |_| by.set(choice)>
                        {choice.label()}
                    </button>
                }).collect_view()}
            </div>
            <ul class="call-log-rows">
                {move || match by.get() {
                    Grouping::Sites => site_rows(rows.clone(), total),
                    other => group_rows(grouped(&rows, other), total, other),
                }}
            </ul>
        </section>
    }
}

#[component]
fn ToolLog(rows: Vec<ToolRow>) -> impl IntoView {
    view! {
        <section class="detail-panel call-log" aria-labelledby="tool-log-title">
            <div class="call-log-head"><h2 id="tool-log-title">"Tools and plans"</h2><span class="hint">"by calls"</span></div>
            <ul class="call-log-rows">
                {rows.into_iter().map(|row| {
                    let mut facts = Vec::new();
                    facts.push(duration(row.ms));
                    if let Some(cost) = row.cost_micros {
                        facts.push(format!("{} in models", dollars(cost)));
                    }
                    view! {
                        <li class="call-log-row">
                            <div class="call-log-line">
                                <span class="call-log-name"><TypeIcon kind=row.kind size=12 /><span class="call-log-leaf">{row.name}</span></span>
                                <b class="call-log-figure">{plural(row.calls, "call", "calls")}</b>
                            </div>
                            <div class="call-log-numbers">
                                {(row.failed > 0).then(|| view! { <span class="call-log-failed">{format!("{} failed", row.failed)}</span>" \u{b7} " })}
                                {facts.join(" \u{b7} ")}
                            </div>
                        </li>
                    }
                }).collect_view()}
            </ul>
        </section>
    }
}

#[component]
fn ValueOutline(fields: Vec<ValueField>) -> impl IntoView {
    view! {
        <ul class="output-outline">
            {fields.into_iter().map(|field| view! { <OutlineField field /> }).collect_view()}
        </ul>
    }
}

#[derive(Clone, Default)]
struct NotSent(Vec<(String, String)>);

impl NotSent {
    fn role_for(&self, blob: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(seen, _)| seen == blob)
            .map(|(_, role)| role.clone())
    }
}

fn not_sent_to(blob: &str) -> Option<String> {
    use_context::<NotSent>().and_then(|not_sent| not_sent.role_for(blob))
}

#[component]
fn NamedFiles(files: Vec<loon_dive_ipc::FileView>) -> impl IntoView {
    view! {
        <ul class="named-files">
            {files.into_iter().map(|file| {
                let role = not_sent_to(&file.blob);
                let dim = role.is_some();
                let blob = file.blob.clone();
                let thumb = file.is_image().then(|| view! { <FileImage blob=blob.clone() alt="" class="named-thumb" /> });
                view! {
                    <li class="named-file" class:not-sent=dim>
                        {thumb}
                        <span class="named-meta">
                            <code>{blob.clone()}<CopyText text=blob.clone() label="Copy reference" /></code>
                            <span>{file.summary.clone()}</span>
                            {role.map(|role| view! { <span class="named-note">{format!("Not sent: {role} takes no images")}</span> })}
                        </span>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn OutlineField(field: ValueField) -> impl IntoView {
    let open = RwSignal::new(false);
    let key = field.key.clone();
    let preview = field.preview.clone();
    let thumb = field.thumb.clone().or_else(|| {
        field
            .named
            .iter()
            .find(|file| file.is_image())
            .map(|file| file.blob.clone())
    });
    let dim = thumb.as_deref().and_then(not_sent_to).is_some();
    let body = StoredValue::new_local(field);
    view! {
        <li class="output-field">
            <button type="button" class="output-key" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|open| *open = !*open)>
                <svg class="call-group-chev" class:open=move || open.get() width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M9 6l6 6-6 6" />
                </svg>
                <span class="output-name">{key}</span>
                {thumb.map(|blob| view! { <span class="output-thumb-frame" class:not-sent=dim><FileImage blob alt="" class="output-thumb" /></span> })}
                <span class="output-preview">{preview}</span>
            </button>
            <Show when=move || open.get()>
                <div class="output-value">{body.with_value(|field| value_body(field.clone()))}</div>
            </Show>
        </li>
    }
}

fn value_body(field: ValueField) -> AnyView {
    if let Some(file) = field.file {
        let label = field.key.clone();
        let blob = file.blob.clone();
        let leaves = (!field.children.is_empty()).then(|| {
            view! {
                <dl class="output-leaves">
                    {field.children.into_iter().map(|leaf| {
                        let copy = (leaf.key == "ref").then(|| view! { <CopyText text=leaf.text.clone() label="Copy reference" /> });
                        view! {
                            <dt>{leaf.key}</dt>
                            <dd>{leaf.text}{copy}</dd>
                        }
                    }).collect_view()}
                </dl>
            }
        });
        let reference = leaves.is_none().then(|| {
            view! { <p class="output-ref">{blob.clone()}<CopyText text=blob.clone() label="Copy reference" /></p> }
        });
        let role = not_sent_to(&blob);
        let dim = role.is_some();
        return view! {
            <div class="output-file" class:not-sent=dim>
                <FileFigure file label />
                {role.map(|role| view! { <p class="named-note">{format!("Not sent: {role} takes no images")}</p> })}
                {leaves}
                {reference}
            </div>
        }
        .into_any();
    }
    if !field.children.is_empty() {
        return view! { <ValueOutline fields=field.children /> }.into_any();
    }
    if field.structured {
        view! { <Yaml text=field.text.clone() label=field.key.clone() numbered=false /> }.into_any()
    } else if field.named.is_empty() {
        view! { <pre class="yaml">{field.text}</pre> }.into_any()
    } else {
        view! {
            <pre class="yaml">{field.text}</pre>
            <NamedFiles files=field.named />
        }
        .into_any()
    }
}

#[component]
fn NetworkView(
    state: ChatState,
    set_secret: Callback<(String, String)>,
    refresh: Callback<()>,
) -> impl IntoView {
    let hooks = NetworkHooks {
        selected: state.node,
        network: Signal::derive(move || {
            state
                .network()
                .map(|attached| attached.network)
                .unwrap_or_default()
        }),
        send: Callback::new(move |text: String| state.send_text(text)),
    };
    let saving = state.acting;
    let save = Callback::new(move |choice: SaveChoice| {
        let scope = choice.scope.map(|scope| match scope {
            SaveScope::Project => "project",
            SaveScope::Everywhere => "everywhere",
        });
        state.act(
            "network",
            "save",
            serde_json::json!({ "scope": scope, "skip": choice.skip }),
            refresh,
        );
    });
    let discard = Callback::new(move |_: ()| {
        state.act(
            "network",
            "discard",
            serde_json::json!({}),
            Callback::new(|_| {}),
        )
    });
    view! {
        <section class="detail-panel" aria-label="Network">
            {move || state.network().map(|attached| {
                if !attached.network.is_empty() {
                    let network = attached.network;
                    return view! { <NetworkPane state=hooks network save discard saving set_secret /> }.into_any();
                }
                match attached.item {
                    None => view! {
                        <h2>"Network"</h2>
                        {match (attached.saved, state.sending.get()) {
                            (Some(saved), _) => view! { <p class="muted">{saved}</p> }.into_any(),
                            (None, true) => view! { <StatusLabel status=Status::Running text="The drafter is working out what to build" /> }.into_any(),
                            (None, false) => view! { <p class="muted">"Nothing drafted yet. Describe what you want to build."</p> }.into_any(),
                        }}
                    }
                    .into_any(),
                    Some(item) => item_view(item, save, discard, saving).into_any(),
                }
            })}
        </section>
    }
}

fn item_view(
    item: DraftItem,
    save: Callback<SaveChoice>,
    discard: Callback<()>,
    saving: RwSignal<bool>,
) -> impl IntoView {
    let kind = kind_of(item.kind);
    let name = item
        .yaml
        .lines()
        .find_map(|line| {
            line.strip_prefix("name: ")
                .or_else(|| line.strip_prefix("identifier: "))
        })
        .unwrap_or("untitled")
        .trim()
        .to_string();
    view! {
        <DetailHeader kind name source=Source::NotSaved />
        <div class="row-actions">
            {if item.problems.is_empty() {
                view! { <StatusLabel status=Status::Ready text="valid" /> }.into_any()
            } else {
                view! { <StatusLabel status=Status::Failed text=format!("{} problems", item.problems.len()) /> }.into_any()
            }}
            {item.tested.then(|| view! { <StatusLabel status=Status::Done text="tested" /> })}
        </div>
        {(!item.problems.is_empty()).then(|| view! {
            <ul class="problem-list">{item.problems.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
        })}
        {item.last_run.clone().map(|run| view! {
            <h2>"Last test"</h2>
            <pre class="yaml">{serde_json::to_string_pretty(&run).unwrap_or_default()}</pre>
        })}
        <h2>"YAML"</h2>
        <Yaml text=item.yaml.clone() />
        <div class="row-actions">
            <Button variant=Variant::Primary on_click=Callback::new(move |_| save.run(SaveChoice::default())) disabled=saving.get_untracked()>"Save"</Button>
            <Button variant=Variant::Ghost on_click=discard>"Discard"</Button>
        </div>
    }
}

#[component]
pub fn FieldsPart(title: &'static str, fields: Vec<ValueField>) -> impl IntoView {
    let count = fields.len();
    (count > 0).then(|| {
        view! {
            <div class="call-detail-part">
                <div class="call-log-head">
                    <h3>{title}</h3>
                    <span class="hint">{format!("{count} {}", if count == 1 { "key" } else { "keys" })}</span>
                </div>
                <ValueOutline fields />
            </div>
        }
    })
}

pub fn verb_icon(failed: bool) -> (&'static str, AnyView) {
    if failed {
        (
            "Fix",
            view! { <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3.5 17.5a1.8 1.8 0 0 0 2.5 2.5l5.8-5.8a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.3-.6-.6-2.3z"></path></svg> }.into_any(),
        )
    } else {
        (
            "Improve",
            view! { <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5L18 18M6 18l2.5-2.5M15.5 8.5L18 6"></path></svg> }.into_any(),
        )
    }
}

fn edit_button(
    call: &CallDetail,
    edit: Option<Callback<()>>,
    target: Option<String>,
) -> Option<AnyView> {
    let edit = edit?;
    let named = |verb: &str| match &target {
        Some(name) => format!("{verb} {name}"),
        None => format!("{verb} in a new chat"),
    };
    let (verb, icon) = verb_icon(call.failed);
    let label = named(verb);
    Some(
        view! {
            <div class="call-detail-actions">
                <Button variant=Variant::Primary on_click=edit>{icon}{label}</Button>
            </div>
        }
        .into_any(),
    )
}

#[component]
fn CallPane(
    call: CallDetail,
    back: Callback<()>,
    #[prop(optional)] edit: Option<Callback<()>>,
    #[prop(default = None)] target: Option<String>,
) -> impl IntoView {
    let action = edit_button(&call, edit, target);
    provide_context(NotSent(call.not_sent.clone()));
    let kind = call_kind(&call.name);
    let (_, name) = crate::chats::turn::labelled(call.name.clone());
    let status = if call.failed {
        Status::Failed
    } else {
        Status::Done
    };
    view! {
        <section class="detail-panel call-detail" aria-labelledby="call-detail-title">
            <button type="button" class="call-detail-back" on:click=move |_| back.run(())>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 6l-6 6 6 6"></path></svg>
                "Thread usage"
            </button>
            <header class="call-detail-head">
                <div class="call-detail-title">
                    {match call.model {
                        Some(model_type) => view! { <ModelIcon kind=model_type size=15 /> }.into_any(),
                        None => view! { <TypeIcon kind size=15 /> }.into_any(),
                    }}
                    <h2 id="call-detail-title">{name}</h2>
                    <StatusLabel status />
                </div>
                <p class="hint">{format!("Called by {}{}", call.author, call.ms.map(|ms| format!(" \u{b7} {}", duration(ms))).unwrap_or_default())}</p>
            </header>
            {action}
            {(!call.facts.is_empty()).then(|| view! {
                <dl class="detail-facts">
                    {call.facts.iter().map(|(key, value)| view! {
                        <dt>{key.clone()}</dt>
                        <dd>{value.clone()}</dd>
                    }).collect_view()}
                </dl>
            })}
            <FieldsPart title="Input" fields=call.input.clone() />
            <FieldsPart title="Output" fields=call.output.clone() />
            {call.error.map(|error| view! {
                <div class="call-detail-part">
                    <h3>"Error"</h3>
                    <pre class="yaml call-detail-error">{error}</pre>
                </div>
            })}
        </section>
    }
}

#[component]
pub fn ChatDetail(
    state: ChatState,
    open_agent: Callback<String>,
    set_secret: Callback<(String, String)>,
    refresh: Callback<()>,
) -> impl IntoView {
    let showing =
        move |pane: PaneView| state.call.with(Option::is_none) && state.current_pane() == pane;
    view! {
        {move || state.call.get().map(|call| {
            let target = state.improve_target(&call.id).or_else(|| {
                if !call.recorded || !call.finished || state.sending.get() {
                    return None;
                }
                state.view.with(|view| {
                    let editable = &view.as_ref()?.editable;
                    match editable.get(&call.name) {
                        Some(item) => Some(super::improve::Target {
                            span: call.id.clone(),
                            label: item.name.clone(),
                            items: vec![item.clone()],
                        }),
                        None => editable.get(&format!("agent__{}", call.author)).map(|item| super::improve::Target {
                            span: call.id.clone(),
                            label: format!("{} in {}", call.name.rsplit("__").next().unwrap_or(&call.name), item.name),
                            items: vec![item.clone()],
                        }),
                    }
                })
            });
            let label = target.as_ref().map(|target| target.label.clone());
            let edit = target.map(|target| Callback::new(move |_: ()| state.edit_target(&target)));
            match edit {
                Some(edit) => view! { <CallPane call back=Callback::new(move |_| state.call.set(None)) edit target=label /> }.into_any(),
                None => view! { <CallPane call back=Callback::new(move |_| state.call.set(None)) /> }.into_any(),
            }
        })}
        {move || showing(PaneView::Network).then(|| view! { <NetworkView state set_secret refresh /> })}
        {move || showing(PaneView::Items).then(|| view! { <super::edit::ItemsView state refresh /> })}
        {move || showing(PaneView::Evidence).then(|| view! { <super::edit::EvidencePane state /> })}
        {move || (showing(PaneView::Usage) && state.view.with(Option::is_none) && state.sending.get()).then(|| view! {
            <section class="detail-panel">
                <h2>"Usage"</h2>
                <StatusLabel status=Status::Running text="Usage appears when this first turn finishes" />
            </section>
        })}
        {move || state.view.get().filter(|_| showing(PaneView::Usage)).map(|view| {
            let id = view.summary.id.clone();
            let spans = Spans::new(view.spans.clone());
            let wall = turn_time(&spans);
            let (sites, tools) = logs(&spans);
            let reveal = id.clone();
            let rows = roles(&view);
            view! {
                <section class="detail-panel thread-agents" aria-labelledby="thread-agents-title">
                    <h2 id="thread-agents-title">"Agents in this thread"</h2>
                    <ul class="agent-rows">
                        {rows.into_iter().map(|(name, role)| {
                            let class = match role {
                                Role::Active => "agent-row active",
                                Role::Subagent { .. } => "agent-row subagent",
                                _ => "agent-row",
                            };
                            let open = name.clone();
                            let title = name.clone();
                            let status = match role {
                                Role::Started { handed_off: true } => view! { <span class="agent-row-status">"started \u{b7} handed off"</span> }.into_any(),
                                Role::Started { handed_off: false } => view! { <span class="agent-row-status">"started"</span> }.into_any(),
                                Role::HandedOff => view! { <span class="agent-row-status">"handed off"</span> }.into_any(),
                                Role::Subagent { runs } => view! {
                                    <span class="agent-row-status">{format!("subagent \u{b7} {runs} {}", if runs == 1 { "run" } else { "runs" })}</span>
                                }
                                .into_any(),
                                Role::Active => view! { <StatusLabel status=Status::Running text="active" /> }.into_any(),
                            };
                            view! {
                                <li class=class>
                                    <TypeIcon kind=Kind::Agent size=15 />
                                    <button type="button" class="agent-row-name" title=title on:click=move |_| open_agent.run(open.clone())>{name}</button>
                                    {status}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                </section>
                <ThreadUsage rows=view.usage.clone() wall />
                {(!sites.is_empty()).then(|| view! { <ModelLog rows=sites /> })}
                {(!tools.is_empty()).then(|| view! { <ToolLog rows=tools /> })}
                <section class="detail-panel thread-storage">
                    <p class="hint">
                        "Stored as entries.jsonl in the data directory, so "
                        <code>{format!("dive chat --thread {id}")}</code>
                        " resumes it too."
                    </p>
                    <Button on_click=Callback::new(move |_| {
                        let id = reveal.clone();
                        spawn_local(async move {
                            let _ = ipc::reveal_thread(&id).await;
                        });
                    })>"Reveal in Finder"</Button>
                </section>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_counts_read_compactly() {
        assert_eq!(tokens(950), "950");
        assert_eq!(tokens(12_400), "12.4k");
        assert_eq!(tokens(3_250_000), "3.25M");
    }

    #[test]
    fn a_thread_s_cost_adds_up_the_agents_that_are_priced() {
        let row = |agent: &str, cost: Option<f64>| AgentUsage {
            agent: agent.into(),
            calls: 2,
            input_tokens: 100,
            output_tokens: 10,
            image_tokens: 0,
            images: 0,
            cost_usd: cost,
        };
        assert_eq!(
            totals(&[row("a", Some(1.0)), row("b", Some(0.5))]),
            (4, 200, 20, Some(1.5))
        );
        assert_eq!(totals(&[row("a", Some(1.0)), row("b", None)]).3, Some(1.0));
        assert_eq!(totals(&[row("a", None)]).3, None);
    }
    use loon_dive_ipc::{ThreadSummary, ToolCallState};

    #[test]
    fn participants_come_from_authors_handoffs_and_subagents_in_order() {
        let view = ThreadView {
            summary: ThreadSummary {
                id: "t".into(),
                title: "t".into(),
                message_count: 3,
                updated_at: 0,
                owner: "triage".into(),
                active: "release_notes".into(),
            },
            usage: Vec::new(),
            attachments: Vec::new(),
            editable: Default::default(),
            spans: Vec::new(),
            entries: vec![
                EntryView::User {
                    text: "hi".into(),
                    at: None,
                    images: Vec::new(),
                },
                EntryView::Tool {
                    id: "c".into(),
                    author: "triage".into(),
                    name: "x".into(),
                    state: ToolCallState::Done,
                    summary: String::new(),
                    ms: None,
                    card: None,
                    span: None,
                    input: Vec::new(),
                    error: None,
                    output: Vec::new(),
                },
                EntryView::Handoff {
                    from: "triage".into(),
                    to: "release_notes".into(),
                    message: String::new(),
                    back: false,
                },
                EntryView::Subagent {
                    caller: "release_notes".into(),
                    agent: "reviewer".into(),
                    finished: true,
                    steps: 1,
                    node: None,
                    tools: Vec::new(),
                    status: None,
                    summary: None,
                    is_error: false,
                    seconds: None,
                },
            ],
        };
        assert_eq!(
            participants(&view),
            vec!["triage", "release_notes", "reviewer"]
        );
        assert_eq!(
            roles(&view),
            vec![
                ("triage".to_string(), Role::Started { handed_off: true }),
                ("release_notes".to_string(), Role::Active),
                ("reviewer".to_string(), Role::Subagent { runs: 1 }),
            ]
        );
    }
}
