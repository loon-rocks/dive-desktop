use super::{
    count, secret_refs, split_command, terminal, toml_preview, used_by, Selection, ToolTab,
    ToolsState,
};
use crate::agents::AgentsState;
use crate::ds::button::Button;
use crate::ds::chip::Chip;
use crate::ds::icons::{OfficialBadge, TypeIcon};
use crate::ds::identity::TypeTile;
use crate::ds::source::Source;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use crate::ipc;
use crate::plans::shapes::{self, Reader};
use crate::plans::PlansState;
use crate::settings::secrets::{badges, SecretsState};
use crate::shell::ask;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    DraftKind, DraftStart, McpServerInfo, NewMcpServer, ToolGroup, ToolInfo, TryResult,
};

const SERVER_PREVIEW: usize = 6;

pub fn source(tool: &ToolInfo) -> Source {
    match tool.group {
        ToolGroup::User => Source::User {
            location: tool.path.clone().unwrap_or_else(|| "user tool".to_string()),
        },
        ToolGroup::Pack => Source::Pack {
            name: tool.owner.clone(),
            official: tool.official,
        },
        ToolGroup::Mcp => Source::Label {
            text: format!("MCP · {}", tool.owner),
        },
        ToolGroup::Builtin => Source::Label {
            text: "Built-in".to_string(),
        },
    }
}

pub fn limits(tool: &ToolInfo) -> String {
    let mut parts = vec![match tool.read_only {
        Some(true) => "read-only".to_string(),
        Some(false) => "writes".to_string(),
        None => "not marked read-only".to_string(),
    }];
    if let Some(secs) = tool.runs.as_ref().and_then(|runs| runs.timeout_secs) {
        parts.push(format!("{secs} s timeout"));
    }
    parts.join(" \u{b7} ")
}

pub fn plans_using(tool: &str, plans: &[loon_dive_ipc::PlanItem]) -> Vec<String> {
    plans
        .iter()
        .filter(|plan| plan.step_items.iter().any(|step| step.tool == tool))
        .map(|plan| plan.identifier.clone())
        .collect()
}

pub fn duration(millis: u64) -> String {
    if millis >= 1000 {
        format!("{:.1} s", millis as f64 / 1000.0)
    } else {
        format!("{millis} ms")
    }
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

#[component]
pub fn ToolPage(
    state: ToolsState,
    start_draft: Callback<DraftStart>,
    agents: AgentsState,
    plans: PlansState,
    secrets: SecretsState,
    open_pack: Callback<String>,
    open_secret: Callback<String>,
) -> impl IntoView {
    secrets.reload();
    view! {
        <section class="tool-page" aria-label="Tools">
            {move || state.error.get().map(|problem| view! { <p class="run-error tool-error">{problem}</p> })}
            {move || match state.selected.get() {
                Some(Selection::Tool(name)) => match state.find(&name) {
                    Some(tool) => view! { <ToolView state tool start_draft agents plans open_pack /> }.into_any(),
                    None => view! { <div class="placeholder"><span>"That tool is no longer in the catalog."</span></div> }.into_any(),
                },
                Some(Selection::Server(name)) => view! { <ServerView state name agents plans secrets open_secret /> }.into_any(),
                Some(Selection::AddServer) => view! { <AddServer state secrets open_secret /> }.into_any(),
                None => view! { <div class="placeholder"><h1>"Tools"</h1><span>"Pick a tool or an MCP server on the left."</span></div> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ToolView(
    state: ToolsState,
    tool: ToolInfo,
    start_draft: Callback<DraftStart>,
    agents: AgentsState,
    plans: PlansState,
    open_pack: Callback<String>,
) -> impl IntoView {
    let source = source(&tool);
    let path = tool.path.clone();
    let yaml = tool.yaml.clone();
    let has_yaml = yaml.is_some();
    let editable = tool.group == ToolGroup::User;
    let short = tool.short.clone();
    let body = tool.clone();
    view! {
        <header class="tool-head kind-tool">
            <TypeTile kind=Kind::Tool size=40 />
            <div class="tool-title">
                <h1 title=tool.name.clone()>{tool.name.clone()}</h1>
                <span class="tool-source">
                    {match &source {
                        Source::Pack { name, official } => {
                            let pack = name.clone();
                            view! {
                                <span>"Tool \u{b7}"</span>
                                <button type="button" class="link-button" on:click=move |_| open_pack.run(pack.clone())>{format!("{name} pack")}</button>
                                {official.then(|| view! { <OfficialBadge /> })}
                                {(tool.read_only == Some(true)).then(|| view! { <span>"\u{b7} read-only"</span> })}
                            }
                            .into_any()
                        }
                        Source::User { .. } => view! {
                            <span>"Tool \u{b7} User \u{b7}"</span>
                            <span class="mono" title=path.clone()>{path.clone().unwrap_or_default()}</span>
                        }
                        .into_any(),
                        other => view! { <span>{format!("Tool \u{b7} {}", other.label())}</span> }.into_any(),
                    }}
                </span>
            </div>
            {has_yaml.then(|| view! {
                <div class="segmented" role="tablist" aria-label="Tool view">
                    <button type="button" role="tab" aria-selected=move || (state.tab.get() == ToolTab::Overview).to_string() on:click=move |_| state.tab.set(ToolTab::Overview)>"Overview"</button>
                    <button type="button" role="tab" aria-selected=move || (state.tab.get() == ToolTab::Yaml).to_string() on:click=move |_| state.tab.set(ToolTab::Yaml)>"YAML"</button>
                </div>
            })}
            {editable.then(|| view! {
                <Button on_click=Callback::new(move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Tool), name: Some(short.clone()) }))>
                    "Edit in chat"
                </Button>
            })}
        </header>
        <div class="tool-body">
            {move || match (state.tab.get(), yaml.clone()) {
                (ToolTab::Yaml, Some(text)) => view! { <pre class="tool-yaml" aria-label="Tool file">{text}</pre> }.into_any(),
                _ => view! { <ToolOverview tool=body.clone() agents plans open_pack /> }.into_any(),
            }}
        </div>
    }
}

#[component]
fn ToolOverview(
    tool: ToolInfo,
    agents: AgentsState,
    plans: PlansState,
    open_pack: Callback<String>,
) -> impl IntoView {
    let inputs = shapes::fields(&tool.input_schema);
    let described = inputs.iter().any(|field| !field.description.is_empty());
    let pack = (tool.group == ToolGroup::Pack).then(|| tool.owner.clone());
    let runs = tool.runs.clone();
    let mcp = tool.group == ToolGroup::Mcp;
    let name = tool.name.clone();
    let users_tool = tool.clone();
    view! {
        <div class="tool-overview">
            {(!tool.description.is_empty()).then(|| view! { <p class="tool-purpose">{tool.description.clone()}</p> })}
            {pack.map(|pack| {
                let target = pack.clone();
                view! {
                    <p class="tool-callout">
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <rect x="5" y="11" width="14" height="10" rx="2" />
                            <path d="M8 11V7a4 4 0 0 1 8 0v4" />
                        </svg>
                        <span>
                            {format!("Pack tools are read-only. It changes when the {pack} pack updates; ")}
                            <button type="button" class="link-button" on:click=move |_| open_pack.run(target.clone())>"see the pack"</button>
                            "."
                        </span>
                    </p>
                }
            })}
            <section class="overview-section">
                <h2 class="page-section">"Inputs"</h2>
                {if inputs.is_empty() {
                    view! { <p class="muted">"This tool takes no inputs."</p> }.into_any()
                } else {
                    view! {
                        <div class="tool-table">
                            <table class="table">
                                <thead><tr>
                                    <th scope="col">"Name"</th>
                                    <th scope="col">"Type"</th>
                                    <th scope="col"><span class="visually-hidden">"Required"</span></th>
                                    {described.then(|| view! { <th scope="col">"Description"</th> })}
                                </tr></thead>
                                <tbody>
                                    {inputs.into_iter().map(|field| view! {
                                        <tr>
                                            <td><code>{field.name.clone()}</code></td>
                                            <td>{field.typ.clone()}</td>
                                            <td class="nowrap">{if field.required { "required".to_string() } else { field.default.clone().map(|d| format!("default {d}")).unwrap_or_default() }}</td>
                                            {described.then(|| view! { <td>{field.description.clone()}</td> })}
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }
                    .into_any()
                }}
            </section>
            <Outputs tool=tool.clone() plans />
            <section class="overview-section">
                <h2 class="page-section">"Runs"</h2>
                <dl class="detail-facts tool-facts">
                    {match runs {
                        Some(runs) => view! {
                            <dt>"kind"</dt>
                            <dd class="mono">{runs.kind.clone()}</dd>
                            {runs.command.clone().map(|command| view! { <dt>"command"</dt><dd class="mono">{command}</dd> })}
                            {runs.output.clone().map(|output| view! { <dt>"output"</dt><dd class="mono">{output}</dd> })}
                            {runs.model.clone().map(|model| view! { <dt>"model"</dt><dd class="mono">{model}</dd> })}
                        }
                        .into_any(),
                        None if mcp => view! {
                            <dt>"kind"</dt>
                            <dd class="mono">"mcp"</dd>
                            <dt>"server"</dt>
                            <dd class="mono">{tool.owner.clone()}</dd>
                        }
                        .into_any(),
                        None => ().into_any(),
                    }}
                    <dt>"limits"</dt>
                    <dd>{limits(&tool)}</dd>
                </dl>
            </section>
            <section class="overview-section">
                <h2 class="page-section">"Used by"</h2>
                {move || {
                    let agents_using = used_by(&name, &agents.agents.get());
                    let plans_using = plans_using(&users_tool.name, &plans.browse.get().plans);
                    if agents_using.is_empty() && plans_using.is_empty() {
                        view! { <p class="tool-none">"No agent or plan uses it yet."</p> }.into_any()
                    } else {
                        view! {
                            <div class="chips">
                                {agents_using.into_iter().map(|name| view! { <Chip kind=Kind::Agent name /> }).collect_view()}
                                {plans_using.into_iter().map(|name| view! { <Chip kind=Kind::Plan name /> }).collect_view()}
                            </div>
                        }
                        .into_any()
                    }
                }}
                <p class="hint">"Which agents can call a tool is set in each agent's tools list."</p>
            </section>
        </div>
    }
}

fn open_reader(plans: PlansState, reader: &Reader) {
    if let Reader::Plan { plan, step } = reader {
        if let Some(crate::ds::link::Opener(open)) = crate::ds::link::opener() {
            open.run((Kind::Plan, plan.clone()));
            if !step.starts_with("output.") {
                plans.step.set(Some(step.clone()));
            }
        }
    }
}

#[component]
fn Outputs(tool: ToolInfo, plans: PlansState) -> impl IntoView {
    let example_open = RwSignal::new(false);
    move || {
        let catalog_tools = vec![tool.clone()];
        let recorded = plans.recorded.get();
        let all = plans.browse.get().plans;
        let shape = shapes::tool_usage(
            &tool.name,
            &shapes::Catalog {
                tools: &catalog_tools,
                recorded: &recorded,
                plans: &all,
            },
        );
        let seen = recorded
            .iter()
            .find(|r| r.tool == tool.name)
            .map(|r| r.seen_count);
        let example = shape.example.clone().or_else(|| {
            recorded
                .iter()
                .find(|r| r.tool == tool.name)
                .map(|r| r.example.clone())
        });
        let note = match (&shape.source, seen) {
            (shapes::Source::Declared, seen) => {
                let file = tool
                    .path
                    .as_deref()
                    .map(file_name)
                    .map(|f| format!("output_schema in {f}"))
                    .unwrap_or_else(|| "output_schema".to_string());
                match seen {
                    Some(n) if n > 0 => format!(
                        "{file} \u{b7} {}",
                        count(n as usize, "recorded run", "recorded runs")
                    ),
                    _ => file,
                }
            }
            (shapes::Source::Recorded(n), _) => {
                format!("seen in {}", count(*n as usize, "run", "runs"))
            }
            (shapes::Source::Unverified, _) => "guessed from the plans that read it".to_string(),
            _ => String::new(),
        };
        let tag = shape.source.label();
        let tag_class = match shape.source {
            shapes::Source::Declared => "shape-tag declared",
            shapes::Source::Recorded(_) => "shape-tag recorded",
            shapes::Source::Builtin => "shape-tag builtin",
            _ => "shape-tag unverified",
        };
        let described = shape.fields.iter().any(|f| !f.description.is_empty());
        let read = shape.fields.iter().any(|f| !f.readers().is_empty());
        let example = example.and_then(|value| serde_json::to_string_pretty(&value).ok());
        let has_example = example.is_some();
        view! {
            <section class="overview-section">
                <div class="tool-section-head">
                    <h2 class="page-section">"Outputs"</h2>
                    {(!tag.is_empty()).then(|| view! { <span class=tag_class>{tag}</span> })}
                    {(!note.is_empty()).then(|| view! { <span class="tool-section-note">{note.clone()}</span> })}
                </div>
                {if shape.fields.is_empty() {
                    view! {
                        <p class="tool-none">
                            {if shape.source == shapes::Source::Unknown {
                                "No output shape yet. Try the tool, or run a plan that calls it, to record one."
                            } else {
                                "Returns one value, not an object with fields."
                            }}
                        </p>
                    }
                    .into_any()
                } else {
                    view! {
                        <div class="tool-table">
                            <table class="table">
                                <thead><tr>
                                    <th scope="col">"Name"</th>
                                    <th scope="col">"Type"</th>
                                    {described.then(|| view! { <th scope="col">"Description"</th> })}
                                    {read.then(|| view! { <th scope="col">"Read by"</th> })}
                                </tr></thead>
                                <tbody>
                                    {shape.fields.iter().map(|field| {
                                        let readers = field.readers();
                                        let used = !readers.is_empty();
                                        view! {
                                            <tr>
                                                <td><code class:used=used>{field.name.clone()}</code></td>
                                                <td>{field.typ.clone()}</td>
                                                {described.then(|| view! { <td>{field.description.clone()}</td> })}
                                                {read.then(|| view! {
                                                    <td>
                                                        {if readers.is_empty() {
                                                            view! { <span class="tool-none">"not read"</span> }.into_any()
                                                        } else {
                                                            view! {
                                                                <span class="tool-readers">
                                                                    {readers.into_iter().map(|reader| {
                                                                        let label = match &reader {
                                                                            Reader::Plan { plan, step } => format!("{plan} \u{b7} {step}"),
                                                                            Reader::Step(step) => step.clone(),
                                                                            Reader::Output(key) => format!("output.{key}"),
                                                                        };
                                                                        view! {
                                                                            <button type="button" class="link-button mono" on:click=move |_| open_reader(plans, &reader)>{label}</button>
                                                                        }
                                                                    }).collect_view()}
                                                                </span>
                                                            }
                                                            .into_any()
                                                        }}
                                                    </td>
                                                })}
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }
                    .into_any()
                }}
                {example.clone().map(|text| view! {
                    <button type="button" class="shape-example-toggle" aria-expanded=move || example_open.get().to_string() on:click=move |_| example_open.update(|o| *o = !*o)>
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d=move || if example_open.get() { "M6 9l6 6 6-6" } else { "M9 6l6 6-6 6" }></path>
                        </svg>
                        {move || if example_open.get() { "Hide example output" } else { "Show example output" }}
                    </button>
                    <Show when=move || example_open.get()>
                        <pre class="tool-json">{text.clone()}</pre>
                    </Show>
                })}
                {(read || has_example).then(|| view! {
                    <p class="hint">
                        {match (read, has_example) {
                            (true, true) => "Read by lists the plan steps whose templates use each field. Example from the most recent recorded run.",
                            (true, false) => "Read by lists the plan steps whose templates use each field.",
                            _ => "Example from the most recent recorded run.",
                        }}
                    </p>
                })}
            </section>
        }
    }
}

#[component]
fn ServerView(
    state: ToolsState,
    name: String,
    agents: AgentsState,
    plans: PlansState,
    secrets: SecretsState,
    open_secret: Callback<String>,
) -> impl IntoView {
    let all = RwSignal::new(false);
    let info = {
        let name = name.clone();
        move || {
            state
                .catalog
                .get()
                .servers
                .into_iter()
                .find(|s| s.name == name)
        }
    };
    let connection = {
        let name = name.clone();
        Memo::new(move |_| state.connections.get().get(&name).cloned())
    };
    let busy = {
        let name = name.clone();
        Memo::new(move |_| state.connecting.get().as_deref() == Some(name.as_str()))
    };
    let connect = {
        let name = name.clone();
        Callback::new(move |_: ()| state.connect(name.clone()))
    };
    let remove = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            spawn_local(async move {
                match ipc::remove_mcp_server(&name).await {
                    Ok(catalog) => {
                        state.set_catalog(catalog);
                        state.selected.set(None);
                    }
                    Err(problem) => state.error.set(Some(problem)),
                }
            });
        })
    };
    move || {
        info().map(|server| {
            let missing = server.missing.clone();
            view! {
                <header class="tool-head">
                    <h1 class="server-name">{server.name.clone()}</h1>
                    <span class="server-tag">"MCP server"</span>
                    <span class="server-state">
                        {move || match connection.get() {
                            _ if busy.get() => view! { <StatusLabel status=Status::Running text="Connecting" /> }.into_any(),
                            Some(c) if c.error.is_none() => view! { <span class="server-live"><span class="server-dot connected" aria-hidden="true"></span>{format!("Connected \u{b7} {}", count(c.tools.len(), "tool", "tools"))}</span> }.into_any(),
                            Some(_) => view! { <span class="server-live failed"><span class="server-dot failed" aria-hidden="true"></span>"Failed"</span> }.into_any(),
                            None => view! { <span class="server-idle"><span class="server-dot" aria-hidden="true"></span>"Not connected yet"</span> }.into_any(),
                        }}
                    </span>
                    <Button on_click=connect>"Test connection"</Button>
                    <button type="button" class="ds-button secondary danger" on:click=move |_| remove.run(())>"Remove server"</button>
                </header>
                <div class="tool-body">
                    <div class="tool-overview">
                        <section class="overview-section">
                            <h2 class="page-section">"Status"</h2>
                            {move || match connection.get() {
                                Some(c) if c.error.is_none() => view! {
                                    <div class="server-card connected">
                                        <span class="server-card-head"><span class="server-dot connected" aria-hidden="true"></span><b>"Connected"</b></span>
                                        <span>{if c.millis > 0 { format!("Initialized in {} \u{b7} {}.", duration(c.millis), count(c.tools.len(), "tool", "tools")) } else { format!("{} listed.", count(c.tools.len(), "tool", "tools")) }}</span>
                                    </div>
                                }
                                .into_any(),
                                Some(c) => {
                                    let missing = missing.clone();
                                    view! {
                                        <div class="server-card failed">
                                            <span class="server-card-head"><span class="server-cross" aria-hidden="true">"\u{d7}"</span><b>"Failed"</b></span>
                                            <span class="server-error">{c.error.clone().unwrap_or_default()}</span>
                                            {missing.into_iter().map(|name| {
                                                let target = name.clone();
                                                view! { <button type="button" class="link-button" on:click=move |_| open_secret.run(target.clone())>{format!("Set {name} in Settings \u{203a} Secrets")}</button> }
                                            }).collect_view()}
                                        </div>
                                    }
                                    .into_any()
                                }
                                None => {
                                    let missing = missing.clone();
                                    view! {
                                        <div class="server-card">
                                            <span class="server-card-head"><span class="server-dot" aria-hidden="true"></span><b>"Not connected yet"</b></span>
                                            <span>"Connects on first use, when an agent or plan calls one of its tools."</span>
                                            {missing.into_iter().map(|name| {
                                                let target = name.clone();
                                                view! {
                                                    <span class="server-needs">
                                                        <code>{format!("${{{name}}}")}</code>" is not set. "
                                                        <button type="button" class="link-button" on:click=move |_| open_secret.run(target.clone())>"Set it in Settings \u{203a} Secrets"</button>
                                                    </span>
                                                }
                                            }).collect_view()}
                                            <Button on_click=connect>{move || if busy.get() { "Connecting\u{2026}" } else { "Test now" }}</Button>
                                        </div>
                                    }
                                    .into_any()
                                }
                            }}
                        </section>
                        <ServerConfig server=server.clone() secrets open_secret />
                        {move || connection.get().filter(|c| c.error.is_none()).map(|c| {
                            let total = c.tools.len();
                            let shown: Vec<ToolInfo> = if all.get() { c.tools.clone() } else { c.tools.iter().take(SERVER_PREVIEW).cloned().collect() };
                            let hidden = total - shown.len();
                            view! {
                                <section class="overview-section">
                                    <h2 class="page-section">{format!("Tools \u{b7} {total}")}</h2>
                                    <div class="tool-table">
                                        <table class="table server-tools">
                                            <thead><tr>
                                                <th scope="col">"Tool"</th>
                                                <th scope="col">"Description"</th>
                                                <th scope="col"><span class="visually-hidden">"Access"</span></th>
                                                <th scope="col" class="nowrap">"Used by"</th>
                                                <th scope="col"><span class="visually-hidden">"Try"</span></th>
                                            </tr></thead>
                                            <tbody>
                                                {shown.into_iter().map(|tool| {
                                                    let users = used_by(&tool.name, &agents.agents.get_untracked());
                                                    let using = plans_using(&tool.name, &plans.browse.get_untracked().plans);
                                                    let target = tool.name.clone();
                                                    let open = Selection::Tool(tool.name.clone());
                                                    view! {
                                                        <tr>
                                                            <td class="nowrap">
                                                                <button type="button" class="server-tool kind-tool" title=tool.name.clone() on:click=move |_| state.select(open.clone())>
                                                                    <TypeIcon kind=Kind::Tool size=12 />
                                                                    <span>{tool.name.clone()}</span>
                                                                </button>
                                                            </td>
                                                            <td><span class="clamp" title=tool.description.clone()>{tool.description.clone()}</span></td>
                                                            <td class="nowrap">{match tool.read_only { Some(true) => "read-only", Some(false) => "writes", None => "" }}</td>
                                                            <td>
                                                                {if users.is_empty() && using.is_empty() {
                                                                    view! { <span class="tool-none">"\u{2014}"</span> }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <span class="chips">
                                                                            {users.into_iter().map(|name| view! { <Chip kind=Kind::Agent name /> }).collect_view()}
                                                                            {using.into_iter().map(|name| view! { <Chip kind=Kind::Plan name /> }).collect_view()}
                                                                        </span>
                                                                    }
                                                                    .into_any()
                                                                }}
                                                            </td>
                                                            <td>
                                                                <button type="button" class="ds-button secondary small" on:click=move |_| state.trial.set(Some(target.clone()))>"Try"</button>
                                                            </td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                    {(hidden > 0).then(|| view! {
                                        <div><Button on_click=Callback::new(move |_| all.set(true))>{format!("Show {hidden} more")}</Button></div>
                                    })}
                                </section>
                            }
                        })}
                    </div>
                </div>
            }
        })
    }
}

fn secret_badge(secrets: SecretsState, name: &str) -> Option<(&'static str, String)> {
    secrets
        .view
        .get()
        .secrets
        .iter()
        .find(|secret| secret.name == name)
        .and_then(|secret| badges(secret).into_iter().next())
        .map(|badge| (badge.tone, badge.text))
}

#[component]
fn SecretNote(
    name: String,
    secrets: SecretsState,
    open_secret: Callback<String>,
    #[prop(optional)] long: bool,
) -> impl IntoView {
    let target = name.clone();
    let shown = name.clone();
    view! {
        <span class="secret-ref">
            {long.then(|| view! { <code>{shown.clone()}</code> })}
            {move || secret_badge(secrets, &name).map(|(tone, text)| view! { <span class=format!("secret-badge {tone}")>{text}</span> })}
            {long.then(|| view! { <span class="muted">"resolved without writing the value to config"</span> })}
            <button type="button" class="link-button" on:click=move |_| open_secret.run(target.clone())>
                {if long { "Manage in Settings \u{203a} Secrets" } else { "Secrets" }}
            </button>
        </span>
    }
}

#[component]
fn ServerConfig(
    server: McpServerInfo,
    secrets: SecretsState,
    open_secret: Callback<String>,
) -> impl IntoView {
    let http = server.transport == "http";
    let pairs = if http {
        server.headers.clone()
    } else {
        server.env.clone()
    };
    view! {
        <section class="overview-section">
            <h2 class="page-section">"Config"</h2>
            <dl class="detail-facts tool-facts">
                <dt>"transport"</dt>
                <dd>{if http { "HTTP" } else { "stdio" }}</dd>
                <dt>{if http { "url" } else { "command" }}</dt>
                <dd class="mono">{server.target.clone()}</dd>
                {(!pairs.is_empty()).then(|| view! {
                    <dt>{if http { "headers" } else { "env" }}</dt>
                    <dd class="server-pairs">
                        {pairs.into_iter().map(|(key, value)| {
                            let refs = secret_refs(&value);
                            view! {
                                <span class="server-pair">
                                    <span class="mono">{format!("{key} = {value}")}</span>
                                    {refs.into_iter().map(|name| view! { <SecretNote name secrets open_secret /> }).collect_view()}
                                </span>
                            }
                        }).collect_view()}
                    </dd>
                })}
                {server.saved_in.clone().map(|path| view! {
                    <dt>"saved in"</dt>
                    <dd><span class="mono">{path}</span>{if server.everywhere { " \u{b7} everywhere" } else { " \u{b7} this project" }}</dd>
                })}
                {server.description.clone().map(|description| view! {
                    <dt>"description"</dt>
                    <dd>{description}</dd>
                })}
                {server.filtered.then(|| view! {
                    <dt>"tools"</dt>
                    <dd>"Some of its tools are included or excluded in config."</dd>
                })}
            </dl>
        </section>
    }
}

#[component]
fn AddServer(
    state: ToolsState,
    secrets: SecretsState,
    open_secret: Callback<String>,
) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let http = RwSignal::new(true);
    let target = RwSignal::new(String::new());
    let pairs = RwSignal::new(vec![(String::new(), String::new())]);
    let everywhere = RwSignal::new(false);
    let problem = RwSignal::new(None::<String>);
    let previous = state.selected.get_untracked();
    let draft = move || {
        let (command, args) = split_command(&target.get());
        let rows: Vec<(String, String)> = pairs
            .get()
            .into_iter()
            .filter(|(key, _)| !key.trim().is_empty())
            .collect();
        let description = Some(description.get()).filter(|d| !d.trim().is_empty());
        if http.get() {
            NewMcpServer {
                name: name.get().trim().to_string(),
                url: Some(target.get().trim().to_string()),
                description,
                headers: rows,
                everywhere: everywhere.get(),
                ..NewMcpServer::default()
            }
        } else {
            NewMcpServer {
                name: name.get().trim().to_string(),
                command,
                args,
                description,
                env: rows,
                everywhere: everywhere.get(),
                ..NewMcpServer::default()
            }
        }
    };
    let add = move |_: ()| {
        let server = draft();
        let added = server.name.clone();
        spawn_local(async move {
            match ipc::add_mcp_server(&server).await {
                Ok(catalog) => {
                    state.set_catalog(catalog);
                    state.select(Selection::Server(added.clone()));
                    state.connect(added);
                }
                Err(message) => problem.set(Some(message)),
            }
        });
    };
    let cancel = move |_: ()| match previous.clone() {
        Some(Selection::AddServer) | None => state.selected.set(None),
        Some(other) => state.selected.set(Some(other)),
    };
    let save_path = move || {
        let catalog = state.catalog.get();
        if everywhere.get() {
            catalog.global_config
        } else {
            catalog.project_config
        }
    };
    let refs = move || {
        let mut found: Vec<String> = Vec::new();
        for (_, value) in pairs.get() {
            for name in secret_refs(&value) {
                if !found.contains(&name) {
                    found.push(name);
                }
            }
        }
        found
    };
    view! {
        <header class="tool-head">
            <h1 class="form-heading">"Connect an MCP server"</h1>
        </header>
        <div class="tool-body">
            <form class="connect-form" on:submit=move |event| { event.prevent_default(); add(()); }>
                <div class="connect-field">
                    <label for="mcp-name">"Name"</label>
                    <input id="mcp-name" class="mono" placeholder="linear" prop:value=move || name.get() on:input=move |event| name.set(event_target_value(&event)) />
                    <span class="hint">{move || {
                        let shown = name.get();
                        let shown = if shown.trim().is_empty() { "<name>".to_string() } else { shown.trim().to_string() };
                        format!("Its tools appear as {shown}__<tool>.")
                    }}</span>
                </div>
                <div class="connect-field">
                    <label for="mcp-desc">"Description (optional)"</label>
                    <input id="mcp-desc" prop:value=move || description.get() on:input=move |event| description.set(event_target_value(&event)) />
                    <span class="hint">"Helps agents and the planner choose its tools."</span>
                </div>
                <fieldset class="connect-set">
                    <legend>"Transport"</legend>
                    <div class="segmented radio" role="radiogroup" aria-label="Transport">
                        <label class:checked=move || !http.get()>
                            <input type="radio" name="transport" prop:checked=move || !http.get() on:change=move |_| { http.set(false); pairs.set(vec![(String::new(), String::new())]); } />
                            "stdio command"
                        </label>
                        <label class:checked=move || http.get()>
                            <input type="radio" name="transport" prop:checked=move || http.get() on:change=move |_| { http.set(true); pairs.set(vec![(String::new(), String::new())]); } />
                            "HTTP URL"
                        </label>
                    </div>
                    <span class="hint">{move || if http.get() {
                        "HTTP connects to a server that is already running."
                    } else {
                        "stdio asks for a command, args and env; graph starts the server itself."
                    }}</span>
                </fieldset>
                <div class="connect-field">
                    <label for="mcp-target">{move || if http.get() { "URL" } else { "Command" }}</label>
                    <input
                        id="mcp-target"
                        class="mono"
                        placeholder=move || if http.get() { "https://mcp.example.com/mcp" } else { "npx -y @modelcontextprotocol/server-everything" }
                        prop:value=move || target.get()
                        on:input=move |event| target.set(event_target_value(&event))
                    />
                </div>
                <fieldset class="connect-set">
                    <legend>{move || if http.get() { "Headers" } else { "Environment" }}</legend>
                    {move || pairs.get().into_iter().enumerate().map(|(index, (key, value))| {
                        let key_label = if http.get_untracked() { "Header name" } else { "Variable name" };
                        let value_label = if http.get_untracked() { "Header value" } else { "Variable value" };
                        view! {
                            <div class="connect-pair">
                                <input class="mono" aria-label=key_label placeholder=if http.get_untracked() { "Authorization" } else { "API_KEY" } prop:value=key on:input=move |event| {
                                    let text = event_target_value(&event);
                                    pairs.update(|all| all[index].0 = text);
                                } />
                                <input class="mono" aria-label=value_label placeholder=if http.get_untracked() { "Bearer ${API_KEY}" } else { "${API_KEY}" } prop:value=value on:input=move |event| {
                                    let text = event_target_value(&event);
                                    pairs.update(|all| all[index].1 = text);
                                } />
                            </div>
                        }
                    }).collect_view()}
                    {move || refs().into_iter().map(|name| view! { <SecretNote name secrets open_secret long=true /> }).collect_view()}
                    <div>
                        <button type="button" class="ds-button secondary" on:click=move |_| pairs.update(|all| all.push((String::new(), String::new())))>
                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                                <path d="M12 5v14M5 12h14" />
                            </svg>
                            {move || if http.get() { "Add header" } else { "Add variable" }}
                        </button>
                    </div>
                    <span class="hint">"Write secrets as ${NAME}. graph reads the environment first, then the credential store."</span>
                </fieldset>
                <fieldset class="connect-set">
                    <legend>"Save to"</legend>
                    <div class="connect-scopes">
                        <label class="connect-scope" class:checked=move || !everywhere.get()>
                            <input type="radio" name="mcp-scope" prop:checked=move || !everywhere.get() on:change=move |_| everywhere.set(false) />
                            <span><b>"This project"</b><span class="mono">{move || state.catalog.get().project_config}</span></span>
                        </label>
                        <label class="connect-scope" class:checked=move || everywhere.get()>
                            <input type="radio" name="mcp-scope" prop:checked=move || everywhere.get() on:change=move |_| everywhere.set(true) />
                            <span><b>"Everywhere"</b><span class="mono">{move || state.catalog.get().global_config}</span></span>
                        </label>
                    </div>
                </fieldset>
                <div class="connect-field">
                    <span class="connect-label">{move || format!("Adds to {}", save_path())}</span>
                    <pre class="tool-json connect-preview">{move || toml_preview(&draft())}</pre>
                </div>
                {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
                <div class="row-actions">
                    <button type="submit" class="ds-button primary large">"Connect and test"</button>
                    <Button on_click=Callback::new(cancel)>"Cancel"</Button>
                </div>
            </form>
        </div>
    }
}

#[component]
pub fn ToolDetail(state: ToolsState) -> impl IntoView {
    move || {
        match state.trial_tool() {
            Some(tool) => view! { <TryPane tool /> }.into_any(),
            None => match state.selected.get() {
                Some(Selection::Server(_)) => view! {
                    <section class="try-pane" aria-label="Try a tool">
                        <div class="try-head"><h2>"Try"</h2></div>
                        <p class="hint">"Test the connection to list this server's tools and try one."</p>
                    </section>
                }
                .into_any(),
                _ => ().into_any(),
            },
        }
    }
}

#[component]
fn TryPane(tool: ToolInfo) -> impl IntoView {
    let fields = ask::fields(&tool.input_schema);
    let schema = shapes::fields(&tool.input_schema);
    let values = RwSignal::new(
        fields
            .iter()
            .map(|f| (f.name.clone(), String::new()))
            .collect::<Vec<_>>(),
    );
    let result = RwSignal::new(None::<TryResult>);
    let problem = RwSignal::new(None::<String>);
    let running = RwSignal::new(false);
    let name = tool.name.clone();
    let run_fields = fields.clone();
    let run = move || {
        let input = match ask::answer(&run_fields, &values.get_untracked()) {
            Ok(input) => input,
            Err(message) => {
                problem.set(Some(message));
                return;
            }
        };
        problem.set(None);
        running.set(true);
        let name = name.clone();
        spawn_local(async move {
            match ipc::try_tool(&name, input).await {
                Ok(outcome) => result.set(Some(outcome)),
                Err(message) => problem.set(Some(message)),
            }
            running.set(false);
        });
    };
    let read_only = tool.read_only == Some(true);
    let line_name = tool.name.clone();
    view! {
        <section class="try-pane" aria-label="Try the tool">
            <div class="try-head">
                <h2>"Try"</h2>
                <span>"form built from input_schema"</span>
            </div>
            {(!read_only).then(|| view! { <p class="hint">"This tool isn't marked read-only, so trying it may change things outside graph."</p> })}
            <form class="try-fields" on:submit=move |event| { event.prevent_default(); run(); }>
                {fields.into_iter().map(|field| {
                    let key = field.name.clone();
                    let set = move |text: String| values.update(|values| {
                        if let Some(entry) = values.iter_mut().find(|(n, _)| *n == key) {
                            entry.1 = text;
                        }
                    });
                    let about = schema.iter().find(|s| s.name == field.name).cloned().unwrap_or_default();
                    let id = format!("try-{}", field.name);
                    let checkbox = field.kind == ask::FieldKind::Boolean;
                    view! {
                        <div class="try-field">
                            <label for=id.clone()>
                                <span class="mono">{field.name.clone()}</span>
                                <span class="try-type">{format!("{}{}", about.typ, if field.required { " \u{b7} required" } else { "" })}</span>
                            </label>
                            {if checkbox {
                                view! { <input id=id type="checkbox" on:change=move |event| set(event_target_checked(&event).to_string()) /> }.into_any()
                            } else {
                                view! { <input id=id class="mono" on:input=move |event| set(event_target_value(&event)) /> }.into_any()
                            }}
                            {(!about.description.is_empty()).then(|| view! { <span class="hint">{about.description.clone()}</span> })}
                        </div>
                    }
                }).collect_view()}
                <button type="submit" class="ds-button primary try-run" disabled=move || running.get()>
                    {move || if running.get() { "Running" } else { "Run" }}
                    <span class="mono">{tool.name.clone()}</span>
                </button>
            </form>
            {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
            {move || result.get().map(|outcome| view! {
                <div class="try-status">
                    <span class=if outcome.is_error { "try-badge error" } else { "try-badge ok" }>{if outcome.is_error { "error" } else { "ok" }}</span>
                    <span class="muted">{duration(outcome.millis)}</span>
                </div>
                <pre class="tool-json">{outcome.output.clone()}</pre>
            })}
            <div class="try-terminal">
                <span class="muted">"Same call from the terminal"</span>
                <code>{move || terminal(&line_name, &values.get())}</code>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_switch_to_seconds_at_one_second() {
        assert_eq!(duration(38), "38 ms");
        assert_eq!(duration(1400), "1.4 s");
    }

    #[test]
    fn limits_name_access_and_timeout() {
        let mut tool = ToolInfo {
            name: "user__changelog_section".into(),
            short: "changelog_section".into(),
            description: String::new(),
            group: ToolGroup::User,
            owner: "User".into(),
            official: false,
            read_only: Some(true),
            input_schema: serde_json::json!({"type": "object"}),
            output_schema: None,
            path: None,
            runs: Some(loon_dive_ipc::ToolRuns {
                kind: "exec".into(),
                timeout_secs: Some(10),
                ..Default::default()
            }),
            yaml: None,
        };
        assert_eq!(limits(&tool), "read-only \u{b7} 10 s timeout");
        tool.read_only = None;
        tool.runs = None;
        assert_eq!(limits(&tool), "not marked read-only");
    }
}
