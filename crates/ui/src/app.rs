use crate::agents::detail::AgentDetail;
use crate::agents::page::AgentPage;
use crate::agents::AgentsState;
use crate::chats::page::ChatPage;
use crate::chats::ChatState;
use crate::ds::gallery::Gallery;
use crate::ipc;
use crate::plans::page::{PlanDetail, PlanPage};
use crate::plans::PlansState;
use crate::section::Section;
use crate::shell::activity::ActivityPanel;
use crate::shell::icons::PaneIcon;
use crate::shell::nav::Nav;
use crate::shell::palette::{self, Palette, PaletteEntry, PaletteOverlay};
use crate::shell::panes::{self, Pane};
use crate::theme::{self, CHOICES};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{ActivityItem, Settings, ThemeChoice, WorkspaceState, WorkspaceStatus};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

#[component]
pub fn App() -> impl IntoView {
    let current = RwSignal::new(Section::default());
    let workspace = RwSignal::new(None::<WorkspaceState>);
    let settings = RwSignal::new(Settings::default());
    let os_dark = RwSignal::new(false);
    let ready = RwSignal::new(false);
    let activity = RwSignal::new(Vec::<ActivityItem>::new());
    let palette = Palette::new();
    let chats = ChatState::new();
    let agents = AgentsState::new();
    let plans = PlansState::new();
    Effect::new(move |previous: Option<Option<String>>| {
        let root = workspace.get().map(|state| state.current.root);
        if root.is_some() && previous.flatten() != root {
            chats.reload();
            agents.reload();
            plans.reload();
        }
        root
    });
    palette.register(
        Section::PRIMARY
            .into_iter()
            .chain([Section::Settings])
            .map(|section| PaletteEntry {
                label: section.label().to_string(),
                detail: "Section".to_string(),
                action: Callback::new(move |_| current.set(section)),
            }),
    );
    if cfg!(debug_assertions) {
        palette.register([PaletteEntry {
            label: Section::DesignSystem.label().to_string(),
            detail: "Dev builds".to_string(),
            action: Callback::new(move |_| current.set(Section::DesignSystem)),
        }]);
    }

    spawn_local(async move {
        if let Ok(state) = ipc::workspace_state().await {
            workspace.set(Some(state));
        }
    });
    spawn_local(async move {
        if let Ok(saved) = ipc::app_settings().await {
            settings.set(saved);
        }
        request_animation_frame(move || ready.set(true));
    });
    spawn_local(async move {
        if let Ok(items) = ipc::activity().await {
            activity.set(items);
        }
        ipc::listen("activity", move |items: Vec<ActivityItem>| {
            activity.set(items)
        })
        .await;
    });
    watch_os_theme(os_dark);

    Effect::new(move |_| {
        let resolved = theme::resolve(settings.get().theme, os_dark.get());
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-theme", resolved.attribute());
        }
    });

    let save = move |next: Settings| {
        settings.set(next.clone());
        spawn_local(async move {
            let _ = ipc::update_settings(&next).await;
        });
    };
    let toggle = move |pane: Pane| save(panes::toggle(&settings.get_untracked(), pane));

    let _shortcuts = window_event_listener(leptos::ev::keydown, move |event| {
        if palette::is_shortcut(
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
            &event.code(),
        ) {
            event.prevent_default();
            palette.open.update(|open| *open = !*open);
            return;
        }
        if let Some(pane) = panes::shortcut(
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
            &event.code(),
        ) {
            event.prevent_default();
            toggle(pane);
        }
    });

    let left = move || settings.get().left_pane;
    let right = move || settings.get().right_pane;
    let problems = move || match workspace.get().map(|state| state.status) {
        Some(WorkspaceStatus::Failed { problems }) => Some(problems),
        _ => None,
    };

    view! {
        <div class="shell" class:ready=move || ready.get()>
            <div class="pane-slot left" class:collapsed=move || !left() inert=move || !left()>
                <Nav current workspace activity chats agents plans on_hide=Callback::new(move |_| toggle(Pane::Left)) />
            </div>
            <main class="main">
                {move || match (problems(), current.get()) {
                    (Some(problems), _) => view! { <ConfigProblems problems /> }.into_any(),
                    (None, Section::DesignSystem) => view! { <Gallery /> }.into_any(),
                    (None, Section::Chats) => view! { <ChatPage state=chats /> }.into_any(),
                    (None, Section::Plans) => view! { <PlanPage state=plans /> }.into_any(),
                    (None, Section::Agents) => view! {
                        <AgentPage
                            state=agents
                            start_thread=Callback::new(move |name: String| {
                                chats.new_chat();
                                chats.agent.set(name);
                                current.set(Section::Chats);
                            })
                        />
                    }
                    .into_any(),
                    (None, Section::Settings) => view! {
                        <SettingsPage settings save=Callback::new(save) />
                    }
                    .into_any(),
                    (None, section) => view! {
                        <div class="placeholder">
                            <h1>{section.label()}</h1>
                            <span>{section.summary()}</span>
                        </div>
                    }
                    .into_any(),
                }}
                <Show when=move || !left()>
                    <PaneButton pane=Pane::Left shown=false on_click=Callback::new(move |_| toggle(Pane::Left)) />
                </Show>
                <Show when=move || !right()>
                    <PaneButton pane=Pane::Right shown=false on_click=Callback::new(move |_| toggle(Pane::Right)) />
                </Show>
            </main>
            <div class="pane-slot right" class:collapsed=move || !right() inert=move || !right()>
                <aside class="detail" aria-label="Detail panel">
                    {move || match current.get() {
                        Section::Agents => view! { <AgentDetail state=agents /> }.into_any(),
                        Section::Plans => view! { <PlanDetail state=plans agents /> }.into_any(),
                        _ => view! { <ActivityPanel /> }.into_any(),
                    }}
                    <PaneButton pane=Pane::Right shown=true on_click=Callback::new(move |_| toggle(Pane::Right)) />
                </aside>
            </div>
            <PaletteOverlay palette />
        </div>
    }
}

fn watch_os_theme(os_dark: RwSignal<bool>) {
    let Ok(Some(query)) = window().match_media("(prefers-color-scheme: dark)") else {
        return;
    };
    os_dark.set(query.matches());
    let watched = query.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || os_dark.set(watched.matches()));
    query.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
}

#[component]
pub fn PaneButton(pane: Pane, shown: bool, on_click: Callback<()>) -> impl IntoView {
    let (label, shortcut) = match pane {
        Pane::Left => ("left sidebar", "⌘B"),
        Pane::Right => ("detail panel", "⌥⌘B"),
    };
    let verb = if shown { "Hide" } else { "Show" };
    let side = match pane {
        Pane::Left => "pane-button left",
        Pane::Right => "pane-button right",
    };
    view! {
        <button
            type="button"
            class=side
            aria-label=format!("{verb} {label}")
            aria-expanded=shown.to_string()
            title=format!("{verb} {label} ({shortcut})")
            on:click=move |_| on_click.run(())
        >
            <PaneIcon pane />
        </button>
    }
}

#[component]
fn SettingsPage(settings: RwSignal<Settings>, save: Callback<Settings>) -> impl IntoView {
    let choose = move |choice: ThemeChoice| {
        let mut next = settings.get_untracked();
        next.theme = choice;
        save.run(next);
    };
    view! {
        <section class="settings">
            <h1>"Settings"</h1>
            <fieldset class="theme-picker">
                <legend>"Theme"</legend>
                <div class="segmented" role="radiogroup" aria-label="Theme">
                    {CHOICES
                        .into_iter()
                        .map(|(choice, label)| view! {
                            <button
                                type="button"
                                role="radio"
                                aria-checked=move || (settings.get().theme == choice).to_string()
                                on:click=move |_| choose(choice)
                            >
                                {label}
                            </button>
                        })
                        .collect_view()}
                </div>
                <p class="hint">"System follows your Mac's appearance. Dark uses the Dimmed palette."</p>
            </fieldset>
        </section>
    }
}

#[component]
fn ConfigProblems(problems: Vec<String>) -> impl IntoView {
    view! {
        <section class="problems" aria-labelledby="problems-title">
            <h1 id="problems-title">"This workspace's config doesn't load"</h1>
            <p>"Fix the problem below, then reopen the workspace. "<code>"graph config check"</code>" in this folder reports the same thing."</p>
            <ul>
                {problems.into_iter().map(|problem| view! { <li><code>{problem}</code></li> }).collect_view()}
            </ul>
        </section>
    }
}
