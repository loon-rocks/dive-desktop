use crate::agents::list::AgentList;
use crate::agents::AgentsState;
use crate::app::PaneButton;
use crate::chats::list::ThreadList;
use crate::chats::ChatState;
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
    start_draft: Callback<loon_dive_ipc::DraftStart>,
    on_hide: Callback<()>,
) -> impl IntoView {
    view! {
        <nav class="nav" aria-label="Main">
            <div class="titlebar" data-tauri-drag-region></div>
            <WorkspaceSwitcher workspace />
            <div class="nav-items">
                {Section::PRIMARY
                    .into_iter()
                    .map(|section| match section {
                        Section::Chats => view! {
                            <div class="nav-row">
                                <NavItem section current />
                                <button
                                    type="button"
                                    class="icon-button nav-row-action"
                                    aria-label="New chat"
                                    title="New chat"
                                    on:click=move |_| {
                                        chats.new_chat();
                                        current.set(Section::Chats);
                                    }
                                >
                                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                                        <path d="M12 5v14M5 12h14" />
                                    </svg>
                                </button>
                            </div>
                        }
                        .into_any(),
                        Section::Agents => view! {
                            <div class="nav-row">
                                <NavItem section current />
                                <button
                                    type="button"
                                    class="icon-button nav-row-action"
                                    aria-label="New draft"
                                    title="Draft a new agent network"
                                    on:click=move |_| start_draft.run(loon_dive_ipc::DraftStart { kind: None, name: None, thread: None })
                                >
                                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                                        <path d="M12 5v14M5 12h14" />
                                    </svg>
                                </button>
                            </div>
                        }
                        .into_any(),
                        _ => view! { <NavItem section current /> }.into_any(),
                    })
                    .collect_view()}
            </div>
            {move || match current.get() {
                Section::Chats => view! { <ThreadList state=chats start_draft /> }.into_any(),
                Section::Agents => view! { <AgentList state=agents start_draft /> }.into_any(),
                Section::Plans => view! { <PlanList state=plans start_draft /> }.into_any(),
                Section::Tools => view! { <ToolList state=tools start_draft open_packs=Callback::new(move |_| current.set(Section::Packs)) /> }.into_any(),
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
