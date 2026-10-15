use crate::app::PaneButton;
use crate::chats::list::ThreadList;
use crate::chats::ChatState;
use crate::section::Section;
use crate::shell::activity::ActivityIndicator;
use crate::shell::icons::SectionIcon;
use crate::shell::panes::Pane;
use crate::shell::switcher::WorkspaceSwitcher;
use leptos::prelude::*;
use loon_dive_ipc::{ActivityItem, WorkspaceState};

#[component]
pub fn Nav(
    current: RwSignal<Section>,
    workspace: RwSignal<Option<WorkspaceState>>,
    activity: RwSignal<Vec<ActivityItem>>,
    chats: ChatState,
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
            <Show
                when=move || current.get() == Section::Chats
                fallback=|| view! { <div class="nav-spacer"></div> }
            >
                <ThreadList state=chats />
            </Show>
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
