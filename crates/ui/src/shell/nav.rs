use crate::ipc;
use crate::section::Section;
use crate::shell::icons::SectionIcon;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn Nav(current: RwSignal<Section>) -> impl IntoView {
    let version = RwSignal::new(String::new());
    spawn_local(async move {
        if let Ok(info) = ipc::app_info().await {
            version.set(format!("{} {}", info.name, info.version));
        }
    });
    view! {
        <nav class="nav" aria-label="Main">
            <button type="button" class="workspace-button">
                <span class="labels">
                    <b>"Workspace"</b>
                    <span class="path">{move || version.get()}</span>
                </span>
            </button>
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
