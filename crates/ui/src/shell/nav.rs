use crate::agents::list::AgentList;
use crate::agents::AgentsState;
use crate::chats::list::SessionList;
use crate::chats::ChatState;
use crate::plans::list::PlanList;
use crate::plans::PlansState;
use crate::section::Section;
use crate::shell::activity::ActivityIndicator;
use crate::shell::icons::SectionIcon;
use crate::shell::switcher::ProjectPicker;
use crate::tools::list::{ToolAddMenu, ToolList};
use crate::tools::ToolsState;
use leptos::prelude::*;
use loon_dive_ipc::{ActivityItem, WorkspaceState};

#[component]
pub fn NavRail(
    current: RwSignal<Section>,
    workspace: RwSignal<Option<WorkspaceState>>,
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] enabled: Signal<bool>,
    toggle: Callback<()>,
) -> impl IntoView {
    view! {
        <nav class="nav-rail" aria-label="Main">
            <div class="titlebar" data-tauri-drag-region></div>
            <ProjectPicker workspace />
            {Section::PRIMARY
                .into_iter()
                .map(|section| view! { <RailItem section current enabled toggle /> })
                .collect_view()}
            <span class="ds-spacer"></span>
            <RailItem section=Section::Settings current enabled toggle />
            <button
                type="button"
                class="rail-item"
                disabled=move || !enabled.get()
                aria-label=move || if open.get() { "Hide left sidebar" } else { "Show left sidebar" }
                title=move || if open.get() { "Hide left sidebar (\u{2318}[)" } else { "Show left sidebar (\u{2318}[)" }
                aria-expanded=move || open.get().to_string()
                on:click=move |_| toggle.run(())
            >
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="3" y="4" width="18" height="16" rx="2"></rect>
                    <path d="M9 4v16"></path>
                    <Show when=move || open.get()>
                        <path d="M3.9 5h4.2v14H3.9z" fill="currentColor" stroke="none"></path>
                    </Show>
                </svg>
            </button>
        </nav>
    }
}

fn new_button(label: &'static str, title: String, on_click: Callback<()>) -> AnyView {
    view! {
        <button
            type="button"
            class="icon-button"
            aria-label=label
            title=title
            on:click=move |_| on_click.run(())
        >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                <path d="M12 5v14M5 12h14" />
            </svg>
        </button>
    }
    .into_any()
}

#[component]
fn RailItem(
    section: Section,
    current: RwSignal<Section>,
    enabled: Signal<bool>,
    toggle: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="rail-item"
            aria-label=section.label()
            title=section.label()
            aria-current=move || (current.get() == section).then_some("page")
            on:click=move |_| {
                if current.get_untracked() != section {
                    current.set(section);
                } else if enabled.get_untracked() {
                    toggle.run(());
                }
            }
        >
            <SectionIcon section />
        </button>
    }
}

#[component]
#[allow(clippy::too_many_arguments)]
pub fn Nav(
    current: RwSignal<Section>,
    workspace: RwSignal<Option<WorkspaceState>>,
    activity: RwSignal<Vec<ActivityItem>>,
    chats: ChatState,
    agents: AgentsState,
    plans: PlansState,
    tools: ToolsState,
    start_draft: Callback<loon_dive_ipc::DraftStart>,
) -> impl IntoView {
    let project = move || {
        workspace
            .get()
            .map(|state| state.current.name)
            .unwrap_or_default()
    };
    let draft = move |kind: loon_dive_ipc::DraftKind| {
        Callback::new(move |_: ()| {
            start_draft.run(loon_dive_ipc::DraftStart {
                kind: Some(kind),
                ..Default::default()
            })
        })
    };
    let action = move || match current.get() {
        Section::Chats => Some(new_button(
            "New chat",
            crate::shell::keys::title("New chat", crate::shell::keys::Command::NewChat),
            Callback::new(move |_| chats.new_chat()),
        )),
        Section::Agents => Some(new_button(
            "Draft a new agent",
            "Draft a new agent".to_string(),
            draft(loon_dive_ipc::DraftKind::Agent),
        )),
        Section::Plans => Some(new_button(
            "Draft a new plan",
            "Draft a new plan".to_string(),
            draft(loon_dive_ipc::DraftKind::Plan),
        )),
        Section::Tools => Some(
            view! {
                <ToolAddMenu
                    state=tools
                    start_draft
                    open_packs=Callback::new(move |_| current.set(Section::Packs))
                />
            }
            .into_any(),
        ),
        _ => None,
    };
    view! {
        <nav class="nav" aria-label="Section">
            <div class="titlebar" data-tauri-drag-region></div>
            <div class="nav-head">
                <span class="nav-heading">
                    <b>{move || current.get().label()}</b>
                    <span class="nav-project">{project}</span>
                </span>
                {action}
            </div>
            {move || match current.get() {
                Section::Chats => view! { <SessionList state=chats start_draft /> }.into_any(),
                Section::Agents => view! { <AgentList state=agents /> }.into_any(),
                Section::Plans => view! { <PlanList state=plans /> }.into_any(),
                Section::Tools => view! { <ToolList state=tools /> }.into_any(),
                _ => view! { <div class="nav-spacer"></div> }.into_any(),
            }}
            <ActivityIndicator items=activity />
        </nav>
    }
}
