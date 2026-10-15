use crate::agents::list::AgentList;
use crate::agents::AgentsState;
use crate::app::PaneButton;
use crate::chats::list::ThreadList;
use crate::chats::ChatState;
use crate::packs::page::PackList;
use crate::packs::PacksState;
use crate::plans::list::PlanList;
use crate::plans::PlansState;
use crate::section::Section;
use crate::shell::activity::ActivityIndicator;
use crate::shell::icons::SectionIcon;
use crate::shell::panes::Pane;
use crate::shell::switcher::WorkspaceSwitcher;
use crate::tools::list::ToolList;
use crate::tools::ToolsState;
use leptos::prelude::*;
use loon_dive_ipc::{ActivityItem, WorkspaceState};

#[component]
pub fn Nav(
    current: RwSignal<Section>,
    workspace: RwSignal<Option<WorkspaceState>>,
    activity: RwSignal<Vec<ActivityItem>>,
    chats: ChatState,
    agents: AgentsState,
    plans: PlansState,
    tools: ToolsState,
    packs: PacksState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
    on_hide: Callback<()>,
) -> impl IntoView {
    view! {
        <nav class="nav" aria-label="Main">
            <WorkspaceSwitcher workspace />
            <div class="nav-items">
                {Section::PRIMARY
                    .into_iter()
                    .map(|section| view! { <NavItem section current /> })
                    .collect_view()}
            </div>
            {move || match current.get() {
                Section::Chats => view! { <ThreadList state=chats start_draft /> }.into_any(),
                Section::Agents => view! { <AgentList state=agents /> }.into_any(),
                Section::Plans => view! { <PlanList state=plans /> }.into_any(),
                Section::Tools => view! { <ToolList state=tools /> }.into_any(),
                Section::Packs => view! { <PackList state=packs /> }.into_any(),
                _ => view! { <div class="nav-spacer"></div> }.into_any(),
            }}
            <ActivityIndicator items=activity />
            <NavItem section=Section::Settings current />
            <PaneButton pane=Pane::Left shown=true on_click=on_hide />
        </nav>
    }
}

#[component]
fn NavItem(section: Section, current: RwSignal<Section>) -> impl IntoView {
    view! {
        <button
            type="button"
            class="nav-item"
            aria-current=move || (current.get() == section).then_some("page")
            on:click=move |_| current.set(section)
        >
            <SectionIcon section />
            {section.label()}
        </button>
    }
}
