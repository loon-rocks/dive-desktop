use super::{count, matches, Selection, ToolsState};
use crate::ds::group::{GroupHead, BUILT_IN};
use crate::ds::icons::{PackName, TypeIcon};
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{DraftKind, DraftStart, Scope, ToolGroup, ToolInfo};
use wasm_bindgen::JsCast;

const PACK_PREVIEW: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Connected,
    Idle,
    Failed,
    SignIn,
}

pub fn pack_rows(tools: &[ToolInfo], selected: Option<&str>, all: bool) -> (Vec<ToolInfo>, usize) {
    if all || tools.len() <= PACK_PREVIEW + 1 {
        return (tools.to_vec(), 0);
    }
    let visible: Vec<ToolInfo> = tools
        .iter()
        .enumerate()
        .filter(|(index, tool)| *index < PACK_PREVIEW || selected == Some(tool.name.as_str()))
        .map(|(_, tool)| tool.clone())
        .collect();
    let hidden = tools.len() - visible.len();
    (visible, hidden)
}

fn reveal(element: &web_sys::Element) {
    let method = js_sys::Reflect::get(element, &"scrollIntoViewIfNeeded".into())
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Function>().ok());
    match method {
        Some(method) => {
            let _ = method.call1(element, &false.into());
        }
        None => element.scroll_into_view_with_bool(false),
    }
}

fn selected_untracked(state: ToolsState, selection: &Selection) -> bool {
    state.selected.get_untracked().as_ref() == Some(selection)
}

#[component]
pub fn ToolList(state: ToolsState) -> impl IntoView {
    let filter = RwSignal::new(String::new());
    let full = RwSignal::new(Vec::<String>::new());
    let filtering = move || !filter.get().trim().is_empty();
    let shown_in = move |group: ToolGroup, scope: Option<Scope>| {
        let text = filter.get();
        state
            .catalog
            .get()
            .tools
            .into_iter()
            .filter(|tool| tool.group == group && matches(tool, &text))
            .filter(|tool| scope.is_none_or(|scope| tool.scope == scope))
            .collect::<Vec<_>>()
    };
    let shown = move |group: ToolGroup| shown_in(group, None);
    let selected_name = move || match state.selected.get() {
        Some(Selection::Tool(name)) => Some(name),
        _ => None,
    };
    let secrets = use_context::<crate::settings::secrets::SecretsState>();
    let needs = move |tool: &ToolInfo| {
        secrets.is_some_and(|secrets| {
            !crate::tools::secrets::missing(tool, &secrets.view.get()).is_empty()
        })
    };
    let row = move |tool: ToolInfo, nested: bool| {
        let warn_tool = tool.clone();
        let selection = Selection::Tool(tool.name.clone());
        let selected = {
            let selection = selection.clone();
            move || state.selected.get().as_ref() == Some(&selection)
        };
        let current = selected.clone();
        let node = NodeRef::<leptos::html::Button>::new();
        let watched = selected.clone();
        Effect::new(move |_| {
            if watched() {
                if let Some(button) = node.get() {
                    reveal(&button);
                }
            }
        });
        view! {
            <button
                node_ref=node
                type="button"
                class="side-row kind-tool"
                class:nested=nested
                class:selected=selected
                aria-current=move || current().then_some("true")
                title=tool.name.clone()
                on:click=move |_| state.select(selection.clone())
            >
                <TypeIcon kind=Kind::Tool size=13 />
                <span class="side-name">{tool.name.clone()}</span>
                {move || needs(&warn_tool).then(|| view! { <span class="side-warn" title="Needs a secret" aria-label="Needs a secret">"!"</span> })}
            </button>
        }
    };
    let open = move |key: &str| filtering() || !state.groups.collapsed(key);
    let flat = move |group: ToolGroup, scope: Option<Scope>, key: &'static str| {
        view! {
            <Show when=move || !shown_in(group, scope).is_empty()>
                <GroupHead
                    groups=state.groups
                    key
                    label=key.to_string()
                    open=Signal::derive(move || open(key))
                    count=Signal::derive(move || shown_in(group, scope).len())
                />
                {move || {
                    let open = open(key);
                    let selected = selected_name();
                    shown_in(group, scope)
                        .into_iter()
                        .filter(|tool| open || selected.as_ref() == Some(&tool.name))
                        .map(|tool| row(tool, false))
                        .collect_view()
                }}
            </Show>
        }
    };
    let packs = move || {
        let mut grouped: Vec<(String, Vec<ToolInfo>)> = Vec::new();
        for tool in shown(ToolGroup::Pack) {
            match grouped.iter_mut().find(|(owner, _)| *owner == tool.owner) {
                Some((_, tools)) => tools.push(tool),
                None => grouped.push((tool.owner.clone(), vec![tool])),
            }
        }
        grouped
    };
    let link = move |name: &str| match state.connections.get().get(name) {
        Some(connection) if connection.error.is_none() => Link::Connected,
        Some(connection) if connection.needs_sign_in.is_some() => Link::SignIn,
        Some(_) => Link::Failed,
        None => Link::Idle,
    };
    let servers = move || {
        let text = filter.get().trim().to_lowercase();
        state
            .catalog
            .get()
            .servers
            .into_iter()
            .filter(|server| {
                text.is_empty()
                    || server.name.contains(&text)
                    || state
                        .connections
                        .get()
                        .get(&server.name)
                        .is_some_and(|c| c.tools.iter().any(|t| matches(t, &text)))
            })
            .collect::<Vec<_>>()
    };
    let nothing = move || {
        filtering()
            && [ToolGroup::User, ToolGroup::Pack, ToolGroup::Builtin]
                .into_iter()
                .all(|group| shown(group).is_empty())
            && servers().is_empty()
    };
    view! {
        <div class="side-section tool-side">
            <input
                id="tool-filter"
                aria-label="Filter tools"
                class="side-filter"
                type="search"
                placeholder="Filter tools"
                prop:value=move || filter.get()
                on:input=move |event| filter.set(event_target_value(&event))
            />
            <div class="side-list">
                {flat(ToolGroup::User, Some(Scope::Project), "This project")}
                {flat(ToolGroup::User, Some(Scope::Global), "Global")}
                <Show when=move || !packs().is_empty()>
                    <GroupHead
                        groups=state.groups
                        key="Packs"
                        label="Packs".to_string()
                        open=Signal::derive(move || open("Packs"))
                        count=Signal::derive(move || shown(ToolGroup::Pack).len())
                    />
                    {move || open("Packs").then(|| packs().into_iter().map(|(pack, tools)| {
                        let total = tools.len();
                        let official = tools.iter().any(|tool| tool.official);
                        let open = {
                            let pack = pack.clone();
                            let tools = tools.clone();
                            move || {
                                let selected = selected_name();
                                filtering()
                                    || state.open_packs.get().contains(&pack)
                                    || tools.iter().any(|tool| Some(&tool.name) == selected.as_ref())
                            }
                        };
                        let toggle = {
                            let pack = pack.clone();
                            move |_| state.open_packs.update(|open| {
                                if open.contains(&pack) {
                                    open.retain(|p| p != &pack);
                                } else {
                                    open.push(pack.clone());
                                }
                            })
                        };
                        let expanded = open.clone();
                        view! {
                            <button type="button" class="side-row side-pack" aria-expanded=move || expanded().to_string() on:click=toggle>
                                <span class="side-name"><PackName name=pack.clone() official /></span>
                                <span class="side-count">{count(total, "tool", "tools")}</span>
                            </button>
                            {move || open().then(|| {
                                let all = filtering() || full.get().contains(&pack);
                                let (visible, hidden) = pack_rows(&tools, selected_name().as_deref(), all);
                                let pack = pack.clone();
                                view! {
                                    {visible.into_iter().map(|tool| row(tool, true)).collect_view()}
                                    {(hidden > 0).then(|| view! {
                                        <button
                                            type="button"
                                            class="side-more"
                                            on:click=move |_| full.update(|full| full.push(pack.clone()))
                                        >
                                            {format!("{hidden} more")}
                                        </button>
                                    })}
                                }
                            })}
                        }
                    }).collect_view())}
                </Show>
                <Show when=move || !servers().is_empty()>
                    <GroupHead
                        groups=state.groups
                        key="MCP servers"
                        label="MCP servers".to_string()
                        open=Signal::derive(move || open("MCP servers"))
                        count=Signal::derive(move || servers().len())
                    />
                    {move || open("MCP servers").then(|| servers().into_iter().map(|server| {
                        let selection = Selection::Server(server.name.clone());
                        let selected = {
                            let selection = selection.clone();
                            move || state.selected.get().as_ref() == Some(&selection)
                        };
                        let current = selected.clone();
                        let name = server.name.clone();
                        let key = format!("mcp:{name}");
                        let tools = {
                            let name = name.clone();
                            move || {
                                let text = filter.get();
                                state
                                    .connections
                                    .get()
                                    .get(&name)
                                    .map(|c| c.tools.iter().filter(|t| matches(t, &text)).cloned().collect::<Vec<_>>())
                                    .unwrap_or_default()
                            }
                        };
                        let open = {
                            let key = key.clone();
                            let tools = tools.clone();
                            let selected = selected.clone();
                            move || {
                                let chosen = selected_name();
                                filtering()
                                    || selected()
                                    || state.open_packs.get().contains(&key)
                                    || tools().iter().any(|tool| Some(&tool.name) == chosen.as_ref())
                            }
                        };
                        let status = {
                            let name = name.clone();
                            move || link(&name)
                        };
                        let note = {
                            let name = name.clone();
                            move || match state.connections.get().get(&name) {
                                Some(connection) if connection.error.is_none() => count(connection.tools.len(), "tool", "tools"),
                                Some(connection) if connection.needs_sign_in.is_some() => "sign in".to_string(),
                                Some(_) => "failed".to_string(),
                                None if state.connecting.get().as_deref() == Some(name.as_str()) => "connecting".to_string(),
                                None => "not connected".to_string(),
                            }
                        };
                        let failed = status.clone();
                        let signing = status.clone();
                        let noted = status.clone();
                        let expanded = open.clone();
                        let node = NodeRef::<leptos::html::Button>::new();
                        let watched = selected.clone();
                        Effect::new(move |_| {
                            if watched() {
                                if let Some(button) = node.get() {
                                    button.scroll_into_view_with_bool(true);
                                }
                            }
                        });
                        let click = {
                            let key = key.clone();
                            let name = name.clone();
                            let open = open.clone();
                            move |_| {
                                if selected_untracked(state, &selection) && open() {
                                    state.open_packs.update(|all| all.retain(|p| p != &key));
                                    state.selected.set(None);
                                    return;
                                }
                                state.open_packs.update(|all| {
                                    if !all.contains(&key) {
                                        all.push(key.clone());
                                    }
                                });
                                state.select(selection.clone());
                                if !state.connections.get_untracked().contains_key(&name) {
                                    state.connect(name.clone());
                                }
                            }
                        };
                        view! {
                            <button
                                node_ref=node
                                type="button"
                                class="side-row side-server"
                                class:selected=selected
                                aria-current=move || current().then_some("true")
                                aria-expanded=move || expanded().to_string()
                                title=server.target.clone()
                                on:click=click
                            >
                                <span
                                    class="server-dot"
                                    class:connected=move || status() == Link::Connected
                                    class:failed=move || failed() == Link::Failed
                                    class:sign-in=move || signing() == Link::SignIn
                                    aria-hidden="true"
                                ></span>
                                <span class="side-name">{server.name.clone()}</span>
                                <span class="side-count" class:sign-in=move || noted() == Link::SignIn>{note}</span>
                            </button>
                            {move || open().then(|| {
                                let tools = tools();
                                let all = filtering() || full.get().contains(&key);
                                let (visible, hidden) = pack_rows(&tools, selected_name().as_deref(), all);
                                let key = key.clone();
                                view! {
                                    {visible.into_iter().map(|tool| row(tool, true)).collect_view()}
                                    {(hidden > 0).then(|| view! {
                                        <button
                                            type="button"
                                            class="side-more"
                                            on:click=move |_| full.update(|full| full.push(key.clone()))
                                        >
                                            {format!("{hidden} more")}
                                        </button>
                                    })}
                                }
                            })}
                        }
                    }).collect_view())}
                </Show>
                {flat(ToolGroup::Builtin, None, BUILT_IN)}
                <Show when=nothing>
                    <p class="sessions-empty">"No tools match."</p>
                </Show>
            </div>
        </div>
    }
}

#[component]
pub fn ToolAddMenu(
    state: ToolsState,
    start_draft: Callback<DraftStart>,
    open_packs: Callback<()>,
) -> impl IntoView {
    let menu = RwSignal::new(false);
    let close = move || menu.set(false);
    view! {
        <div class="add-menu">
            <button
                type="button"
                class="icon-button"
                aria-label="Add a tool"
                title="Add a tool"
                aria-haspopup="menu"
                aria-expanded=move || menu.get().to_string()
                on:click=move |_| menu.update(|open| *open = !*open)
            >
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                    <path d="M12 5v14M5 12h14" />
                </svg>
            </button>
            <Show when=move || menu.get()>
                <div class="add-menu-scrim" on:click=move |_| close()></div>
                <div class="add-menu-list" role="menu" aria-label="Add">
                    <button type="button" role="menuitem" on:click=move |_| {
                        close();
                        start_draft.run(DraftStart { kind: Some(DraftKind::Tool), ..Default::default() });
                    }>
                        <span class="add-menu-title"><TypeIcon kind=Kind::Tool size=12 />"New tool"</span>
                        <span class="add-menu-note">"Draft it in chat with tool_drafter"</span>
                    </button>
                    <button type="button" role="menuitem" on:click=move |_| {
                        close();
                        state.select(Selection::AddServer);
                    }>
                        <span class="add-menu-title">"Connect MCP server"</span>
                        <span class="add-menu-note">"A stdio command or an HTTP URL"</span>
                    </button>
                    <button type="button" role="menuitem" on:click=move |_| {
                        close();
                        open_packs.run(());
                    }>
                        <span class="add-menu-title">"Install a pack\u{2026}"</span>
                        <span class="add-menu-note">"Opens Packs"</span>
                    </button>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> ToolInfo {
        ToolInfo {
            scope: Default::default(),
            name: name.to_string(),
            short: name.to_string(),
            description: String::new(),
            group: ToolGroup::Pack,
            owner: "github".to_string(),
            official: true,
            read_only: Some(true),
            input_schema: serde_json::json!({"type": "object"}),
            output_schema: None,
            path: None,
            runs: None,
            yaml: None,
            secrets: Vec::new(),
        }
    }

    #[test]
    fn long_packs_show_a_preview_that_keeps_the_selection() {
        let tools: Vec<ToolInfo> = (0..12).map(|i| tool(&format!("t{i}"))).collect();
        let (visible, hidden) = pack_rows(&tools, Some("t9"), false);
        let names: Vec<&str> = visible.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["t0", "t1", "t2", "t9"]);
        assert_eq!(hidden, 8);
        assert_eq!(pack_rows(&tools, None, true).1, 0);
        assert_eq!(pack_rows(&tools[..4], None, false).1, 0);
    }
}
