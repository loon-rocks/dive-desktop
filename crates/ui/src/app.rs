use crate::agents::detail::AgentDetail;
use crate::agents::page::AgentPage;
use crate::agents::AgentsState;
use crate::chats::detail::ChatDetail;
use crate::chats::page::ChatPage;
use crate::chats::ChatState;
use crate::chats::{pane_views, PaneView};
use crate::ds::gallery::Gallery;
use crate::ds::rail::{RailIcon, RailView, ViewRail};
use crate::ipc;
use crate::packs::page::{PackDetail, PackPage};
use crate::packs::PacksState;
use crate::plans::page::{PlanDetail, PlanPage};
use crate::plans::PlansState;
use crate::section::Section;
use crate::settings::secrets::{self, SecretDetail, SecretDialog, SecretsState};
use crate::settings::{SettingsPage, Tab};
use crate::shell::nav::{Nav, NavRail};
use crate::shell::palette::{self, Palette, PaletteEntry, PaletteOverlay};
use crate::shell::panes::{self, Pane};
use crate::shell::screenshot::Screenshots;
use crate::shots;
use crate::theme;
use crate::tools::page::{ToolDetail, ToolPage};
use crate::tools::ToolsState;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{ActivityItem, Settings, WorkspaceState, WorkspaceStatus};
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
    let toasts = crate::ds::toast::Toasts::new();
    let screenshots = Screenshots::new(toasts);
    let chats = ChatState::new();
    let agents = AgentsState::new();
    let plans = PlansState::new();
    let tools = ToolsState::new(toasts);
    let removing = crate::remove::Removing::new();
    let packs = PacksState::new();
    let settings_tab = RwSignal::new(Tab::General);
    let secrets = SecretsState::new(toasts);
    provide_context(secrets);
    let models = crate::settings::models::ModelsState::new();
    let themes = theme::ThemesState::new();
    themes.reload();
    provide_context(crate::shell::activity::Answered(RwSignal::new(Vec::new())));
    provide_context(crate::chats::turn::OpenGroups(RwSignal::new(
        std::collections::HashSet::new(),
    )));
    provide_context(crate::ds::link::Opener(Callback::new(
        move |(kind, name): (crate::ds::Kind, String)| match kind {
            crate::ds::Kind::Agent => {
                agents.selected.set(Some(name));
                current.set(Section::Agents);
            }
            crate::ds::Kind::Plan => {
                plans.open(name);
                current.set(Section::Plans);
            }
            crate::ds::Kind::Tool => {
                tools
                    .selected
                    .set(Some(crate::tools::Selection::Tool(name)));
                current.set(Section::Tools);
            }
        },
    )));
    let start_draft = Callback::new(move |start: loon_dive_ipc::DraftStart| {
        chats.start_draft(start);
        current.set(Section::Chats);
    });
    let refresh_items = Callback::new(move |_: ()| {
        chats.reload_agents();
        agents.reload();
        plans.reload();
        tools.reload();
    });
    Effect::new(move |previous: Option<Option<String>>| {
        let root = workspace.get().map(|state| state.current.root);
        if root.is_some() && previous.flatten() != root {
            chats.reload();
            agents.reload();
            plans.reload();
            tools.reload();
            packs.reload();
            packs.load_registry();
        }
        root
    });
    Effect::new(move |_| {
        let mut entries: Vec<PaletteEntry> = Section::PRIMARY
            .into_iter()
            .chain([Section::Settings])
            .map(|section| PaletteEntry {
                label: section.label().to_string(),
                detail: "Section".to_string(),
                action: Callback::new(move |_| current.set(section)),
            })
            .collect();
        entries.push(PaletteEntry {
            label: "Show onboarding".to_string(),
            detail: "Walks through the basics and setup again".to_string(),
            action: Callback::new(move |_| {
                let mut next = settings.get_untracked();
                next.onboarding = crate::onboarding::at(0);
                settings.set(next.clone());
                spawn_local(async move {
                    let _ = ipc::update_settings(&next).await;
                });
            }),
        });
        entries.push(PaletteEntry {
            label: "Take screenshot".to_string(),
            detail: "Saves a PNG of the window".to_string(),
            action: Callback::new(move |_| screenshots.take()),
        });
        entries.push(PaletteEntry {
            label: "Capture snapshot".to_string(),
            detail: "Saves diagnostics to send with a bug report".to_string(),
            action: Callback::new(move |_| {
                screenshots.snapshot(loon_dive_ipc::UiState {
                    section: current.get_untracked().label().to_string(),
                    thread: chats.selected.get_untracked(),
                    agent: agents.selected.get_untracked(),
                    plan: plans.selected.get_untracked(),
                    plan_step: plans.step.get_untracked(),
                    tool: tools
                        .selected
                        .get_untracked()
                        .map(|selection| match selection {
                            crate::tools::Selection::Tool(name) => format!("tool {name}"),
                            crate::tools::Selection::Server(name) => format!("server {name}"),
                            crate::tools::Selection::AddServer => "add server".to_string(),
                        }),
                    sending: chats.sending.get_untracked(),
                    errors: [
                        chats.error.get_untracked(),
                        plans.error.get_untracked(),
                        removing.error.get_untracked(),
                    ]
                    .into_iter()
                    .flatten()
                    .chain(toasts.errors())
                    .collect(),
                    window: window_size(),
                })
            }),
        });
        if cfg!(debug_assertions) {
            entries.push(PaletteEntry {
                label: Section::DesignSystem.label().to_string(),
                detail: "Dev builds".to_string(),
                action: Callback::new(move |_| current.set(Section::DesignSystem)),
            });
        }
        entries.extend(agents.agents.get().into_iter().map(|agent| {
            let name = agent.name.clone();
            PaletteEntry {
                label: agent.name.clone(),
                detail: format!("Agent · {}", agent.source),
                action: Callback::new(move |_| {
                    agents.selected.set(Some(name.clone()));
                    current.set(Section::Agents);
                }),
            }
        }));
        entries.extend(plans.browse.get().plans.into_iter().map(|plan| {
            let id = plan.identifier.clone();
            PaletteEntry {
                label: plan.identifier.clone(),
                detail: format!("Plan · {}", plan.name),
                action: Callback::new(move |_| {
                    plans.open(id.clone());
                    current.set(Section::Plans);
                }),
            }
        }));
        entries.extend(tools.catalog.get().tools.into_iter().map(|tool| {
            let name = tool.name.clone();
            PaletteEntry {
                label: tool.name.clone(),
                detail: "Tool".to_string(),
                action: Callback::new(move |_| {
                    tools
                        .selected
                        .set(Some(crate::tools::Selection::Tool(name.clone())));
                    current.set(Section::Tools);
                }),
            }
        }));
        entries.extend(chats.threads.get().into_iter().map(|thread| {
            let id = thread.id.clone();
            PaletteEntry {
                label: thread.title.clone(),
                detail: format!("Thread · {}", thread.active),
                action: Callback::new(move |_| {
                    chats.open(id.clone());
                    current.set(Section::Chats);
                }),
            }
        }));
        palette.entries.set(entries);
    });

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
    spawn_local(async move {
        ipc::listen(theme::CHANGED, move |_: serde_json::Value| themes.reload()).await;
    });
    spawn_local(async move {
        ipc::listen(PACKS_CHANGED, move |_: serde_json::Value| {
            packs.reload();
            chats.reload_agents();
            agents.reload();
            plans.reload();
            tools.reload();
        })
        .await;
    });
    watch_os_theme(os_dark);
    shots::run(shots::Targets {
        current,
        workspace,
        settings,
        settings_tab,
        palette,
        chats,
        agents,
        plans,
        tools,
        packs,
        secrets,
        models,
        removing,
        groups: use_context(),
    });

    Effect::new(move |_| {
        let current = settings.get();
        let shown = themes.draft.get().unwrap_or_else(|| {
            let mode = theme::resolve(current.theme, os_dark.get()).mode();
            theme::active(&themes.list.get(), &current, mode)
        });
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-theme", shown.mode.label());
            let _ = root.set_attribute("style", &theme::style(&shown));
        }
    });

    Effect::new(move |_| {
        let on_general = current.get() == Section::Settings && settings_tab.get() == Tab::General;
        if !on_general && themes.draft.with_untracked(Option::is_some) {
            themes.draft.set(None);
        }
    });

    let save = move |next: Settings| {
        settings.set(next.clone());
        spawn_local(async move {
            let _ = ipc::update_settings(&next).await;
        });
    };
    let left_has = move || {
        matches!(
            current.get(),
            Section::Chats | Section::Agents | Section::Plans | Section::Tools
        )
    };
    let left = move || settings.get().left_pane && left_has();
    let blank = move || {
        current.get() == Section::Chats
            && problems_free(workspace)
            && crate::chats::start::chat_blank(chats)
    };
    let rail_views = move || -> Vec<RailView> {
        if blank() || !problems_free(workspace) {
            return Vec::new();
        }
        match current.get() {
            Section::Chats => pane_views(&chats.attachments(), chats.editing())
                .into_iter()
                .map(|pane| match pane {
                    PaneView::Network => RailView {
                        key: "network",
                        label: if chats.editing() { "Sketch" } else { "Network" },
                        icon: RailIcon::Network,
                    },
                    PaneView::Items => RailView {
                        key: "items",
                        label: "Items",
                        icon: RailIcon::Items,
                    },
                    PaneView::Evidence => RailView {
                        key: "evidence",
                        label: "Evidence",
                        icon: RailIcon::Evidence,
                    },
                    PaneView::Usage => RailView {
                        key: "usage",
                        label: "Usage",
                        icon: RailIcon::Usage,
                    },
                })
                .collect(),
            Section::Settings
                if settings_tab.get() == Tab::General && themes.draft.with(Option::is_none) =>
            {
                Vec::new()
            }
            Section::Settings if matches!(settings_tab.get(), Tab::Config | Tab::Storage) => {
                Vec::new()
            }
            Section::Settings
                if settings_tab.get() == Tab::Models
                    && models
                        .selected
                        .with(|selected| *selected == crate::settings::models::Selection::None)
                    && !(models.loaded.get() && models.view.with(|view| view.is_empty())) =>
            {
                Vec::new()
            }
            Section::DesignSystem => Vec::new(),
            Section::Agents if agents.selected.with(Option::is_none) => Vec::new(),
            Section::Plans if plans.selected.with(Option::is_none) => Vec::new(),
            Section::Tools if tools.selected.with(Option::is_none) => Vec::new(),
            Section::Packs if packs.pick.with(Option::is_none) => Vec::new(),
            _ => vec![RailView {
                key: "details",
                label: "Details",
                icon: RailIcon::Details,
            }],
        }
    };
    let rail_current = move || -> Option<&'static str> {
        match current.get() {
            Section::Chats => Some(match chats.current_pane() {
                PaneView::Network => "network",
                PaneView::Items => "items",
                PaneView::Evidence => "evidence",
                PaneView::Usage => "usage",
            }),
            _ => Some("details"),
        }
    };
    let right = move || {
        !rail_views().is_empty()
            && if current.get() == Section::Chats {
                chats.pane_open.get()
            } else {
                settings.get().right_pane
            }
    };
    let toggle = move |pane: Pane| {
        let has = match pane {
            Pane::Left => left_has(),
            Pane::Right => !rail_views().is_empty(),
        };
        if !has {
            return;
        }
        if pane == Pane::Right && current.get_untracked() == Section::Chats {
            chats.pane_open.update(|open| *open = !*open);
        } else {
            save(panes::toggle(&settings.get_untracked(), pane));
        }
    };
    Effect::new(move |before: Option<Section>| {
        let now = current.get();
        if panes::opens_left(before, now, settings.with_untracked(|s| s.left_pane)) {
            toggle(Pane::Left);
        }
        now
    });
    let reveal = move || {
        if !untrack(right) {
            toggle(Pane::Right);
        }
    };
    let resizing = RwSignal::new(false);
    let _resize_move = window_event_listener(leptos::ev::mousemove, move |event| {
        if !resizing.get_untracked() {
            return;
        }
        let window = web_sys::window()
            .and_then(|window| window.inner_width().ok())
            .and_then(|width| width.as_f64())
            .unwrap_or_default();
        let left = if settings.with_untracked(|s| s.left_pane) {
            NAV_RAIL + 232.0
        } else {
            NAV_RAIL
        };
        let width = panes::right_width(window - VIEW_RAIL, left, f64::from(event.client_x()));
        if settings.with_untracked(|s| s.right_width) != width {
            settings.update(|s| s.right_width = width);
        }
    });
    let _resize_end = window_event_listener(leptos::ev::mouseup, move |_| {
        if resizing.get_untracked() {
            resizing.set(false);
            save(settings.get_untracked());
        }
    });

    crate::shell::titlebar::install();
    let fullscreen = crate::shell::titlebar::fullscreen();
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
        if crate::chats::start::command_key(
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
            &event.code(),
        ) == Some("KeyN")
        {
            event.prevent_default();
            chats.new_chat();
            current.set(Section::Chats);
            return;
        }
        if crate::chats::start::command_key(
            event.meta_key(),
            event.alt_key(),
            event.shift_key(),
            event.ctrl_key(),
            &event.code(),
        ) == Some("Comma")
        {
            event.prevent_default();
            current.set(Section::Settings);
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

    Effect::new(move |before: Option<panes::Detail>| {
        let section = current.get();
        let key = match section {
            Section::Plans => plans.step.get(),
            Section::Agents => agents.selected.get(),
            Section::Tools => tools.trial_tool().map(|tool| tool.name),
            Section::Settings if settings_tab.get() == Tab::Secrets => secrets.selected.get(),
            Section::Settings if settings_tab.get() == Tab::Models => match models.selected.get() {
                crate::settings::models::Selection::None => None,
                selected => Some(format!("{selected:?}")),
            },
            Section::Settings if settings_tab.get() == Tab::General => themes
                .draft
                .with(|draft| draft.as_ref().map(|theme| theme.id.clone())),
            _ => None,
        };
        let now = (section, key);
        let from_nothing = matches!(section, Section::Plans | Section::Tools);
        if panes::reveals(before.as_ref(), &now, from_nothing)
            && !settings.get_untracked().right_pane
        {
            toggle(Pane::Right);
        }
        now
    });

    Effect::new(move |before: Option<(u64, bool)>| {
        let picked = chats.picked.get();
        let attached = chats.has_attachment();
        let arrived = before.is_some_and(|(was_picked, had)| was_picked == picked && !had);
        if arrived && attached && current.get_untracked() == Section::Chats {
            chats.pane.set(Some(if chats.editing() {
                PaneView::Items
            } else {
                PaneView::Network
            }));
            reveal();
        }
        (picked, attached)
    });

    Effect::new(move |before: Option<(u64, bool)>| {
        let picked = chats.picked.get();
        let sketched = chats.editing()
            && chats
                .network()
                .is_some_and(|attached| crate::chats::sketching(&attached.network));
        let arrived = before.is_some_and(|(was_picked, had)| was_picked == picked && !had);
        if arrived && sketched && current.get_untracked() == Section::Chats {
            chats.pane.set(Some(PaneView::Network));
            reveal();
        }
        (picked, sketched)
    });

    Effect::new(move |before: Option<bool>| {
        let saving = chats.save_shown();
        if saving && before == Some(false) && current.get_untracked() == Section::Chats {
            chats.pane.set(Some(PaneView::Items));
            reveal();
        }
        saving
    });

    let problems = move || match workspace.get().map(|state| state.status) {
        Some(WorkspaceStatus::Failed { problems }) => Some(problems),
        _ => None,
    };

    view! {
        <div
            class="shell"
            class:ready=move || ready.get()
            class:resizing=move || resizing.get()
            class:fullscreen=move || fullscreen.get()
            style=move || format!("--right-width: {}px", settings.get().right_width)
        >
            <NavRail
                current
                workspace
                open=Signal::derive(left)
                enabled=Signal::derive(left_has)
                toggle=Callback::new(move |_| toggle(Pane::Left))
            />
            <div class="pane-slot left" class:collapsed=move || !left() inert=move || !left()>
                <Nav current workspace activity chats agents plans tools start_draft />
            </div>
            <main class="main">
                {move || match (problems(), current.get()) {
                    (Some(problems), _) => view! { <ConfigProblems problems /> }.into_any(),
                    (None, Section::DesignSystem) => view! { <Gallery /> }.into_any(),
                    (None, Section::Chats) => {
                        view! {
                            <ChatPage
                                state=chats
                                show_detail=Callback::new(move |_| {
                                    reveal();
                                })
                            />
                        }
                        .into_any()
                    },
                    (None, Section::Plans) => view! { <PlanPage state=plans agents start_draft tools removing /> }.into_any(),
                    (None, Section::Tools) => view! {
                        <ToolPage
                            state=tools
                            start_draft
                            agents
                            plans
                            secrets
                            removing
                            open_pack=Callback::new(move |name: String| {
                                packs.select_installed(name);
                                current.set(Section::Packs);
                            })
                            open_secret=Callback::new(move |name: String| {
                                settings_tab.set(crate::settings::Tab::Secrets);
                                secrets.selected.set(Some(name));
                                current.set(Section::Settings);
                            })
                        />
                    }
                    .into_any(),
                    (None, Section::Packs) => view! {
                        <PackPage
                            state=packs
                            show_detail=Callback::new(move |_| {
                                reveal();
                            })
                        />
                    }
                    .into_any(),
                    (None, Section::Agents) => view! {
                        <AgentPage
                            state=agents
                            plans
                            tools
                            start_draft
                            removing
                            start_thread=Callback::new(move |name: String| {
                                chats.new_chat();
                                chats.agent.set(name);
                                current.set(Section::Chats);
                            })
                        />
                    }
                    .into_any(),
                    (None, Section::Settings) => view! {
                        <SettingsPage
                            settings
                            tab=settings_tab
                            save=Callback::new(save)
                            secrets
                            models
                            themes
                            open_tools=Callback::new(move |_| current.set(Section::Tools))
                        />
                    }
                    .into_any(),
                }}
            </main>
            <div class="pane-slot right" class:collapsed=move || !right() inert=move || !right()>
                <div
                    class="pane-resize"
                    role="separator"
                    aria-orientation="vertical"
                    aria-label="Resize the detail panel"
                    title="Drag to resize, double-click to reset"
                    on:mousedown=move |event| {
                        if event.button() == 0 {
                            event.prevent_default();
                            resizing.set(true);
                        }
                    }
                    on:dblclick=move |_| {
                        let mut next = settings.get_untracked();
                        next.right_width = Settings::default().right_width;
                        save(next);
                    }
                ></div>
                <aside class="detail" aria-label="Detail panel">
                    {move || match current.get() {
                        Section::Agents => view! {
                            <AgentDetail
                                state=agents
                                chats
                                open_thread=Callback::new(move |id: String| {
                                    chats.open(id);
                                    current.set(Section::Chats);
                                })
                            />
                        }
                        .into_any(),
                        Section::Plans => view! { <PlanDetail state=plans tools /> }.into_any(),
                        Section::Tools => view! { <ToolDetail state=tools /> }.into_any(),
                        Section::Packs => view! {
                            <PackDetail
                                state=packs
                                refresh=Callback::new(move |_| {
                                    packs.reload();
                                    agents.reload();
                                    plans.reload();
                                    tools.reload();
                                })
                                set_secret=Callback::new(move |(name, pack): (String, String)| {
                                    let why = secrets::why(&name, &pack);
                                    secrets.set(name, Some(why), false, loon_dive_ipc::SecretScope::Project);
                                })
                            />
                        }
                        .into_any(),
                        Section::Chats => view! {
                            <ChatDetail
                                state=chats
                                open_agent=Callback::new(move |name: String| {
                                    agents.selected.set(Some(name));
                                    current.set(Section::Agents);
                                })
                                set_secret=Callback::new(move |(name, why): (String, String)| {
                                    secrets.set(name, Some(why), false, loon_dive_ipc::SecretScope::Project);
                                })
                                refresh=refresh_items
                            />
                        }
                        .into_any(),
                        Section::Settings if settings_tab.get() == Tab::Secrets => {
                            view! { <SecretDetail state=secrets /> }.into_any()
                        }
                        Section::Settings if settings_tab.get() == Tab::Models => {
                            view! { <crate::settings::models::ModelsDetail state=models secrets workspace /> }.into_any()
                        }
                        Section::Settings if settings_tab.get() == Tab::General => {
                            view! { <crate::settings::themes::ThemeEditor themes settings save=Callback::new(save) /> }.into_any()
                        }
                        _ => ().into_any(),
                    }}
                </aside>
            </div>
            <ViewRail
                views=Signal::derive(rail_views)
                current=Signal::derive(rail_current)
                open=Signal::derive(right)
                choose=Callback::new(move |key: &'static str| {
                    let shown = right();
                    if shown && rail_current() == Some(key) {
                        toggle(Pane::Right);
                        return;
                    }
                    chats.call.set(None);
                    match key {
                        "network" => chats.pane.set(Some(PaneView::Network)),
                        "items" => chats.pane.set(Some(PaneView::Items)),
                        "evidence" => chats.pane.set(Some(PaneView::Evidence)),
                        "usage" => chats.pane.set(Some(PaneView::Usage)),
                        _ => {}
                    }
                    if !shown {
                        toggle(Pane::Right);
                    }
                })
                toggle=Callback::new(move |_| toggle(Pane::Right))
                enabled=Signal::derive(move || !rail_views().is_empty())
            />
            <SecretDialog
                state=secrets
                saved=Callback::new(move |name: String| {
                    chats.refresh_view();
                    packs.secret_set(&name);
                    packs.reload();
                    models.reload();
                })
            />
            <crate::onboarding::OnboardingModal
                settings
                ready
                models
                save=Callback::new(save)
                start_draft=Callback::new(move |prompt: String| {
                    chats.new_chat();
                    chats.agent.set(crate::chats::start::BUILDER.to_string());
                    chats.draft.set(prompt);
                    current.set(Section::Chats);
                })
            />
            <crate::remove::RemoveDialog removing on_removed=refresh_items />
            <PaletteOverlay palette />
            <crate::ds::toast::ToastStack toasts />
        </div>
    }
}

pub const PACKS_CHANGED: &str = "packs-changed";

const NAV_RAIL: f64 = 52.0;

const VIEW_RAIL: f64 = 52.0;

fn problems_free(workspace: RwSignal<Option<WorkspaceState>>) -> bool {
    !matches!(
        workspace.get().map(|state| state.status),
        Some(WorkspaceStatus::Failed { .. })
    )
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
fn ConfigProblems(problems: Vec<String>) -> impl IntoView {
    view! {
        <section class="problems" aria-labelledby="problems-title">
            <h1 id="problems-title">"This workspace's config doesn't load"</h1>
            <p>"Fix the problem below, then reopen the workspace. "<code>"dive config check"</code>" in this folder reports the same thing."</p>
            <ul>
                {problems.into_iter().map(|problem| view! { <li><code>{problem}</code></li> }).collect_view()}
            </ul>
        </section>
    }
}

fn window_size() -> (u32, u32) {
    let Some(window) = web_sys::window() else {
        return (0, 0);
    };
    let size = |value: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        value
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or_default() as u32
    };
    (size(window.inner_width()), size(window.inner_height()))
}
