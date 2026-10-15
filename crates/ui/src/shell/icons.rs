use crate::section::Section;
use crate::shell::panes::Pane;
use leptos::prelude::*;

#[component]
pub fn SectionIcon(section: Section) -> impl IntoView {
    match section {
        Section::Chats => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z" />
            </svg>
        }
        .into_any(),
        Section::Agents => view! {
            <svg class="icon-agent" width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
                <circle cx="12" cy="7.5" r="4.5" fill="currentColor" />
                <path d="M3.5 21c.8-4.6 4.3-7.5 8.5-7.5s7.7 2.9 8.5 7.5z" fill="currentColor" />
            </svg>
        }
        .into_any(),
        Section::Plans => view! {
            <svg class="icon-plan" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2.5" y="2.5" width="8" height="6.5" rx="1.5" fill="currentColor" />
                <rect x="13.5" y="15" width="8" height="6.5" rx="1.5" fill="currentColor" />
                <path d="M6.5 9v3.5a2 2 0 0 0 2 2h9V15" stroke="currentColor" stroke-width="2.2" />
            </svg>
        }
        .into_any(),
        Section::Tools => view! {
            <svg class="icon-tool" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3.5 17.5a1.8 1.8 0 0 0 2.5 2.5l5.8-5.8a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.3-.6-.6-2.3z" fill="currentColor" stroke="currentColor" stroke-width="1.5" />
            </svg>
        }
        .into_any(),
        Section::Packs => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M21 8l-9-5-9 5 9 5 9-5z" />
                <path d="M3 8v8l9 5 9-5V8" />
                <path d="M12 13v8" />
            </svg>
        }
        .into_any(),
        Section::Settings | Section::DesignSystem => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
                <circle cx="16" cy="7" r="2" />
                <circle cx="10" cy="17" r="2" />
            </svg>
        }
        .into_any(),
    }
}

#[component]
pub fn PaneIcon(pane: Pane) -> impl IntoView {
    match pane {
        Pane::Left => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M9 4v16" />
                <path d="M3.9 5h4.2v14H3.9z" fill="currentColor" stroke="none" />
            </svg>
        }
        .into_any(),
        Pane::Right => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M15 4v16" />
                <path d="M15.9 5h4.2v14h-4.2z" fill="currentColor" stroke="none" />
            </svg>
        }
        .into_any(),
    }
}
