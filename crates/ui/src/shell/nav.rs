use crate::section::Section;
use crate::shell::icons::SectionIcon;
use crate::shell::switcher::WorkspaceSwitcher;
use leptos::prelude::*;
use loon_dive_ipc::WorkspaceState;

#[component]
pub fn Nav(
    current: RwSignal<Section>,
    workspace: RwSignal<Option<WorkspaceState>>,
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
            <div class="nav-spacer"></div>
            <NavItem section=Section::Settings current />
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
