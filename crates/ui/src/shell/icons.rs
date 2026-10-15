use crate::ds::icons::{Tone, TypeIcon};
use crate::ds::Kind;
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
        Section::Agents => view! { <TypeIcon kind=Kind::Agent size=18 tone=Tone::Plain /> }.into_any(),
        Section::Plans => view! { <TypeIcon kind=Kind::Plan size=18 tone=Tone::Plain /> }.into_any(),
        Section::Tools => view! { <TypeIcon kind=Kind::Tool size=18 tone=Tone::Plain /> }.into_any(),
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
