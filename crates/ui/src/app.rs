use crate::agents::detail::AgentDetail;
use crate::agents::page::AgentPage;
use crate::agents::AgentsState;
use crate::chats::detail::ChatDetail;
use crate::chats::draft::{DraftPage, DraftPane, DraftState};
use crate::chats::page::ChatPage;
use crate::chats::ChatState;
use crate::ds::gallery::Gallery;
use crate::ipc;
use crate::packs::page::{PackDetail, PackPage};
use crate::packs::PacksState;
use crate::plans::page::{PlanDetail, PlanPage};
use crate::plans::PlansState;
use crate::section::Section;
use crate::settings::secrets::{self, SecretDetail, SecretDialog, SecretsState};
use crate::settings::{SettingsPage, Tab};
use crate::shell::icons::PaneIcon;
use crate::shell::nav::Nav;
use crate::shell::palette::{self, Palette, PaletteEntry, PaletteOverlay};
use crate::shell::panes::{self, Pane};
use crate::shell::screenshot::{ScreenshotNotice, Screenshots};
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
    let screenshots = Screenshots::new();
    let chats = ChatState::new();
    let agents = AgentsState::new();
    let plans = PlansState::new();
    let tools = ToolsState::new();
    let packs = PacksState::new();
    let drafts = DraftState::new();
    Effect::new(move |was_busy: Option<bool>| {
        let busy = drafts.busy.get();
        if was_busy == Some(true) && !busy {
            chats.refresh_threads();
        }
        busy
    });
    let settings_tab = RwSignal::new(Tab::General);
    let secrets = SecretsState::new();
    provide_context(secrets);
    let models = crate::settings::models::ModelsState::new();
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
        drafts.start(start);
        current.set(Section::Chats);
    });
    let delete_draft = Callback::new(move |_: ()| {
        drafts.open.set(false);
        chats.new_chat();
        spawn_local(async move {
            drafts.delete().await;
            chats.refresh_threads();
        });
    });
    let refresh_items = Callback::new(move |_: ()| {
        chats.reload_agents();
        agents.reload();
        plans.reload();
        tools.reload();
    });
    Effect::new(move |previous: Option<u64>| {
        let picked = chats.picked.get();
        if previous.is_some_and(|before| before != picked) && drafts.open.get_untracked() {
            drafts.close();
        }
        picked
    });
    Effect::new(move |previous: Option<Option<String>>| {
        let root = workspace.get().map(|state| state.current.root);
        if root.is_some() && previous.flatten() != root {
            if drafts.open.get_untracked() {
                drafts.close();
            }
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
        drafts,
    });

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
            232.0
        } else {
            0.0
        };
        let width = panes::right_width(window, left, f64::from(event.client_x()));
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

    Effect::new(move |before: Option<panes::Detail>| {
        let section = current.get();
        let key = match section {
            Section::Plans => plans.step.get(),
            Section::Agents => agents.selected.get(),
            Section::Tools => tools.trial_tool().map(|tool| tool.name),
            Section::Settings if settings_tab.get() == Tab::Secrets => secrets.selected.get(),
            Section::Settings if settings_tab.get() == Tab::Models => {
                Some(format!("{:?}", models.selected.get()))
            }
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

    let left = move || settings.get().left_pane;
    let blank = move || {
        current.get() == Section::Chats
            && problems_free(workspace)
            && if drafts.open.get() {
                crate::chats::start::draft_blank(drafts)
            } else {
                crate::chats::start::chat_blank(chats)
            }
    };
    let right = move || settings.get().right_pane && !blank();
    let problems = move || match workspace.get().map(|state| state.status) {
        Some(WorkspaceStatus::Failed { problems }) => Some(problems),
        _ => None,
    };

    view! {
        <div
            class="shell"
            class:ready=move || ready.get()
            class:resizing=move || resizing.get()
            style=move || format!("--right-width: {}px", settings.get().right_width)
        >
            <div class="pane-slot left" class:collapsed=move || !left() inert=move || !left()>
                <Nav current workspace activity chats agents plans tools start_draft on_hide=Callback::new(move |_| toggle(Pane::Left)) />
            </div>
            <main class="main">
                {move || match (problems(), current.get()) {
                    (Some(problems), _) => view! { <ConfigProblems problems /> }.into_any(),
                    (None, Section::DesignSystem) => view! { <Gallery /> }.into_any(),
                    (None, Section::Chats) => if drafts.open.get() {
                        view! { <DraftPage state=drafts on_delete=delete_draft /> }.into_any()
                    } else {
                        view! {
                            <ChatPage
                                state=chats
                                plans
                                start_draft
                                show_detail=Callback::new(move |_| {
                                    if !settings.get_untracked().right_pane {
                                        toggle(Pane::Right);
                                    }
                                })
                            />
                        }
                        .into_any()
                    },
                    (None, Section::Plans) => view! { <PlanPage state=plans start_draft tools /> }.into_any(),
                    (None, Section::Tools) => view! {
                        <ToolPage
                            state=tools
                            start_draft
                            agents
                            plans
                            secrets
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
                                if !settings.get_untracked().right_pane {
                                    toggle(Pane::Right);
                                }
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
                            open_tools=Callback::new(move |_| current.set(Section::Tools))
                        />
                    }
                    .into_any(),
                }}
                <Show when=move || !left()>
                    <PaneButton pane=Pane::Left shown=false on_click=Callback::new(move |_| toggle(Pane::Left)) />
                </Show>
                <Show when=move || !right() && !blank()>
                    <PaneButton pane=Pane::Right shown=false on_click=Callback::new(move |_| toggle(Pane::Right)) />
                </Show>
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
                                plans
                                chats
                                open_thread=Callback::new(move |id: String| {
                                    chats.open(id);
                                    current.set(Section::Chats);
                                })
                            />
                        }
                        .into_any(),
                        Section::Plans => view! { <PlanDetail state=plans agents tools /> }.into_any(),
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
                        Section::Chats => if drafts.open.get() {
                            view! {
                                <DraftPane
                                    state=drafts
                                    refresh=refresh_items
                                    set_secret=Callback::new(move |(name, why): (String, String)| {
                                        secrets.set(name, Some(why), false, loon_dive_ipc::SecretScope::Project);
                                    })
                                />
                            }.into_any()
                        } else {
                            view! {
                                <ChatDetail
                                    state=chats
                                    open_agent=Callback::new(move |name: String| {
                                        agents.selected.set(Some(name));
                                        current.set(Section::Agents);
                                    })
                                />
                            }
                            .into_any()
                        },
                        Section::Settings if settings_tab.get() == Tab::Secrets => {
                            view! { <SecretDetail state=secrets /> }.into_any()
                        }
                        Section::Settings if settings_tab.get() == Tab::Models => {
                            view! { <crate::settings::models::ModelsDetail state=models secrets workspace /> }.into_any()
                        }
                        _ => ().into_any(),
                    }}
                    <PaneButton pane=Pane::Right shown=true on_click=Callback::new(move |_| toggle(Pane::Right)) />
                </aside>
            </div>
            <SecretDialog
                state=secrets
                saved=Callback::new(move |name: String| {
                    drafts.secret_set(&name);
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
                    drafts.start(loon_dive_ipc::DraftStart {
                        kind: None,
                        name: None,
                        thread: None,
                    });
                    drafts.draft.set(prompt);
                    current.set(Section::Chats);
                })
            />
            <PaletteOverlay palette />
            <ScreenshotNotice screenshots />
        </div>
    }
}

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
