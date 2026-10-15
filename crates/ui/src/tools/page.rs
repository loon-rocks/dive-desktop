use super::{split_command, used_by, Selection, ToolsState};
use crate::agents::AgentsState;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::header::DetailHeader;
use crate::ds::source::Source;
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::tag::Tag;
use crate::ds::Kind;
use crate::ipc;
use crate::shell::ask;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{NewMcpServer, ToolGroup, ToolInfo, TryResult};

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

#[component]
pub fn ToolPage(
    state: ToolsState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    view! {
        <section class="page" aria-label="Tools">
            <div class="page-toolbar">
                <Button variant=Variant::Ghost on_click=Callback::new(move |_| start_draft.run(loon_dive_ipc::DraftStart { kind: Some(loon_dive_ipc::DraftKind::Tool), name: None }))>
                    "Draft a new tool"
                </Button>
            </div>
            {move || state.error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
            {move || match state.selected.get() {
                Some(Selection::Tool(name)) => match state.find(&name) {
                    Some(tool) => view! { <ToolView tool start_draft /> }.into_any(),
                    None => view! { <div class="placeholder"><span>"That tool is no longer in the catalog."</span></div> }.into_any(),
                },
                Some(Selection::Server(name)) => view! { <ServerView state name /> }.into_any(),
                Some(Selection::AddServer) => view! { <AddServer state /> }.into_any(),
                None => view! { <div class="placeholder"><h1>"Tools"</h1><span>"Pick a tool or an MCP server on the left."</span></div> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ToolView(tool: ToolInfo, start_draft: Callback<loon_dive_ipc::DraftStart>) -> impl IntoView {
    let fields = ask::fields(&tool.input_schema);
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
    let run = Callback::new(move |_: ()| {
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
    });
    let read_only = tool.read_only == Some(true);
    view! {
        <header class="page-head">
            <DetailHeader kind=Kind::Tool name=tool.name.clone() source=source(&tool) />
            {if read_only { view! { <Tag text="read-only" /> }.into_any() } else { ().into_any() }}
            {(tool.group == ToolGroup::User).then(|| {
                let short = tool.short.clone();
                view! {
                    <Button on_click=Callback::new(move |_| start_draft.run(loon_dive_ipc::DraftStart { kind: Some(loon_dive_ipc::DraftKind::Tool), name: Some(short.clone()) }))>
                        "Edit in chat"
                    </Button>
                }
            })}
        </header>
        <p class="page-description">{tool.description.clone()}</p>
        <h2 class="page-section">"Inputs"</h2>
        {if fields.is_empty() {
            view! { <p class="muted">"This tool takes no inputs."</p> }.into_any()
        } else {
            view! {
                <table class="table">
                    <thead><tr><th>"Name"</th><th>"Type"</th><th>"Required"</th></tr></thead>
                    <tbody>
                        {fields.iter().map(|field| view! {
                            <tr title=field.title.clone()>
                                <td><code>{field.name.clone()}</code></td>
                                <td>{format!("{:?}", field.kind).to_lowercase()}</td>
                                <td>{if field.required { "yes" } else { "no" }}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            }
            .into_any()
        }}
        <h2 class="page-section">"Try"</h2>
        {(!read_only).then(|| view! { <p class="hint">"This tool isn't marked read-only, so trying it may change things outside graph."</p> })}
        <form class="try-form" on:submit=move |event| { event.prevent_default(); run.run(()); }>
            {fields.into_iter().map(|field| {
                let key = field.name.clone();
                let set = move |text: String| values.update(|values| {
                    if let Some(entry) = values.iter_mut().find(|(n, _)| *n == key) {
                        entry.1 = text;
                    }
                });
                let checkbox = field.kind == ask::FieldKind::Boolean;
                view! {
                    <label class="question-field">
                        <span>{field.name.clone()}{field.required.then_some(" *")}</span>
                        {if checkbox {
                            view! { <input type="checkbox" on:change=move |event| set(event_target_checked(&event).to_string()) /> }.into_any()
                        } else {
                            view! { <input on:input=move |event| set(event_target_value(&event)) /> }.into_any()
                        }}
                    </label>
                }
            }).collect_view()}
            <div>
                <Button variant=Variant::Primary disabled=running.get_untracked() on_click=run>"Run"</Button>
            </div>
        </form>
        {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
        {move || running.get().then(|| view! { <StatusLabel status=Status::Running /> })}
        {move || result.get().map(|outcome| view! {
            <div class="try-result" class:error=outcome.is_error>
                <span class="muted">{format!("{} · {} ms", if outcome.is_error { "error" } else { "result" }, outcome.millis)}</span>
                <pre class="yaml">{outcome.output.clone()}</pre>
            </div>
        })}
    }
}

#[component]
fn ServerView(state: ToolsState, name: String) -> impl IntoView {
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
    let connect = {
        let name = name.clone();
        move |_: ()| state.connect(name.clone())
    };
    let remove = {
        let name = name.clone();
        move |_: ()| {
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
        }
    };
    let busy = {
        let name = name.clone();
        move || state.connecting.get().as_deref() == Some(name.as_str())
    };
    view! {
        {move || info().map(|server| view! {
            <header class="page-head">
                <div class="server-head">
                    <h1>{server.name.clone()}</h1>
                    <span class="muted">{format!("MCP server · {}", server.transport)}</span>
                </div>
                {if server.missing.is_empty() {
                    ().into_any()
                } else {
                    view! { <StatusLabel status=Status::Missing text=format!("{} not set", server.missing.join(", ")) /> }.into_any()
                }}
            </header>
            <code class="server-target">{server.target.clone()}</code>
            {server.description.clone().map(|d| view! { <p class="page-description">{d}</p> })}
            {server.filtered.then(|| view! { <p class="hint">"This server's config includes or excludes some of its tools."</p> })}
        })}
        <div class="row-actions">
            <Button variant=Variant::Primary on_click=Callback::new(connect)>
                {move || if connection.get().is_some() { "Reconnect" } else { "Connect" }}
            </Button>
            <Button variant=Variant::Ghost on_click=Callback::new(remove)>"Remove"</Button>
        </div>
        {move || busy().then(|| view! { <StatusLabel status=Status::Running text="connecting" /> })}
        {move || connection.get().map(|connection| match connection.error {
            Some(error) => view! { <p class="run-error">{error}</p> }.into_any(),
            None => view! {
                <StatusLabel status=Status::Ready text=format!("connected · {} tools", connection.tools.len()) />
                <div class="chips">
                    {connection.tools.into_iter().map(|tool| {
                        let selection = Selection::Tool(tool.name.clone());
                        view! {
                            <button type="button" class="chip-button" on:click=move |_| state.selected.set(Some(selection.clone()))>
                                <Chip kind=Kind::Tool name=tool.short.clone() />
                            </button>
                        }
                    }).collect_view()}
                </div>
            }
            .into_any(),
        })}
    }
}

#[component]
fn AddServer(state: ToolsState) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let http = RwSignal::new(false);
    let target = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);
    let add = move |_: ()| {
        let (command, args) = split_command(&target.get_untracked());
        let server = if http.get_untracked() {
            NewMcpServer {
                name: name.get_untracked().trim().to_string(),
                command: None,
                args: Vec::new(),
                url: Some(target.get_untracked()),
            }
        } else {
            NewMcpServer {
                name: name.get_untracked().trim().to_string(),
                command,
                args,
                url: None,
            }
        };
        let added = server.name.clone();
        spawn_local(async move {
            match ipc::add_mcp_server(&server).await {
                Ok(catalog) => {
                    state.set_catalog(catalog);
                    state.selected.set(Some(Selection::Server(added)));
                }
                Err(message) => problem.set(Some(message)),
            }
        });
    };
    view! {
        <h1 class="form-title">"Connect MCP server"</h1>
        <p class="hint">{move || format!("Adds an [mcp.<name>] entry to {}.", state.catalog.get().config_path)}</p>
        <form class="try-form" on:submit=move |event| { event.prevent_default(); add(()); }>
            <label class="question-field">
                <span>"Name"</span>
                <input placeholder="linear" on:input=move |event| name.set(event_target_value(&event)) />
            </label>
            <div class="segmented" role="radiogroup" aria-label="Transport">
                <button type="button" role="radio" aria-checked=move || (!http.get()).to_string() on:click=move |_| http.set(false)>"Command (stdio)"</button>
                <button type="button" role="radio" aria-checked=move || http.get().to_string() on:click=move |_| http.set(true)>"URL (HTTP)"</button>
            </div>
            <label class="question-field">
                <span>{move || if http.get() { "URL" } else { "Command" }}</span>
                <input
                    placeholder=move || if http.get() { "https://mcp.example.com/mcp" } else { "npx -y @modelcontextprotocol/server-everything" }
                    on:input=move |event| target.set(event_target_value(&event))
                />
            </label>
            <div><Button variant=Variant::Primary on_click=Callback::new(add)>"Add server"</Button></div>
        </form>
        {move || problem.get().map(|message| view! { <p class="run-error">{message}</p> })}
        <p class="hint">"Secrets in env or headers go in config as ${NAME}; set them in Settings."</p>
    }
}

#[component]
pub fn ToolDetail(state: ToolsState, agents: AgentsState) -> impl IntoView {
    view! {
        {move || match state.selected.get() {
            Some(Selection::Tool(name)) => state.find(&name).map(|tool| {
                let users = used_by(&tool.name, &agents.agents.get());
                view! {
                    <section class="detail-panel" aria-label="Tool details">
                        <h2>"Details"</h2>
                        <dl class="facts">
                            <dt>"used by"</dt>
                            <dd class="chips">
                                {if users.is_empty() {
                                    view! { <span class="muted">"no agent"</span> }.into_any()
                                } else {
                                    users.into_iter().map(|name| view! { <Chip kind=Kind::Agent name /> }).collect_view().into_any()
                                }}
                            </dd>
                            <dt>"source"</dt>
                            <dd>{source(&tool).label()}</dd>
                        </dl>
                        {tool.output_schema.clone().map(|schema| view! {
                            <h2>"Output"</h2>
                            <pre class="yaml">{serde_json::to_string_pretty(&schema).unwrap_or_default()}</pre>
                        })}
                    </section>
                }
                .into_any()
            }),
            _ => None,
        }}
    }
}
