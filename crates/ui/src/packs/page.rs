use super::{requirement_lines, unmet, PackTab, PacksState};
use crate::ds::button::{Button, Variant};
use crate::ds::icons::{PackName, TypeIcon};
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{PackFact, PackInfo, PackItem};

#[derive(Clone, PartialEq)]
enum Pick {
    Preview,
    Installed(String),
    Available(String),
}

#[derive(Clone, PartialEq)]
struct Entry {
    pick: Pick,
    name: String,
    official: bool,
    badge: String,
    badge_class: &'static str,
    update: Option<String>,
    unmet: bool,
    description: String,
    counts: [usize; 3],
    installed: bool,
}

fn counts(info: Option<&PackInfo>) -> [usize; 3] {
    info.map(|i| [i.agents.len(), i.plans.len(), i.tools.len()])
        .unwrap_or_default()
}

fn entries(state: PacksState) -> Vec<Entry> {
    let mut list = Vec::new();
    if let Some(preview) = state.preview.get() {
        list.push(Entry {
            pick: Pick::Preview,
            name: preview.name.clone(),
            official: preview.official,
            badge: "From git · not installed".to_string(),
            badge_class: "neutral",
            update: None,
            unmet: false,
            description: preview.description.clone(),
            counts: counts(Some(&preview)),
            installed: false,
        });
    }
    for pack in state.installed.get() {
        list.push(Entry {
            pick: Pick::Installed(pack.name.clone()),
            name: pack.name.clone(),
            official: pack.official,
            badge: format!("Installed · {}", pack.layer),
            badge_class: "ready",
            update: state.newest(&pack),
            unmet: unmet(&pack),
            description: pack.description.clone(),
            counts: counts(Some(&pack)),
            installed: true,
        });
    }
    if let Some(registry) = state.registry.get() {
        for pack in registry.packs.into_iter().filter(|p| !p.installed) {
            list.push(Entry {
                pick: Pick::Available(pack.name.clone()),
                name: pack.name.clone(),
                official: true,
                badge: "Official".to_string(),
                badge_class: "neutral",
                update: None,
                unmet: false,
                description: pack
                    .info
                    .as_ref()
                    .map(|i| i.description.clone())
                    .unwrap_or_default(),
                counts: counts(pack.info.as_ref()),
                installed: false,
            });
        }
    }
    list
}

fn picked(state: PacksState) -> Option<Pick> {
    if state.preview_selected.get() {
        return Some(Pick::Preview);
    }
    if let Some(name) = state.available.get() {
        return Some(Pick::Available(name));
    }
    state.selected.get().map(Pick::Installed)
}

fn choose(state: PacksState, pick: Pick, show_detail: Callback<()>) {
    show_detail.run(());
    match pick {
        Pick::Preview => state.select_preview(),
        Pick::Installed(name) => state.select_installed(name),
        Pick::Available(name) => state.select_available(name),
    }
}

fn plural(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

const KINDS: [(Kind, &str); 3] = [
    (Kind::Agent, "agent"),
    (Kind::Plan, "plan"),
    (Kind::Tool, "tool"),
];

fn counted(counts: [usize; 3]) -> Vec<(Kind, String)> {
    KINDS
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|((kind, word), n)| (*kind, plural(n, word)))
        .collect()
}

#[component]
fn CountTags(counts: [usize; 3]) -> impl IntoView {
    counted(counts)
        .into_iter()
        .map(|(kind, text)| {
            view! {
                <span class=format!("pack-count {}", kind.class())>
                    <TypeIcon kind size=12 />
                    {text}
                </span>
            }
        })
        .collect_view()
}

fn pack_icon(size: u32) -> impl IntoView {
    view! {
        <svg width=size height=size viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M21 8l-9-5-9 5 9 5 9-5z" /><path d="M3 8v8l9 5 9-5V8" /><path d="M12 13v8" />
        </svg>
    }
}

#[component]
pub fn PackPage(state: PacksState, show_detail: Callback<()>) -> impl IntoView {
    let tab_button = move |tab: PackTab, label: &'static str, count: Option<Signal<usize>>| {
        view! {
            <button
                type="button"
                role="tab"
                class="packs-tab"
                aria-selected=move || (state.tab.get() == tab).to_string()
                on:click=move |_| state.tab.set(tab)
            >
                {label}
                {count.map(|count| view! { <span class="packs-tab-count">{move || count.get()}</span> })}
            </button>
        }
    };
    let installed_count = Signal::derive(move || state.installed.get().len());
    let update_count =
        Signal::derive(move || entries(state).iter().filter(|e| e.update.is_some()).count());
    view! {
        <section class="packs-page" aria-label="Packs">
            <header class="packs-head">
                <div class="packs-title-row">
                    <h1>"Packs"</h1>
                    <InstallBar state />
                </div>
                <div role="tablist" aria-label="Pack list" class="packs-tabs">
                    {tab_button(PackTab::All, "All", None)}
                    {tab_button(PackTab::Installed, "Installed", Some(installed_count))}
                    {tab_button(PackTab::Updates, "Updates", Some(update_count))}
                </div>
            </header>
            <ChangeReport state />
            <ul class="pack-cards">
                {move || {
                    let tab = state.tab.get();
                    let shown: Vec<Entry> = entries(state)
                        .into_iter()
                        .filter(|e| match tab {
                            PackTab::All => true,
                            PackTab::Installed => e.installed,
                            PackTab::Updates => e.update.is_some(),
                        })
                        .collect();
                    if shown.is_empty() {
                        let text = match tab {
                            PackTab::Updates => "Every installed pack is up to date.",
                            PackTab::Installed => "No packs installed yet. Pick one under All to install it.",
                            PackTab::All => match state.registry.get() {
                                None => "Checking the graph-packs registry…",
                                Some(_) => "No packs found. Add one from a git URL above.",
                            },
                        };
                        return view! { <li class="pack-empty">{text}</li> }.into_any();
                    }
                    let current = picked(state);
                    shown.into_iter().map(|entry| {
                        let selected = current.as_ref() == Some(&entry.pick);
                        let pick = entry.pick.clone();
                        let button_pick = entry.pick.clone();
                        let action = if entry.installed { "Manage" } else { "Install" };
                        view! {
                            <li class="pack-card" class:selected=selected on:click=move |_| choose(state, pick.clone(), show_detail)>
                                <div class="pack-card-icon">{pack_icon(22)}</div>
                                <div class="pack-card-body">
                                    <span class="pack-card-name">
                                        <b><PackName name=entry.name.clone() official=entry.official /></b>
                                        <span class=format!("pack-badge {}", entry.badge_class)>{entry.badge.clone()}</span>
                                        {entry.update.clone().map(|v| view! { <span class="pack-badge testing">{format!("Update to {v}")}</span> })}
                                        {entry.unmet.then(|| view! {
                                            <span class="pack-badge unmet">
                                                <span class="pack-callout-mark" aria-hidden="true">"!"</span>
                                                "Requirements unmet"
                                            </span>
                                        })}
                                    </span>
                                    {(!entry.description.is_empty()).then(|| view! { <span class="pack-card-description">{entry.description.clone()}</span> })}
                                    <span class="pack-card-counts"><CountTags counts=entry.counts /></span>
                                </div>
                                <button
                                    type="button"
                                    class=if entry.installed { "ds-button secondary" } else { "ds-button pack-card-install" }
                                    on:click=move |event| {
                                        event.stop_propagation();
                                        choose(state, button_pick.clone(), show_detail);
                                    }
                                >
                                    {action}
                                </button>
                            </li>
                        }
                    }).collect_view().into_any()
                }}
            </ul>
            {move || state.busy.get().then(|| view! { <div class="pack-working"><StatusLabel status=Status::Running text="working" /></div> })}
        </section>
    }
}

fn run_change(
    state: PacksState,
    refresh: Callback<()>,
    work: impl std::future::Future<Output = Result<loon_dive_ipc::PackChange, String>> + 'static,
    after: impl FnOnce() + 'static,
) {
    state.busy.set(true);
    state.change.set(None);
    leptos::task::spawn_local(async move {
        let result = work.await;
        let changed = result.as_ref().ok().map(|c| c.name.clone());
        if let Some(name) = changed {
            after();
            state.select_installed(name);
            refresh.run(());
            state.load_registry();
        }
        state.change.set(Some(result));
        state.busy.set(false);
    });
}

#[component]
fn InstallBar(state: PacksState) -> impl IntoView {
    let source = RwSignal::new(String::new());
    let looking = RwSignal::new(false);
    let problem = RwSignal::new(None::<String>);
    let look = move || {
        let typed = source.get_untracked().trim().to_string();
        if typed.is_empty() {
            return;
        }
        looking.set(true);
        problem.set(None);
        state.look(typed, move |result| {
            match result {
                Ok(()) => source.set(String::new()),
                Err(error) => problem.set(Some(error)),
            }
            looking.set(false);
        });
    };
    view! {
        <form class="install-bar" on:submit=move |event| { event.prevent_default(); look(); }>
            <input
                type="url"
                placeholder="Add from git: https://github.com/owner/repo"
                aria-label="Add a pack from a git URL"
                prop:value=move || source.get()
                on:input=move |event| source.set(event_target_value(&event))
            />
            <button type="submit" class="ds-button secondary" disabled=move || looking.get()>
                {move || if looking.get() { "Looking…" } else { "Add" }}
            </button>
        </form>
        {move || problem.get().map(|p| view! { <p class="run-error pack-add-error">{p}</p> })}
    }
}

#[component]
fn ChangeReport(state: PacksState) -> impl IntoView {
    view! {
        {move || state.change.get().map(|result| match result {
            Err(problem) => view! { <p class="run-error change-report">{problem}</p> }.into_any(),
            Ok(change) => view! {
                <div class="change-report">
                    <StatusLabel status=Status::Ready text=change.summary.clone() />
                    {(!change.warnings.is_empty()).then(|| view! {
                        <ul class="note-list">{change.warnings.iter().map(|w| view! { <li>{w.clone()}</li> }).collect_view()}</ul>
                    })}
                    {(!change.snippets.is_empty()).then(|| view! {
                        <pre class="yaml">{change.snippets.join("\n")}</pre>
                    })}
                </div>
            }
            .into_any(),
        })}
    }
}

fn kind_of(item: &PackItem) -> Kind {
    match item.kind.as_str() {
        "agent" => Kind::Agent,
        "plan" => Kind::Plan,
        _ => Kind::Tool,
    }
}

fn where_it_appears(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Agent => Some("Agents › From packs"),
        Kind::Plan => Some("Plans › From packs, read-only"),
        Kind::Tool => None,
    }
}

#[component]
fn FactChip(kind: Kind, name: String) -> impl IntoView {
    view! {
        <span class=format!("ds-chip {}", kind.class())>
            <TypeIcon kind size=12 />
            <span class="ds-name" title=name.clone()>{name.clone()}</span>
        </span>
    }
}

#[component]
fn Facts(facts: Vec<PackFact>) -> impl IntoView {
    view! {
        <span class="pack-item-facts">
            {facts.into_iter().map(|fact| match fact {
                PackFact::Text(text) => view! { <span>{text}</span> }.into_any(),
                PackFact::Code(text) => view! { <code>{text}</code> }.into_any(),
                PackFact::Item(name) => view! { <FactChip kind=Kind::Tool name /> }.into_any(),
                PackFact::Agent(name) => view! { <FactChip kind=Kind::Agent name /> }.into_any(),
                PackFact::Step(name) => view! { <span class="pack-step">{name}</span> }.into_any(),
                PackFact::Sep => view! { <span aria-hidden="true">"·"</span> }.into_any(),
            }).collect_view()}
        </span>
    }
}

#[component]
fn ItemGroup(kind: Kind, word: &'static str, items: Vec<PackItem>) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let total = items.len();
    let limit = 5;
    view! {
        <div class=format!("pack-group {}", kind.class())>
            <div class="pack-group-head">
                <span class="pack-group-title">
                    <TypeIcon kind size=14 />
                    <b>{format!("{}s", kind.label())}</b>
                    <span class="muted">{total}</span>
                </span>
                {where_it_appears(kind).map(|place| view! { <span class="pack-group-where">{place}</span> })}
            </div>
            <ul>
                {move || {
                    let shown = if expanded.get() { total } else { total.min(limit) };
                    items.iter().take(shown).map(|item| view! {
                        <li>
                            <span class="pack-item-head">
                                <span class=format!("pack-count {}", kind.class())><TypeIcon kind size=12 />{kind.label()}</span>
                                <b class="pack-item-name" title=item.name.clone()>{item.name.clone()}</b>
                            </span>
                            {(!item.description.is_empty()).then(|| view! { <span class="pack-item-description" title=item.description.clone()>{item.description.clone()}</span> })}
                            {(!item.facts.is_empty()).then(|| view! { <Facts facts=item.facts.clone() /> })}
                        </li>
                    }).collect_view()
                }}
                {(total > limit).then(|| view! {
                    <li class="pack-group-more">
                        <button type="button" on:click=move |_| expanded.update(|e| *e = !*e)>
                            {move || if expanded.get() { "Show fewer".to_string() } else { format!("Show all {total} {word}s") }}
                        </button>
                    </li>
                })}
            </ul>
        </div>
    }
}

#[component]
fn Adds(items: Vec<PackItem>) -> impl IntoView {
    let count = items.len();
    view! {
        <section class="pack-section">
            <h3>{format!("Adds {}", plural(count, "item"))}</h3>
            {KINDS
                .iter()
                .map(|(kind, word)| {
                    let group: Vec<PackItem> =
                        items.iter().filter(|i| kind_of(i) == *kind).cloned().collect();
                    (!group.is_empty()).then(|| view! { <ItemGroup kind=*kind word items=group /> })
                })
                .collect_view()}
        </section>
    }
}

#[component]
fn Requirements(pack: PackInfo, set_secret: Callback<(String, String)>) -> impl IntoView {
    let pack_name = pack.name.clone();
    let lines = requirement_lines(&pack);
    let unmet = lines.iter().any(|l| !l.met);
    (!lines.is_empty()).then(|| view! {
        <section class="pack-section">
            <h3>"Requirements"</h3>
            <ul class="pack-reqs">
                {lines.into_iter().map(|line| view! {
                    <li class:unmet=!line.met>
                        <span class="pack-req-mark" aria-label=if line.met { "met" } else { "not met" }>{if line.met { "✓" } else { "!" }}</span>
                        <span class="pack-req-text">
                            {(!line.label.is_empty()).then(|| format!("{} ", line.label))}
                            <code>{line.code.clone()}</code>
                            {line.secret.then_some(if line.met { " is set" } else { " is not set" })}
                        </span>
                        {(line.secret && !line.met).then(|| {
                            let ask = (line.code.clone(), pack_name.clone());
                            view! {
                                <button type="button" class="ds-button secondary small" on:click=move |_| set_secret.run(ask.clone())>"Set it"</button>
                            }
                        })}
                    </li>
                }).collect_view()}
            </ul>
            {unmet.then(|| view! {
                <p class="pack-callout">
                    <span class="pack-callout-mark" aria-hidden="true">"!"</span>
                    "You won't be able to use this pack until all requirements are satisfied."
                </p>
            })}
        </section>
    })
}

#[component]
fn InstallControls(
    state: PacksState,
    pack: PackInfo,
    source: String,
    rename: bool,
    refresh: Callback<()>,
) -> impl IntoView {
    let project_available = move || {
        state
            .registry
            .get()
            .map(|r| r.project_available)
            .unwrap_or(false)
    };
    let global = RwSignal::new(!project_available());
    let as_name = RwSignal::new(pack.name.clone());
    let name = pack.name.clone();
    let summary = counted(counts(Some(&pack)))
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join(", ");
    let install = Callback::new(move |_: ()| {
        let source = source.clone();
        let everywhere = global.get_untracked();
        let chosen = rename.then(|| as_name.get_untracked());
        run_change(
            state,
            refresh,
            async move { crate::ipc::install_pack(&source, chosen.as_deref(), everywhere).await },
            move || {
                if rename {
                    state.preview.set(None);
                    state.preview_selected.set(false);
                }
            },
        );
    });
    view! {
        {rename.then(|| view! {
            <div class="pack-field">
                <label for="pack-install-as">"Install as"</label>
                <input
                    id="pack-install-as"
                    prop:value=move || as_name.get()
                    on:input=move |event| as_name.set(event_target_value(&event))
                />
                <span class="pack-note">"Every item is named after this, so two packs never collide."</span>
            </div>
        })}
        <fieldset class="pack-scope">
            <legend>"Location"</legend>
            <label class:checked=move || !global.get() class:disabled=move || !project_available()>
                <input type="radio" name="pack-scope" prop:checked=move || !global.get() disabled=move || !project_available() on:change=move |_| global.set(false) />
                <span><b>"This project"</b>" "<code>"./.graph/packs"</code></span>
            </label>
            <label class:checked=move || global.get()>
                <input type="radio" name="pack-scope" prop:checked=move || global.get() on:change=move |_| global.set(true) />
                <span><b>"Everywhere"</b>" "<code>"~/.config/graph/packs"</code></span>
            </label>
            {move || (!project_available()).then(|| view! { <p class="pack-note">"This workspace has no ./.graph folder, so packs install everywhere."</p> })}
        </fieldset>
        <button
            type="button"
            class="ds-button primary pack-install"
            disabled=move || state.busy.get()
            on:click=move |_| install.run(())
        >
            {move || {
                let shown = if rename { as_name.get() } else { name.clone() };
                let place = if global.get() { "everywhere" } else { "to this project" };
                if summary.is_empty() {
                    format!("Install {shown} {place}")
                } else {
                    format!("Install {shown} {place} · {summary}")
                }
            }}
        </button>
    }
}

#[component]
fn InstalledControls(state: PacksState, pack: PackInfo, refresh: Callback<()>) -> impl IntoView {
    let global = pack.layer == "global";
    let update_name = pack.name.clone();
    let remove_name = pack.name.clone();
    let update = Callback::new(move |_: ()| {
        let name = update_name.clone();
        run_change(
            state,
            refresh,
            async move { crate::ipc::update_pack(&name, global).await },
            || {},
        );
    });
    let remove = Callback::new(move |_: ()| {
        let name = remove_name.clone();
        run_change(
            state,
            refresh,
            async move { crate::ipc::remove_pack(&name, global).await },
            || {},
        );
    });
    let newest = state.newest(&pack);
    view! {
        <section class="pack-section">
            <h3>"Installed"</h3>
            <dl class="facts">
                <dt>"version"</dt>
                <dd>{pack.tag.as_ref().map(|t| t.rsplit('/').next().unwrap_or(t).to_string()).unwrap_or_else(|| "—".to_string())}</dd>
                <dt>"scope"</dt>
                <dd>{if global { "everywhere" } else { "this project" }}</dd>
                <dt>"folder"</dt>
                <dd><code>{pack.dir.clone()}</code></dd>
                <dt>"source"</dt>
                <dd><code>{pack.git.clone()}</code></dd>
            </dl>
            {if pack.modified {
                view! { <StatusLabel status=Status::Missing text="local edits" /> }.into_any()
            } else {
                view! { <StatusLabel status=Status::Ready text="matches packs.lock" /> }.into_any()
            }}
        </section>
        <div class="pack-actions">
            <Button variant=if newest.is_some() { Variant::Primary } else { Variant::Secondary } on_click=update>
                {newest.map(|v| format!("Update to {v}")).unwrap_or_else(|| "Check for updates".to_string())}
            </Button>
            <Button variant=Variant::Ghost on_click=remove>"Remove"</Button>
        </div>
    }
}

#[component]
pub fn PackDetail(
    state: PacksState,
    refresh: Callback<()>,
    set_secret: Callback<(String, String)>,
) -> impl IntoView {
    move || {
        let (pack, installed, source, rename) = match picked(state)? {
            Pick::Preview => {
                let pack = state.preview.get()?;
                (pack, false, state.preview_source.get(), true)
            }
            Pick::Installed(_) => (state.current()?, true, String::new(), false),
            Pick::Available(name) => {
                let available = state.available_pack()?;
                let pack = available.info.unwrap_or_else(|| PackInfo {
                    name: name.clone(),
                    description: String::new(),
                    layer: "registry".to_string(),
                    tag: None,
                    git: String::new(),
                    official: true,
                    modified: false,
                    license: None,
                    homepage: None,
                    dir: String::new(),
                    requires: Default::default(),
                    unmet: Vec::new(),
                    tools: Vec::new(),
                    plans: Vec::new(),
                    agents: Vec::new(),
                    items: Vec::new(),
                });
                (pack, false, name, false)
            }
        };
        let origin = if rename {
            view! { <span>"From "<code>{pack.git.clone()}</code></span> }.into_any()
        } else if pack.official {
            view! {
                <span>
                    {format!("Official pack{} · ", pack.license.as_ref().map(|l| format!(" · {l}")).unwrap_or_default())}
                    <a href=pack.homepage.clone().unwrap_or_else(|| format!("https://github.com/tylerdavis/graph-packs/tree/main/{}", pack.name)) target="_blank">{format!("graph-packs/{}", pack.name)}</a>
                </span>
            }
            .into_any()
        } else {
            view! { <span>{format!("Pack{}", pack.license.as_ref().map(|l| format!(" · {l}")).unwrap_or_default())}</span> }.into_any()
        };
        Some(view! {
            <section class="pack-detail" aria-label="Pack detail">
                <div class="pack-detail-head">
                    <h2><PackName name=pack.name.clone() official=pack.official /></h2>
                    {(!pack.description.is_empty()).then(|| view! { <p>{pack.description.clone()}</p> })}
                    <span class="pack-origin">{origin}</span>
                </div>
                <Requirements pack=pack.clone() set_secret />
                {(!pack.items.is_empty()).then(|| view! { <Adds items=pack.items.clone() /> })}
                {if installed {
                    view! { <InstalledControls state pack=pack.clone() refresh /> }.into_any()
                } else {
                    view! { <InstallControls state pack=pack.clone() source rename refresh /> }.into_any()
                }}
            </section>
        })
    }
}
