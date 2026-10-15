use super::{requirement_lines, PacksState};
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::icons::{GlyphIcon, OfficialBadge};
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use leptos::prelude::*;

#[component]
pub fn PackList(state: PacksState) -> impl IntoView {
    view! {
        <div class="side-list">
            <div class="side-group">"Installed"</div>
            {move || {
                let installed = state.installed.get();
                if installed.is_empty() {
                    return view! { <p class="threads-empty">"No packs installed."</p> }.into_any();
                }
                installed.into_iter().map(|pack| {
                    let name = pack.name.clone();
                    let selected = {
                        let name = name.clone();
                        move || state.selected.get().as_deref() == Some(name.as_str())
                    };
                    view! {
                        <button
                            type="button"
                            class="side-row"
                            class:selected=selected
                            title=pack.description.clone()
                            on:click=move |_| state.select_installed(name.clone())
                        >
                            <svg class="server-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M21 8l-9-5-9 5 9 5 9-5z" /><path d="M3 8v8l9 5 9-5V8" /><path d="M12 13v8" />
                            </svg>
                            <span class="side-name">{pack.name.clone()}</span>
                            {pack.official.then(|| view! { <OfficialBadge /> })}
                            {(!pack.unmet.is_empty()).then(|| view! { <GlyphIcon glyph=Glyph::Warn /> })}
                        </button>
                    }
                }).collect_view().into_any()
            }}
            <div class="side-group">"Available"</div>
            {move || match state.registry.get() {
                None => view! { <p class="threads-empty">"Checking the graph-packs registry…"</p> }.into_any(),
                Some(registry) => match registry.error {
                    Some(error) => view! { <p class="threads-empty" title=error>"The registry can't be reached."</p> }.into_any(),
                    None => registry.packs.into_iter().filter(|p| !p.installed).map(|pack| {
                        let name = pack.name.clone();
                        let selected = {
                            let name = name.clone();
                            move || state.available.get().as_deref() == Some(name.as_str())
                        };
                        view! {
                            <button
                                type="button"
                                class="side-row"
                                class:selected=selected
                                on:click=move |_| state.select_available(name.clone())
                            >
                                <svg class="server-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                    <path d="M21 8l-9-5-9 5 9 5 9-5z" /><path d="M3 8v8l9 5 9-5V8" /><path d="M12 13v8" />
                                </svg>
                                <span class="side-name">{pack.name.clone()}</span>
                                <OfficialBadge />
                            </button>
                        }
                    }).collect_view().into_any(),
                },
            }}
        </div>
    }
}

#[component]
pub fn PackPage(
    state: PacksState,
    refresh: Callback<()>,
    open_secrets: Callback<()>,
) -> impl IntoView {
    view! {
        <section class="page" aria-label="Packs">
            <InstallBar state refresh />
            <ChangeReport state open_secrets />
            {move || state.available.get().map(|name| view! { <AvailableView state name refresh /> })}
            {move || state.available.get().is_none().then(|| match state.current() {
                None => view! {
                    <div class="placeholder">
                        <h1>"Packs"</h1>
                        <span>"No packs installed. In a terminal: "<code>"graph pack add github"</code></span>
                    </div>
                }
                .into_any(),
                Some(pack) => view! {
                    <header class="page-head">
                        <div class="server-head">
                            <h1 class="pack-title">
                                {pack.name.clone()}
                                {pack.official.then(|| view! { <OfficialBadge /> })}
                            </h1>
                            <span class="muted">
                                {format!(
                                    "{} · installed · {}{}",
                                    if pack.official { "Official pack, from the graph-packs registry" } else { "Pack" },
                                    pack.layer,
                                    pack.tag.as_ref().map(|t| format!(" · {}", t.rsplit('/').next().unwrap_or(t))).unwrap_or_default()
                                )}
                            </span>
                        </div>
                        {if pack.modified {
                            view! { <StatusLabel status=Status::Missing text="local edits" /> }.into_any()
                        } else {
                            view! { <StatusLabel status=Status::Ready text="matches packs.lock" /> }.into_any()
                        }}
                    </header>
                    <p class="page-description">{pack.description.clone()}</p>
                    <h2 class="page-section">"Requirements"</h2>
                    <ul class="requirements">
                        {requirement_lines(&pack).into_iter().map(|(met, line)| view! {
                            <li class:unmet=!met>
                                <GlyphIcon glyph=if met { Glyph::Check } else { Glyph::Warn } />
                                {line}
                            </li>
                        }).collect_view()}
                    </ul>
                    {(!pack.unmet.is_empty()).then(|| view! {
                        <ul class="problem-list">{pack.unmet.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
                    })}
                    <h2 class="page-section">"Adds"</h2>
                    <div class="chips">
                        {pack.agents.iter().map(|a| view! { <Chip kind=Kind::Agent name=a.clone() /> }).collect_view()}
                        {pack.plans.iter().map(|p| view! { <Chip kind=Kind::Plan name=p.clone() /> }).collect_view()}
                        {pack.tools.iter().map(|t| view! { <Chip kind=Kind::Tool name=t.clone() /> }).collect_view()}
                    </div>
                    <InstalledActions state name=pack.name.clone() global=pack.layer == "global" refresh />
                }
                .into_any(),
            })}
        </section>
    }
}

fn run_change(
    state: PacksState,
    refresh: Callback<()>,
    work: impl std::future::Future<Output = Result<loon_dive_ipc::PackChange, String>> + 'static,
) {
    state.busy.set(true);
    state.change.set(None);
    leptos::task::spawn_local(async move {
        let result = work.await;
        let ok = result.is_ok();
        state.change.set(Some(result));
        state.busy.set(false);
        if ok {
            refresh.run(());
            state.load_registry();
        }
    });
}

#[component]
fn InstallBar(state: PacksState, refresh: Callback<()>) -> impl IntoView {
    let source = RwSignal::new(String::new());
    let install = Callback::new(move |_: ()| {
        let typed = source.get_untracked();
        if typed.trim().is_empty() {
            return;
        }
        source.set(String::new());
        run_change(state, refresh, async move {
            crate::ipc::install_pack(&typed, true).await
        });
    });
    view! {
        <form class="install-bar" on:submit=move |event| { event.prevent_default(); install.run(()); }>
            <input
                placeholder="Add a pack from a git URL"
                aria-label="Pack git URL"
                prop:value=move || source.get()
                on:input=move |event| source.set(event_target_value(&event))
            />
            <Button on_click=install disabled=state.busy.get_untracked()>"Add"</Button>
        </form>
    }
}

#[component]
fn AvailableView(state: PacksState, name: String, refresh: Callback<()>) -> impl IntoView {
    let global = RwSignal::new(true);
    let pack = {
        let name = name.clone();
        move || {
            state
                .registry
                .get()
                .and_then(|r| r.packs.into_iter().find(|p| p.name == name))
        }
    };
    let project_available = move || {
        state
            .registry
            .get()
            .map(|r| r.project_available)
            .unwrap_or(false)
    };
    let install = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            let everywhere = global.get_untracked();
            run_change(state, refresh, async move {
                crate::ipc::install_pack(&name, everywhere).await
            });
        })
    };
    view! {
        <header class="page-head">
            <div class="server-head">
                <h1 class="pack-title">{name.clone()}<OfficialBadge /></h1>
                <span class="muted">{move || pack().map(|p| format!("Official pack, from the graph-packs registry · {}", p.newest)).unwrap_or_default()}</span>
            </div>
        </header>
        <h2 class="page-section">"Install to"</h2>
        <div class="segmented" role="radiogroup" aria-label="Install to">
            <button type="button" role="radio" aria-checked=move || (!global.get()).to_string() disabled=move || !project_available() on:click=move |_| global.set(false)>"This project"</button>
            <button type="button" role="radio" aria-checked=move || global.get().to_string() on:click=move |_| global.set(true)>"Everywhere"</button>
        </div>
        {move || (!project_available()).then(|| view! { <p class="hint">"This workspace has no ./.graph folder, so packs install everywhere (~/.config/graph/packs)."</p> })}
        <div class="row-actions">
            <Button variant=Variant::Primary on_click=install disabled=state.busy.get_untracked()>{format!("Install {name}")}</Button>
        </div>
        {move || state.busy.get().then(|| view! { <StatusLabel status=Status::Running text="working" /> })}
    }
}

#[component]
fn InstalledActions(
    state: PacksState,
    name: String,
    global: bool,
    refresh: Callback<()>,
) -> impl IntoView {
    let update = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            run_change(state, refresh, async move {
                crate::ipc::update_pack(&name, global).await
            });
        })
    };
    let remove = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            run_change(state, refresh, async move {
                crate::ipc::remove_pack(&name, global).await
            });
        })
    };
    view! {
        <div class="row-actions">
            <Button on_click=update>"Update"</Button>
            <Button variant=Variant::Ghost on_click=remove>"Remove"</Button>
        </div>
        {move || state.busy.get().then(|| view! { <StatusLabel status=Status::Running text="working" /> })}
    }
}

#[component]
fn ChangeReport(state: PacksState, open_secrets: Callback<()>) -> impl IntoView {
    view! {
        {move || state.change.get().map(|result| match result {
            Err(problem) => view! { <p class="run-error change-report">{problem}</p> }.into_any(),
            Ok(change) => {
                let needs_secret = change.unmet.iter().any(|u| u.contains("is not set") || u.contains("env"));
                view! {
                    <div class="change-report">
                        <StatusLabel status=Status::Ready text=change.summary.clone() />
                        {(!change.unmet.is_empty()).then(|| view! {
                            <ul class="problem-list">{change.unmet.iter().map(|u| view! { <li>{u.clone()}</li> }).collect_view()}</ul>
                        })}
                        {needs_secret.then(|| view! {
                            <div class="row-actions"><Button on_click=open_secrets>"Set it in Settings › Secrets"</Button></div>
                        })}
                        {(!change.warnings.is_empty()).then(|| view! {
                            <ul class="note-list">{change.warnings.iter().map(|w| view! { <li>{w.clone()}</li> }).collect_view()}</ul>
                        })}
                        {(!change.snippets.is_empty()).then(|| view! {
                            <pre class="yaml">{change.snippets.join("\n")}</pre>
                        })}
                    </div>
                }
                .into_any()
            }
        })}
    }
}

#[component]
pub fn PackDetail(state: PacksState) -> impl IntoView {
    view! {
        {move || state.current().map(|pack| view! {
            <section class="detail-panel" aria-label="Pack details">
                <h2>"Details"</h2>
                <dl class="facts">
                    <dt>"source"</dt>
                    <dd><code>{pack.git.clone()}</code></dd>
                    <dt>"folder"</dt>
                    <dd><code>{pack.dir.clone()}</code></dd>
                    <dt>"license"</dt>
                    <dd>{pack.license.clone().unwrap_or_else(|| "—".to_string())}</dd>
                    {pack.homepage.clone().map(|h| view! { <dt>"homepage"</dt><dd>{h}</dd> })}
                </dl>
                <p class="hint">"Pack tools are read-only here. Change one by editing its copy in the pack folder."</p>
            </section>
        })}
    }
}
