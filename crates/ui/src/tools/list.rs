use super::{Selection, ToolsState};
use crate::ds::icons::{GlyphIcon, OfficialBadge, TypeIcon};
use crate::ds::state::Glyph;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::ToolGroup;

#[component]
pub fn ToolList(state: ToolsState) -> impl IntoView {
    let row = move |name: String, label: String, official: bool| {
        let selection = Selection::Tool(name.clone());
        let selected = {
            let selection = selection.clone();
            move || state.selected.get().as_ref() == Some(&selection)
        };
        view! {
            <button
                type="button"
                class="side-row"
                class:selected=selected
                title=name.clone()
                on:click=move |_| state.selected.set(Some(selection.clone()))
            >
                <TypeIcon kind=Kind::Tool size=15 />
                <span class="side-name">{label}</span>
                {official.then(|| view! { <OfficialBadge /> })}
            </button>
        }
    };
    let group = move |group: ToolGroup, label: &'static str| {
        let members = move || {
            state
                .catalog
                .get()
                .tools
                .into_iter()
                .filter(|t| t.group == group)
                .collect::<Vec<_>>()
        };
        view! {
            <Show when=move || !members().is_empty()>
                <div class="side-group">{label}</div>
                {move || members().into_iter().map(|tool| {
                    let label = if tool.group == ToolGroup::Pack { format!("{} · {}", tool.owner, tool.short) } else { tool.short.clone() };
                    row(tool.name.clone(), label, tool.official)
                }).collect_view()}
            </Show>
        }
    };
    view! {
        <div class="side-list">
            {group(ToolGroup::User, "User")}
            {group(ToolGroup::Pack, "Packs")}
            <div class="side-group side-group-action">
                <span>"MCP servers"</span>
                <button
                    type="button"
                    class="icon-button"
                    aria-label="Connect MCP server"
                    title="Connect MCP server"
                    on:click=move |_| state.selected.set(Some(Selection::AddServer))
                >
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
            </div>
            {move || state.catalog.get().servers.into_iter().map(|server| {
                let selection = Selection::Server(server.name.clone());
                let selected = {
                    let selection = selection.clone();
                    move || state.selected.get().as_ref() == Some(&selection)
                };
                let name = server.name.clone();
                let tools = move || state.connections.get().get(&name).map(|c| c.tools.clone()).unwrap_or_default();
                view! {
                    <button
                        type="button"
                        class="side-row"
                        class:selected=selected
                        title=server.target.clone()
                        on:click=move |_| state.selected.set(Some(selection.clone()))
                    >
                        <svg class="server-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                            <rect x="3" y="4" width="18" height="7" rx="2" />
                            <rect x="3" y="13" width="18" height="7" rx="2" />
                        </svg>
                        <span class="side-name">{server.name.clone()}</span>
                        {(!server.missing.is_empty()).then(|| view! { <GlyphIcon glyph=Glyph::Warn /> })}
                    </button>
                    <div class="side-nested">
                        {move || tools().into_iter().map(|tool| row(tool.name.clone(), tool.short.clone(), false)).collect_view()}
                    </div>
                }
            }).collect_view()}
            {group(ToolGroup::Builtin, "Built-in")}
        </div>
    }
}
