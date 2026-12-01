use crate::ipc;
use crate::timing::sleep;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{SecretItem, SecretLayer, SecretScope, SecretState, SecretUse, SecretsView};

const REVEAL_MS: u32 = 30_000;

const LAYERS: [SecretLayer; 3] = [SecretLayer::Env, SecretLayer::Project, SecretLayer::Shared];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub name: Option<String>,
    pub why: Option<String>,
    pub replace: bool,
    pub scope: SecretScope,
}

#[derive(Clone, Copy)]
pub struct SecretsState {
    pub view: RwSignal<SecretsView>,
    pub selected: RwSignal<Option<String>>,
    pub ask: RwSignal<Option<Ask>>,
    pub revealed: RwSignal<Option<(String, String)>>,
    pub toasts: crate::ds::toast::Toasts,
    pub last_saved: RwSignal<Option<String>>,
}

impl SecretsState {
    pub fn new(toasts: crate::ds::toast::Toasts) -> Self {
        Self {
            view: RwSignal::new(SecretsView::default()),
            selected: RwSignal::new(None),
            ask: RwSignal::new(None),
            revealed: RwSignal::new(None),
            toasts,
            last_saved: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            if let Ok(view) = ipc::secrets_view().await {
                self.apply(view);
            }
        });
    }

    pub fn apply(self, view: SecretsView) {
        let keep = self
            .selected
            .get_untracked()
            .filter(|name| view.secrets.iter().any(|s| &s.name == name));
        self.selected
            .set(keep.or_else(|| view.secrets.first().map(|s| s.name.clone())));
        self.view.set(view);
    }

    pub fn current(self) -> Option<SecretItem> {
        let name = self.selected.get()?;
        self.view.get().secrets.into_iter().find(|s| s.name == name)
    }

    pub fn set(self, name: String, why: Option<String>, replace: bool, scope: SecretScope) {
        self.ask.set(Some(Ask {
            name: Some(name),
            why,
            replace,
            scope,
        }));
    }

    pub fn add(self) {
        self.ask.set(Some(Ask {
            name: None,
            why: None,
            replace: false,
            scope: self.default_scope(),
        }));
    }

    pub fn default_scope(self) -> SecretScope {
        if self.view.get_untracked().isolated {
            SecretScope::Project
        } else {
            SecretScope::Shared
        }
    }

    pub fn reveal(self, name: String) {
        spawn_local(async move {
            match ipc::reveal_secret(&name).await {
                Ok(value) => {
                    self.revealed.set(Some((name.clone(), value)));
                    sleep(REVEAL_MS).await;
                    if self
                        .revealed
                        .get_untracked()
                        .is_some_and(|(n, _)| n == name)
                    {
                        self.revealed.set(None);
                    }
                }
                Err(message) => self
                    .toasts
                    .error(format!("Couldn't reveal {name}"), message),
            }
        });
    }

    pub fn shown(self, name: &str) -> Option<String> {
        self.revealed
            .get()
            .filter(|(n, _)| n == name)
            .map(|(_, value)| value)
    }

    pub fn remove(self, name: String, scope: SecretScope) {
        spawn_local(async move {
            match ipc::remove_secret(&name, scope).await {
                Ok(next) => self.apply(next),
                Err(message) => self
                    .toasts
                    .error(format!("Couldn't remove {name}"), message),
            }
        });
    }

    pub fn keep_env(self, name: String, scope: SecretScope) {
        spawn_local(async move {
            match ipc::keep_env_secret(&name, scope).await {
                Ok(next) => self.apply(next),
                Err(message) => self
                    .toasts
                    .error(format!("Couldn't update {name}"), message),
            }
        });
    }
}

pub fn label(layer: SecretLayer) -> &'static str {
    match layer {
        SecretLayer::Env => "Environment",
        SecretLayer::Project => "This project",
        SecretLayer::Shared => "Shared",
    }
}

fn tone(layer: SecretLayer) -> &'static str {
    match layer {
        SecretLayer::Env => "env",
        SecretLayer::Project => "project",
        SecretLayer::Shared => "store",
    }
}

fn scope_of(layer: SecretLayer) -> Option<SecretScope> {
    match layer {
        SecretLayer::Env => None,
        SecretLayer::Project => Some(SecretScope::Project),
        SecretLayer::Shared => Some(SecretScope::Shared),
    }
}

pub struct Badge {
    pub tone: &'static str,
    pub text: String,
}

pub fn shadowed(secret: &SecretItem) -> Option<SecretLayer> {
    let used = secret.in_use?;
    LAYERS
        .into_iter()
        .find(|layer| *layer > used && secret.value(*layer).is_some())
}

pub fn badges(secret: &SecretItem) -> Vec<Badge> {
    let Some(used) = secret.in_use else {
        return vec![Badge {
            tone: "missing",
            text: if secret.read_error.is_some() {
                "Can't read".to_string()
            } else {
                "Missing".to_string()
            },
        }];
    };
    let mut list = vec![Badge {
        tone: tone(used),
        text: label(used).to_string(),
    }];
    if let Some(below) = shadowed(secret) {
        list.push(Badge {
            tone: "shadow",
            text: format!("shadows {}", label(below).to_lowercase()),
        });
    }
    list
}

pub fn missing(view: &SecretsView) -> usize {
    view.secrets
        .iter()
        .filter(|s| s.state == SecretState::Missing)
        .count()
}

pub fn in_use(secret: &SecretItem) -> Option<String> {
    secret.value(secret.in_use?).cloned()
}

pub fn why(name: &str, pack: &str) -> String {
    format!("The {pack} pack needs {name} before its tools can run.")
}

#[component]
pub fn LockIcon() -> impl IntoView {
    view! {
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="4" y="10" width="16" height="11" rx="2" />
            <path d="M8 10V7a4 4 0 0 1 8 0v3" />
        </svg>
    }
}

#[component]
pub fn EyeIcon() -> impl IntoView {
    view! {
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" />
            <circle cx="12" cy="12" r="3" />
        </svg>
    }
}

#[component]
pub fn Uses(uses: Vec<SecretUse>, #[prop(optional)] files: bool) -> impl IntoView {
    uses.into_iter()
        .enumerate()
        .map(|(index, used)| {
            view! {
                {(index > 0).then_some(";")}
                <code class="secret-chip">{used.owner.clone()}</code>
                {used.pack.then_some(" pack")}
                {(!used.field.is_empty()).then(|| view! { " · " <code class="secret-chip">{used.field.clone()}</code> })}
                {if files { format!(" in {}", used.file) } else { format!(" · {}", used.scope) }}
            }
        })
        .collect_view()
}

#[component]
pub fn SecretsTab(state: SecretsState) -> impl IntoView {
    view! {
        <div class="secret-store-note">
            <LockIcon />
            <span class="secret-store-text">
                "Stored in "<b>"macOS Keychain"</b>" under service "<code class="secret-chip">"graph"</code>". Values never go into config or project files; config refers to them as "<code class="secret-chip">"${NAME}"</code>"."
            </span>
            <span class="secret-store-other">"Windows: Credential Manager · Linux: Secret Service"</span>
        </div>
        <p class="secret-order">
            <span>"Each name resolves in order:"</span>
            <code>"environment → this project → shared → missing"</code>
            <span class="muted">"· the first one set wins"</span>
        </p>
        {move || (!state.view.get().store_available).then(|| view! {
            <p class="run-error">{format!("The Keychain isn't available: {}", state.view.get().store_reason.unwrap_or_default())}</p>
        })}
        <ul class="secret-list" aria-label="Secrets this project uses">
            {move || {
                let secrets = state.view.get().secrets;
                if secrets.is_empty() {
                    return view! { <li class="secret-empty">"Nothing in this workspace's config, tools or packs refers to a ${NAME}."</li> }.into_any();
                }
                secrets.into_iter().map(|secret| view! { <SecretRow secret state /> }).collect_view().into_any()
            }}
        </ul>
        <p class="secret-foot">
            "Listed from this workspace's config layers, tools and installed packs' requirements. In a terminal: "<code>"dive secret set NAME"</code>"."
        </p>
    }
}

#[component]
fn RevealButton(state: SecretsState, name: String) -> impl IntoView {
    let label = format!("Reveal {name}");
    view! {
        <button
            type="button"
            class="secret-icon-button"
            aria-label=label
            title="Reveal"
            on:click=move |event| {
                event.stop_propagation();
                state.reveal(name.clone());
            }
        >
            <EyeIcon />
        </button>
    }
}

#[component]
fn SecretRow(secret: SecretItem, state: SecretsState) -> impl IntoView {
    let name = secret.name.clone();
    let selected = {
        let name = name.clone();
        move || state.selected.get().as_deref() == Some(name.as_str())
    };
    let masked = in_use(&secret).unwrap_or_else(|| "not set".to_string());
    let value = {
        let name = name.clone();
        move || state.shown(&name).unwrap_or_else(|| masked.clone())
    };
    let stop = |run: Box<dyn Fn()>| {
        move |event: leptos::ev::MouseEvent| {
            event.stop_propagation();
            run();
        }
    };
    let actions = match secret.in_use {
        None => {
            let n = name.clone();
            view! {
                <button type="button" class="ds-button primary secret-action" on:click=stop(Box::new(move || state.set(n.clone(), None, false, state.default_scope())))>"Set"</button>
            }
            .into_any()
        }
        Some(SecretLayer::Env) => {
            let n = name.clone();
            view! {
                <RevealButton state name=name.clone() />
                <button type="button" class="ds-button secondary secret-action" on:click=stop(Box::new(move || state.keep_env(n.clone(), state.default_scope())))>"Save to Keychain"</button>
            }
            .into_any()
        }
        Some(layer) => {
            let scope = scope_of(layer).unwrap_or_default();
            let replace = name.clone();
            let drop = name.clone();
            view! {
                <RevealButton state name=name.clone() />
                <button type="button" class="ds-button secondary secret-action" on:click=stop(Box::new(move || state.set(replace.clone(), None, true, scope)))>"Replace"</button>
                <button type="button" class="ds-button secondary secret-action" on:click=stop(Box::new(move || state.remove(drop.clone(), scope)))>"Remove from Keychain"</button>
            }
            .into_any()
        }
    };
    let pick = name.clone();
    view! {
        <li class="secret-row" class:selected=selected on:click=move |_| state.selected.set(Some(pick.clone()))>
            <div class="secret-row-body">
                <span class="secret-row-name">
                    <b>{name.clone()}</b>
                    {badges(&secret).into_iter().map(|b| view! { <span class=format!("secret-badge {}", b.tone)>{b.text}</span> }).collect_view()}
                </span>
                {if secret.used_by.is_empty() {
                    view! { <span class="secret-uses">"stored in the Keychain · nothing uses it yet"</span> }.into_any()
                } else {
                    view! { <span class="secret-uses">"used by "<Uses uses=secret.used_by.clone() /></span> }.into_any()
                }}
            </div>
            <code class="secret-value">{value}</code>
            <div class="secret-actions">{actions}</div>
        </li>
    }
}

struct Rung {
    title: &'static str,
    badge: (&'static str, &'static str),
    text: String,
    value: Option<String>,
    active: bool,
    remove: Option<SecretScope>,
}

fn set_text(layer: SecretLayer) -> &'static str {
    match layer {
        SecretLayer::Env => "set in the environment graph was started with",
        SecretLayer::Project => "saved for this project only",
        SecretLayer::Shared => "saved for every project on this Mac",
    }
}

fn unset_text(layer: SecretLayer) -> &'static str {
    match layer {
        SecretLayer::Env => "Not set in the environment graph was started with",
        SecretLayer::Project => "Nothing saved for this project",
        SecretLayer::Shared => "Nothing saved for every project",
    }
}

fn ladder(secret: &SecretItem, isolated: bool) -> Vec<Rung> {
    let name = &secret.name;
    let used = secret.in_use;
    let mut rungs: Vec<Rung> = LAYERS
        .into_iter()
        .filter(|layer| !(isolated && *layer == SecretLayer::Shared))
        .map(|layer| {
            let value = secret.value(layer).cloned();
            let active = used == Some(layer);
            let above = used.is_some_and(|u| u < layer);
            let (badge, text) = match (&value, active, above) {
                (Some(_), true, _) => (("env", "In use"), set_text(layer).to_string()),
                (Some(_), false, _) => (
                    ("shadow", "Shadowed"),
                    format!(
                        "A saved value · not used while {} has one",
                        used.map(label).unwrap_or_default().to_lowercase()
                    ),
                ),
                (None, _, true) => (("neutral", "Not reached"), unset_text(layer).to_string()),
                (None, _, false) => (("neutral", "Not set"), unset_text(layer).to_string()),
            };
            Rung {
                title: label(layer),
                badge,
                text,
                remove: value.as_ref().and(scope_of(layer)),
                value: value.filter(|_| active),
                active,
            }
        })
        .collect();
    let missing = used.is_none();
    rungs.push(Rung {
        title: "Missing",
        badge: if missing {
            ("missing", "Reached")
        } else {
            ("neutral", "Not reached")
        },
        text: if missing {
            format!("Fails with: {name} is not set")
        } else {
            format!("Would fail with: {name} is not set")
        },
        value: None,
        active: missing,
        remove: None,
    });
    rungs
}

fn shadow_note(secret: &SecretItem) -> Option<String> {
    let used = secret.in_use?;
    let below = shadowed(secret)?;
    let name = &secret.name;
    Some(match used {
        SecretLayer::Env => format!(
            "The environment's value wins. To use the {} value, unset {name} where graph is started.",
            label(below).to_lowercase()
        ),
        _ => format!(
            "The {} value wins. Remove it to fall back to the {} value.",
            label(used).to_lowercase(),
            label(below).to_lowercase()
        ),
    })
}

#[component]
pub fn SecretDetail(state: SecretsState) -> impl IntoView {
    move || {
        let Some(secret) = state.current() else {
            return view! { <p class="muted">"Select a secret to see where it resolves from."</p> }
                .into_any();
        };
        let name = secret.name.clone();
        let shown = {
            let name = name.clone();
            Signal::derive(move || state.shown(&name))
        };
        let masked = in_use(&secret).unwrap_or_default();
        let note = shadow_note(&secret);
        view! {
            <div class="secret-detail">
                <div class="secret-detail-head">
                    <h2>{name.clone()}</h2>
                    <span class="secret-uses">"Used by "<Uses uses=secret.used_by.clone() files=true /></span>
                </div>
                {secret.description.clone().map(|text| view! { <div class="secret-about">{crate::chats::turn::markdown_view(&text)}</div> })}
                <section class="secret-section">
                    <h3>"Resolves from"</h3>
                    <ol class="secret-ladder">
                        {ladder(&secret, state.view.get().isolated).into_iter().enumerate().map(|(index, rung)| {
                            let drop = name.clone();
                            view! {
                                <li class:active=rung.active>
                                    <span class="secret-step">{index + 1}</span>
                                    <span class="secret-rung">
                                        <span class="secret-rung-title">
                                            <b>{rung.title}</b>
                                            <span class=format!("secret-badge {}", rung.badge.0)>{rung.badge.1}</span>
                                        </span>
                                        <span class="secret-rung-text">
                                            {rung.value.map(|v| view! { <code class="secret-chip">{v}</code>" · " })}
                                            {rung.text}
                                        </span>
                                    </span>
                                    {rung.remove.map(|scope| view! {
                                        <button type="button" class="ds-button ghost secret-rung-remove" on:click=move |_| state.remove(drop.clone(), scope)>"Remove"</button>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ol>
                </section>
                {note.map(|text| view! {
                    <div class="secret-shadow" role="note">
                        <b>"Two values for one name"</b>
                        <span>{text}</span>
                    </div>
                })}
                <section class="secret-section">
                    <h3>"Value"</h3>
                    {match secret.in_use {
                        None => {
                            let set = name.clone();
                            view! {
                                <p class="secret-hint">{format!("{name} isn't set anywhere graph looks.")}</p>
                                <button type="button" class="ds-button primary secret-wide" on:click=move |_| state.set(set.clone(), None, false, state.default_scope())>{format!("Set {}", name.clone())}</button>
                            }
                            .into_any()
                        }
                        Some(used) => {
                            let reveal = name.clone();
                            let main = name.clone();
                            let own = name.clone();
                            let action = match scope_of(used) {
                                Some(scope) => view! {
                                    <button type="button" class="ds-button secondary secret-wide" on:click=move |_| state.set(main.clone(), None, true, scope)>
                                        {format!("Replace {} value", label(used).to_lowercase())}
                                    </button>
                                }
                                .into_any(),
                                None => view! {
                                    <button type="button" class="ds-button secondary secret-wide" on:click=move |_| state.keep_env(main.clone(), state.default_scope())>"Save to Keychain"</button>
                                }
                                .into_any(),
                            };
                            view! {
                                <div class="secret-value-field">
                                    <label class="visually-hidden" for="secret-value">{format!("{name} value")}</label>
                                    <input
                                        id="secret-value"
                                        type=move || if shown.get().is_some() { "text" } else { "password" }
                                        readonly
                                        prop:value=move || shown.get().unwrap_or_else(|| masked.clone())
                                    />
                                    <button type="button" class="secret-icon-button" aria-label=format!("Reveal {name}") title="Reveal" on:click=move |_| state.reveal(reveal.clone())>
                                        <EyeIcon />
                                    </button>
                                </div>
                                <p class="secret-hint">"Reveal shows the value in use for 30 seconds. macOS may ask for your login password first."</p>
                                <div class="secret-value-actions">
                                    {action}
                                    {(used == SecretLayer::Shared).then(|| view! {
                                        <button type="button" class="ds-button secondary secret-wide" on:click=move |_| state.set(own.clone(), None, false, SecretScope::Project)>"Use a different value here"</button>
                                    })}
                                </div>
                            }
                            .into_any()
                        }
                    }}
                </section>
            </div>
        }
        .into_any()
    }
}

#[component]
pub fn SecretDialog(state: SecretsState, saved: Callback<String>) -> impl IntoView {
    move || {
        let ask = state.ask.get()?;
        let typed_name = RwSignal::new(String::new());
        let value = RwSignal::new(String::new());
        let visible = RwSignal::new(false);
        let error = RwSignal::new(None::<String>);
        let global = state.view.get_untracked().global;
        let isolated = state.view.get_untracked().isolated;
        let scope = RwSignal::new(if global {
            SecretScope::Shared
        } else if isolated {
            SecretScope::Project
        } else {
            ask.scope
        });
        let project = state.view.get_untracked().project;
        let root = state.view.get_untracked().root;
        let first = NodeRef::<leptos::html::Input>::new();
        let entry = NodeRef::<leptos::html::Input>::new();
        Effect::new(move || {
            if let Some(input) = first.get().or_else(|| entry.get()) {
                let _ = input.focus();
            }
        });
        let fixed = ask.name.clone();
        let name = {
            let fixed = fixed.clone();
            move || {
                fixed
                    .clone()
                    .unwrap_or_else(|| typed_name.get().trim().to_string())
            }
        };
        let close = move || state.ask.set(None);
        let save = {
            let name = name.clone();
            move || {
                let name = name();
                let entered = value.get_untracked();
                if name.is_empty() || entered.is_empty() {
                    return;
                }
                spawn_local(async move {
                    match ipc::set_secret(&name, &entered, scope.get_untracked()).await {
                        Ok(next) => {
                            state.selected.set(Some(name.clone()));
                            state.last_saved.set(Some(name.clone()));
                            state.apply(next);
                            state.ask.set(None);
                            saved.run(name);
                        }
                        Err(message) => error.set(Some(message)),
                    }
                });
            }
        };
        let title = match (&fixed, ask.replace) {
            (Some(n), true) => view! { "Replace "<code>{n.clone()}</code> }.into_any(),
            (Some(n), false) => view! { "Set "<code>{n.clone()}</code> }.into_any(),
            (None, _) => view! { "Add a secret" }.into_any(),
        };
        let shown_name = {
            let name = name.clone();
            move || {
                let name = name();
                if name.is_empty() {
                    "NAME".to_string()
                } else {
                    name
                }
            }
        };
        let submit = save.clone();
        let click = save.clone();
        let account = {
            let shown_name = shown_name.clone();
            let project = project.clone();
            move || match scope.get() {
                SecretScope::Shared => shown_name(),
                SecretScope::Project => format!(
                    "{}@{}",
                    shown_name(),
                    project
                        .clone()
                        .unwrap_or_else(|| "<new project id>".to_string())
                ),
            }
        };
        let files = {
            let shown_name = shown_name.clone();
            let fresh = project.is_none();
            move || {
                let keeps = format!("config keeps ${{{}}}", shown_name());
                if fresh && scope.get() == SecretScope::Project {
                    format!("adds a [project] id to .dive/config.toml; {keeps}")
                } else {
                    format!("none; {keeps}")
                }
            }
        };
        let command = {
            let shown_name = shown_name.clone();
            move || match scope.get() {
                SecretScope::Shared => format!("dive secret set {}", shown_name()),
                SecretScope::Project => format!("dive secret set {} --project", shown_name()),
            }
        };
        let choice = move |value: SecretScope, title: &'static str, detail: String| {
            view! {
                <label class:checked=move || scope.get() == value>
                    <input
                        type="radio"
                        name="secret-scope"
                        prop:checked=move || scope.get() == value
                        on:change=move |_| scope.set(value)
                    />
                    <b>{title}</b>
                    <code>{detail}</code>
                </label>
            }
        };
        let ready = {
            let name = name.clone();
            move || !name().is_empty() && !value.get().is_empty()
        };
        Some(view! {
            <div class="secret-scrim" on:click=move |_| close()>
                <form
                    class="secret-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-labelledby="secret-dialog-title"
                    on:click=|event| event.stop_propagation()
                    on:keydown=move |event| if event.key() == "Escape" { close() }
                    on:submit=move |event| { event.prevent_default(); submit(); }
                >
                    <div class="secret-dialog-head">
                        <h2 id="secret-dialog-title">{title}</h2>
                        {ask.why.clone().map(|why| view! { <p>{why}</p> })}
                    </div>
                    {fixed.is_none().then(|| view! {
                        <div class="secret-field">
                            <label for="secret-name">"Name"</label>
                            <input
                                id="secret-name"
                                autocomplete="off"
                                spellcheck="false"
                                placeholder="SLACK_BOT_TOKEN"
                                node_ref=first
                                prop:value=move || typed_name.get()
                                on:input=move |event| typed_name.set(event_target_value(&event).to_uppercase())
                            />
                        </div>
                    })}
                    <div class="secret-field">
                        <label for="secret-input">"Value"</label>
                        <div class="secret-value-field">
                            <input
                                id="secret-input"
                                node_ref=entry
                                type=move || if visible.get() { "text" } else { "password" }
                                autocomplete="off"
                                spellcheck="false"
                                prop:value=move || value.get()
                                on:input=move |event| value.set(event_target_value(&event))
                            />
                            <button
                                type="button"
                                class="secret-icon-button large"
                                aria-label="Reveal value"
                                aria-pressed=move || visible.get().to_string()
                                title="Reveal"
                                on:click=move |_| visible.update(|v| *v = !*v)
                            >
                                <EyeIcon />
                            </button>
                        </div>
                    </div>
                    {(!global && !isolated).then(|| view! {
                        <fieldset class="pack-scope secret-scope">
                            <legend>"Location"</legend>
                            {choice(SecretScope::Project, "This project", root.clone())}
                            {choice(SecretScope::Shared, "Every project on this Mac", "unless a project sets its own".to_string())}
                        </fieldset>
                    })}
                    <dl class="secret-where">
                        <div><dt>"Saved to"</dt><dd>"macOS Keychain · service "<code class="secret-chip">"graph"</code>" · account "<code class="secret-chip">{account}</code></dd></div>
                        <div><dt>"Used by"</dt><dd>{move || match scope.get() {
                            SecretScope::Project if isolated => "only this project; it's isolated, so it never reads shared values".to_string(),
                            SecretScope::Project => "only this project; it wins over the shared value".to_string(),
                            SecretScope::Shared => "every project on this Mac that references the name".to_string(),
                        }}</dd></div>
                        <div><dt>"Files"</dt><dd>{files}</dd></div>
                    </dl>
                    {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
                    <div class="secret-dialog-actions">
                        <button type="button" class="ds-button secondary secret-action large" on:click=move |_| close()>"Cancel"</button>
                        <button type="button" class="ds-button primary secret-action large" disabled=move || !ready() on:click=move |_| click()>"Save to Keychain"</button>
                    </div>
                    <span class="secret-terminal">"Or in a terminal: "<code>{command}</code></span>
                </form>
            </div>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(env: bool, project: bool, shared: bool) -> SecretItem {
        let in_use = [
            (env, SecretLayer::Env),
            (project, SecretLayer::Project),
            (shared, SecretLayer::Shared),
        ]
        .into_iter()
        .find(|(set, _)| *set)
        .map(|(_, layer)| layer);
        SecretItem {
            name: "TOKEN".to_string(),
            state: if in_use.is_some() {
                SecretState::Store
            } else {
                SecretState::Missing
            },
            used_by: Vec::new(),
            in_use,
            read_error: None,
            env_value: env.then(|| "••••env".to_string()),
            project_value: project.then(|| "••••proj".to_string()),
            shared_value: shared.then(|| "••••shared".to_string()),
            description: None,
        }
    }

    fn texts(secret: &SecretItem) -> Vec<String> {
        badges(secret).into_iter().map(|b| b.text).collect()
    }

    #[test]
    fn badges_name_the_layer_in_use_and_what_it_hides() {
        assert_eq!(texts(&secret(false, false, false)), ["Missing"]);
        assert_eq!(
            texts(&secret(false, true, true)),
            ["This project", "shadows shared"]
        );
        assert_eq!(
            texts(&secret(true, false, true)),
            ["Environment", "shadows shared"]
        );
        assert_eq!(texts(&secret(false, false, true)), ["Shared"]);
    }

    #[test]
    fn the_ladder_marks_the_rung_in_use_and_offers_removal_per_scope() {
        let rungs = ladder(&secret(false, true, true), false);
        assert_eq!(rungs.len(), 4);
        assert!(rungs[1].active);
        assert_eq!(rungs[2].badge.1, "Shadowed");
        assert_eq!(rungs[0].badge.1, "Not set");
        assert_eq!(rungs[1].remove, Some(SecretScope::Project));
        assert_eq!(rungs[2].remove, Some(SecretScope::Shared));
        assert!(ladder(&secret(false, false, false), false)[3].active);
        assert_eq!(
            ladder(&secret(false, false, true), false)[1].badge.1,
            "Not set"
        );
        assert_eq!(
            ladder(&secret(true, false, false), false)[1].badge.1,
            "Not reached"
        );
    }

    #[test]
    fn an_isolated_projects_ladder_has_no_shared_rung() {
        let rungs = ladder(&secret(false, true, false), true);
        assert_eq!(rungs.len(), 3);
        assert!(rungs.iter().all(|rung| rung.title != "Shared"));
        assert!(rungs[1].active);
    }

    #[test]
    fn the_value_in_use_and_the_note_follow_the_layers() {
        assert_eq!(
            in_use(&secret(false, true, true)).as_deref(),
            Some("••••proj")
        );
        assert_eq!(in_use(&secret(false, false, false)), None);
        assert!(shadow_note(&secret(false, true, true))
            .unwrap()
            .contains("fall back to the shared value"));
        assert_eq!(shadow_note(&secret(false, false, true)), None);
    }
}
