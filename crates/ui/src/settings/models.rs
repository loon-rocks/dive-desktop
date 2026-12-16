use super::secrets::SecretsState;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    falls_back_to, standard_role_note, standard_role_type, EntryOrigin, FallbackItem, KeyState,
    ModelType, ModelsView, PriceEdit, PriceItem, PriceTierItem, PricesFetched, ProviderEdit,
    ProviderItem, ProviderProbe, ProviderType, RoleEdit, RoleItem, SecretScope, WorkspaceState,
    STANDARD_ROLES,
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    None,
    Provider(String),
    Role(String),
    Price(String),
    NewProvider(ProviderType),
    NewRole(Option<String>),
    NewPrice(Option<String>),
}

#[derive(Clone, Copy)]
pub struct ModelsState {
    pub view: RwSignal<ModelsView>,
    pub selected: RwSignal<Selection>,
    pub error: RwSignal<Option<String>>,
    pub models: RwSignal<HashMap<String, Result<Vec<String>, String>>>,
    pub loaded: RwSignal<bool>,
    pub role_draft: RwSignal<Option<RoleEdit>>,
}

impl ModelsState {
    pub fn new() -> Self {
        Self {
            view: RwSignal::new(ModelsView::default()),
            selected: RwSignal::new(Selection::None),
            error: RwSignal::new(None),
            models: RwSignal::new(HashMap::new()),
            loaded: RwSignal::new(false),
            role_draft: RwSignal::new(None),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            if let Ok(view) = ipc::models_view().await {
                self.apply(view);
            }
        });
    }

    pub fn apply(self, view: ModelsView) {
        let keep = match self.selected.get_untracked() {
            Selection::Provider(name) if view.provider(&name).is_none() => Selection::None,
            Selection::Role(name) if view.role(&name).is_none() => Selection::None,
            Selection::Price(model) if view.price(&model).is_none() => Selection::None,
            other => other,
        };
        self.selected.set(keep);
        self.view.set(view);
        self.loaded.set(true);
    }

    pub fn saved(self, view: ModelsView, next: Selection) {
        self.error.set(None);
        self.view.set(view);
        self.loaded.set(true);
        self.selected.set(next);
    }

    pub fn models_for(self, provider: String) {
        if provider.is_empty() || self.models.with_untracked(|m| m.contains_key(&provider)) {
            return;
        }
        let lists = self
            .view
            .with_untracked(|view| view.provider(&provider).map(|p| p.kind.lists_models()))
            .unwrap_or(false);
        if !lists {
            return;
        }
        self.models.update(|m| {
            m.insert(provider.clone(), Ok(Vec::new()));
        });
        spawn_local(async move {
            let found = ipc::provider_models(&provider).await;
            self.models.update(|m| {
                m.insert(provider, found);
            });
        });
    }
}

impl Default for ModelsState {
    fn default() -> Self {
        Self::new()
    }
}

fn editable(view: &ModelsView, origin: EntryOrigin) -> bool {
    view.blocked.is_none() && (origin == EntryOrigin::Workspace || view.global_workspace)
}

#[component]
fn Pill(#[prop(into)] text: String, #[prop(into)] class: String) -> impl IntoView {
    view! { <span class=format!("pm-pill {class}")>{text}</span> }
}

#[component]
fn GlobeIcon() -> impl IntoView {
    view! {
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
            <circle cx="12" cy="12" r="9" />
            <path d="M3 12h18M12 3c3 3.2 3 14.8 0 18M12 3c-3 3.2-3 14.8 0 18" />
        </svg>
    }
}

#[component]
pub fn OriginPill(origin: EntryOrigin, global_workspace: bool) -> impl IntoView {
    match (origin, global_workspace) {
        (_, true) => ().into_any(),
        (EntryOrigin::Workspace, false) => {
            view! { <Pill text="Project" class="project" /> }.into_any()
        }
        (EntryOrigin::Global, false) => view! {
            <span class="pm-pill global"><GlobeIcon />"Global"</span>
        }
        .into_any(),
    }
}

fn kind_pill(kind: Option<ModelType>) -> impl IntoView {
    kind.map(|kind| view! { <span class=format!("pm-pill neutral model-kind {}", kind.class())><crate::ds::icons::ModelIcon kind size=11 />{kind.label()}</span> })
}

fn text_only_pill(role: &RoleItem) -> Option<AnyView> {
    (!role.takes_images() && role.kind != Some(ModelType::Image))
        .then(|| view! { <Pill text="Text only" class="neutral text-only" /> }.into_any())
}

fn key_pill(provider: &ProviderItem) -> AnyView {
    match provider.key {
        KeyState::Set => view! { <Pill text="Key set" class="set" /> }.into_any(),
        KeyState::InEnv => view! { <Pill text="From environment" class="set" /> }.into_any(),
        KeyState::Missing => view! { <Pill text="Missing" class="missing" /> }.into_any(),
        KeyState::None => view! { <Pill text="No key" class="neutral" /> }.into_any(),
        KeyState::InFile => view! { <Pill text="In file" class="missing" /> }.into_any(),
        KeyState::Unreadable => view! { <Pill text="Can't read" class="missing" /> }.into_any(),
    }
}

#[component]
fn ImageMark() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
            <rect x="2" y="3" width="12" height="10" rx="1.5" />
            <circle cx="6" cy="6.5" r="1.2" />
            <path d="M3 12l3.5-3.5 2.5 2.5 2-2 2.5 2.5" />
        </svg>
    }
}

#[component]
fn PlusIcon() -> impl IntoView {
    view! {
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
            <path d="M12 5v14M5 12h14" />
        </svg>
    }
}

#[component]
fn SectionHead(
    #[prop(into)] title: String,
    #[prop(into)] add: String,
    on_add: Callback<()>,
    #[prop(optional)] disabled: bool,
) -> impl IntoView {
    view! {
        <div class="pm-section-head">
            <h3>{title}</h3>
            <button
                type="button"
                class="icon-button"
                aria-label=add.clone()
                title=add
                disabled=disabled
                on:click=move |_| on_add.run(())
            >
                <PlusIcon />
            </button>
        </div>
    }
}

fn model_text(provider: &str, model: &str) -> impl IntoView {
    view! {
        <span class="pm-model"><span class="pm-provider">{format!("{provider} ·")}</span>" "<code>{model.to_string()}</code></span>
    }
}

#[component]
pub fn ModelsTab(state: ModelsState) -> impl IntoView {
    view! {
        {move || state.view.get().blocked.map(|reason| view! { <p class="run-error">{reason}</p> })}
        {move || state.view.get().problems.into_iter().map(|p| view! { <p class="run-error">{p}</p> }).collect_view()}
        {move || {
            let view = state.view.get();
            if !state.loaded.get() {
                return ().into_any();
            }
            if view.is_empty() {
                return view! { <EmptyBody state /> }.into_any();
            }
            view! {
                <ProviderSection state />
                <RoleSection state />
                <PriceSection state />
            }
            .into_any()
        }}
    }
}

#[component]
fn ProviderSection(state: ModelsState) -> impl IntoView {
    let blocked = move || state.view.with(|v| v.blocked.is_some());
    view! {
        <section class="pm-section">
            <SectionHead
                title="Providers"
                add="Add provider"
                disabled=blocked()
                on_add=Callback::new(move |_| state.selected.set(Selection::NewProvider(ProviderType::Anthropic)))
            />
            <ul class="pm-list">
                {move || {
                    let view = state.view.get();
                    view.providers.iter().map(|provider| {
                        let name = provider.name.clone();
                        let selected = state.selected.get() == Selection::Provider(name.clone());
                        let detail = match (&provider.kind, &provider.base_url) {
                            (kind, _) if !kind.serves().is_chat() => view! { <span>{kind.label()}" "<span class="muted">{format!("· {}", kind.serves().plural())}</span></span> }.into_any(),
                            (kind, Some(url)) => view! { <span>{kind.label()}" "<span class="muted">"· "<code>{url.trim_start_matches("https://").trim_start_matches("http://").to_string()}</code></span></span> }.into_any(),
                            (kind, None) => view! { <span>{kind.label()}</span> }.into_any(),
                        };
                        let reference = provider.key_names.first().map(|n| view! { <code class="secret-chip">{format!("${{{n}}}")}</code> });
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="pm-row"
                                    class:selected=selected
                                    class:inherited=provider.origin == EntryOrigin::Global && !view.global_workspace
                                    on:click=move |_| state.selected.set(Selection::Provider(name.clone()))
                                >
                                    <b class="pm-name">{provider.name.clone()}</b>
                                    <span class="pm-detail">{detail}</span>
                                    <span class="pm-extra">{reference}{key_pill(provider)}</span>
                                    <span class="pm-tags"><OriginPill origin=provider.origin global_workspace=view.global_workspace /></span>
                                </button>
                            </li>
                        }
                    }).collect_view()
                }}
            </ul>
        </section>
    }
}

#[component]
fn RoleSection(state: ModelsState) -> impl IntoView {
    let blocked = move || state.view.with(|v| v.blocked.is_some());
    view! {
        <section class="pm-section">
            <SectionHead
                title="Model roles"
                add="Add role"
                disabled=blocked()
                on_add=Callback::new(move |_| state.selected.set(Selection::NewRole(None)))
            />
            <ul class="pm-list">
                {move || {
                    let view = state.view.get();
                    let mut names: Vec<String> = STANDARD_ROLES.iter().map(|r| r.to_string()).collect();
                    names.extend(
                        view.roles
                            .iter()
                            .filter(|r| !STANDARD_ROLES.contains(&r.role.as_str()))
                            .map(|r| r.role.clone()),
                    );
                    names.into_iter().map(|name| {
                        let role = view.role(&name).cloned();
                        let selected = match &role {
                            Some(_) => state.selected.get() == Selection::Role(name.clone()),
                            None => state.selected.get() == Selection::NewRole(Some(name.clone())),
                        };
                        let pick = {
                            let name = name.clone();
                            let set = role.is_some();
                            move |_| state.selected.set(if set { Selection::Role(name.clone()) } else { Selection::NewRole(Some(name.clone())) })
                        };
                        match role {
                            Some(role) => {
                                let fallbacks = role.fallbacks.clone();
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class="pm-row"
                                            class:selected=selected
                                            class:inherited=role.origin == EntryOrigin::Global && !view.global_workspace
                                            on:click=pick
                                        >
                                            <b class="pm-name">{role.role.clone()}</b>
                                            <span class="pm-detail">{model_text(&role.provider, &role.model)}</span>
                                            <span class="pm-extra">{kind_pill(role.kind)}{text_only_pill(&role)}</span>
                                            <span class="pm-tags"><OriginPill origin=role.origin global_workspace=view.global_workspace /></span>
                                        </button>
                                        {(!fallbacks.is_empty()).then(|| view! { <FallbackTree fallbacks=fallbacks kinds=view.clone() /> })}
                                    </li>
                                }
                                .into_any()
                            }
                            None => {
                                let note = match (name.as_str(), falls_back_to(&name)) {
                                    ("default", _) => "not set".to_string(),
                                    ("decider", _) => "not set · decide gates need it".to_string(),
                                    ("image", _) => "not set · builtin__generate_image needs it".to_string(),
                                    (_, Some(parent)) => format!("uses {parent}"),
                                    _ => "not set".to_string(),
                                };
                                view! {
                                    <li>
                                        <button type="button" class="pm-row unset" class:selected=selected on:click=pick>
                                            <b class="pm-name">{name.clone()}</b>
                                            <span class="pm-detail muted">{note}</span>
                                            <span class="pm-extra"></span>
                                            <span class="pm-tags"></span>
                                        </button>
                                    </li>
                                }
                                .into_any()
                            }
                        }
                    }).collect_view()
                }}
            </ul>
        </section>
    }
}

#[component]
fn FallbackTree(fallbacks: Vec<FallbackItem>, kinds: ModelsView) -> impl IntoView {
    view! {
        <ul class="pm-fallbacks">
            {fallbacks.into_iter().enumerate().map(|(index, fallback)| {
                let kind = kinds.provider(&fallback.provider).map(|p| p.kind.serves());
                view! {
                    <li class="pm-fallback">
                        <span class="pm-fallback-label"><span class="pm-elbow" aria-hidden="true"></span>{format!("fallback {}", index + 1)}</span>
                        <span class="pm-detail">{model_text(&fallback.provider, &fallback.model)}</span>
                        <span class="pm-extra">
                            {kind_pill(kind)}
                            {(!fallback.takes_images() && kind != Some(ModelType::Image)).then(|| view! { <Pill text="Text only" class="neutral text-only" /> })}
                        </span>
                        <span class="pm-tags"></span>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

fn plain(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn money(value: f64) -> String {
    format!("${}", plain(value))
}

fn parse_tokens(text: &str) -> Option<u64> {
    let text = text.trim().replace([',', '_'], "");
    let (digits, scale) = match text.chars().last()? {
        'k' | 'K' => (&text[..text.len() - 1], 1_000.0),
        'm' | 'M' => (&text[..text.len() - 1], 1_000_000.0),
        _ => (text.as_str(), 1.0),
    };
    let count = digits.trim().parse::<f64>().ok()? * scale;
    (count.is_finite() && count >= 1.0 && count.fract() == 0.0).then_some(count as u64)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BaseRates {
    input: f64,
    output: f64,
    cache_write: f64,
    cache_read: f64,
}

impl BaseRates {
    fn new(input: f64, output: f64, cache_write: Option<f64>, cache_read: Option<f64>) -> Self {
        Self {
            input,
            output,
            cache_write: cache_write.unwrap_or(input * 1.25),
            cache_read: cache_read.unwrap_or(input / 10.0),
        }
    }

    fn tier(self, input: Option<f64>, output: Option<f64>) -> Self {
        let tier_input = input.unwrap_or(self.input);
        let scaled = |rate: f64| {
            if self.input == 0.0 {
                rate
            } else {
                rate * tier_input / self.input
            }
        };
        Self {
            input: tier_input,
            output: output.unwrap_or(self.output),
            cache_write: scaled(self.cache_write),
            cache_read: scaled(self.cache_read),
        }
    }
}

fn tier_text(tier: &PriceTierItem) -> String {
    let rates = [
        tier.input.map(|rate| format!("{} in", money(rate))),
        tier.output.map(|rate| format!("{} out", money(rate))),
        tier.cache_write
            .map(|rate| format!("cache write {}", money(rate))),
        tier.cache_read
            .map(|rate| format!("cache read {}", money(rate))),
    ];
    let rates: Vec<String> = rates.into_iter().flatten().collect();
    if rates.is_empty() {
        "same rates".to_string()
    } else {
        rates.join(" · ")
    }
}

#[component]
fn PriceSection(state: ModelsState) -> impl IntoView {
    let blocked = move || state.view.with(|v| v.blocked.is_some());
    let fetching = RwSignal::new(false);
    let fetched = RwSignal::new(None::<String>);
    let fetch = move |_| {
        fetching.set(true);
        spawn_local(async move {
            match ipc::fetch_prices().await {
                Ok(result) => {
                    fetched.set(Some(fetch_summary(&result)));
                    state.apply(result.view);
                }
                Err(message) => fetched.set(Some(message)),
            }
            fetching.set(false);
        });
    };
    view! {
        <section class="pm-section">
            <SectionHead
                title="Pricing"
                add="Add price"
                disabled=blocked()
                on_add=Callback::new(move |_| state.selected.set(Selection::NewPrice(None)))
            />
            <ul class="pm-list">
                {move || {
                    let view = state.view.get();
                    let priced = view.pricing.iter().map(|price| {
                        let model = price.model.clone();
                        let selected = state.selected.get() == Selection::Price(model.clone());
                        let cache = match (price.cache_write, price.cache_read) {
                            (Some(w), Some(r)) => format!(" · cache {} / {}", money(w), money(r)),
                            (Some(w), None) => format!(" · cache write {}", money(w)),
                            (None, Some(r)) => format!(" · cache read {}", money(r)),
                            (None, None) => String::new(),
                        };
                        let tiers: String = price
                            .tiers
                            .iter()
                            .map(|tier| {
                                let rates = [
                                    tier.input.map(|rate| format!("{} in", money(rate))),
                                    tier.output.map(|rate| format!("{} out", money(rate))),
                                ];
                                let rates: Vec<String> = rates.into_iter().flatten().collect();
                                format!(" · over {} {}", token_count(tier.above), rates.join(" · "))
                            })
                            .collect();
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="pm-row"
                                    class:selected=selected
                                    class:inherited=price.origin == EntryOrigin::Global && !view.global_workspace
                                    on:click=move |_| state.selected.set(Selection::Price(model.clone()))
                                >
                                    <b class="pm-name">{price.model.clone()}</b>
                                    <span class="pm-detail">{format!("{} in · {} out{}{cache}{tiers}", money(price.input), money(price.output), price.output_image.map(|rate| format!(" · {} image out", money(rate))).unwrap_or_default())}</span>
                                    <span class="pm-extra"></span>
                                    <span class="pm-tags"><OriginPill origin=price.origin global_workspace=view.global_workspace /></span>
                                </button>
                            </li>
                        }
                        .into_any()
                    });
                    let unpriced = view.unpriced.iter().map(|model| {
                        let pick = model.clone();
                        let selected = state.selected.get() == Selection::NewPrice(Some(model.clone()));
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="pm-row unset"
                                    class:selected=selected
                                    on:click=move |_| state.selected.set(Selection::NewPrice(Some(pick.clone())))
                                >
                                    <b class="pm-name">{model.clone()}</b>
                                    <span class="pm-detail muted">"no price · usage shows tokens only"</span>
                                    <span class="pm-extra pm-add-link">"Add price"</span>
                                    <span class="pm-tags"></span>
                                </button>
                            </li>
                        }
                        .into_any()
                    });
                    priced.chain(unpriced).collect_view()
                }}
            </ul>
            <p class="pm-note">
                "USD per million tokens, keyed by model id. "
                <button
                    type="button"
                    class="link-button"
                    disabled=move || blocked() || fetching.get()
                    on:click=fetch
                >
                    {move || if fetching.get() { "Fetching prices…" } else { "Fetch latest pricing" }}
                </button>
            </p>
            {move || fetched.get().map(|line| view! { <p class="pm-note">{line}</p> })}
        </section>
    }
}

fn token_count(count: u64) -> String {
    if count >= 1_000_000 && count.is_multiple_of(1_000_000) {
        format!("{}M", count / 1_000_000)
    } else if count >= 1_000 && count.is_multiple_of(1_000) {
        format!("{}k", count / 1_000)
    } else {
        count.to_string()
    }
}

fn fetch_summary(fetched: &PricesFetched) -> String {
    let models = |count: usize| {
        if count == 1 {
            "1 price".to_string()
        } else {
            format!("{count} prices")
        }
    };
    let mut parts = Vec::new();
    if !fetched.added.is_empty() {
        parts.push(format!("added {}", models(fetched.added.len())));
    }
    if !fetched.updated.is_empty() {
        parts.push(format!("updated {}", models(fetched.updated.len())));
    }
    if !fetched.kept.is_empty() {
        parts.push(format!(
            "kept {} you set: {}",
            models(fetched.kept.len()),
            fetched.kept.join(", ")
        ));
    }
    if !fetched.not_found.is_empty() {
        parts.push(format!(
            "not on models.dev: {}",
            fetched.not_found.join(", ")
        ));
    }
    if parts.is_empty() {
        return "Prices are up to date with models.dev.".to_string();
    }
    let mut line = parts.join(" · ");
    line[..1].make_ascii_uppercase();
    line.push('.');
    line
}

#[component]
fn EmptyBody(state: ModelsState) -> impl IntoView {
    view! {
        <section class="pm-section">
            <SectionHead
                title="Providers"
                add="Add provider"
                on_add=Callback::new(move |_| state.selected.set(Selection::NewProvider(ProviderType::Anthropic)))
            />
            <div class="pm-empty">
                <span>"No providers yet. Pick one to connect:"</span>
                <div class="pm-choices">
                    {ProviderType::CHOICES.into_iter().map(|kind| view! {
                        <button
                            type="button"
                            class="pm-choice"
                            class:selected=move || state.selected.get() == Selection::NewProvider(kind)
                            on:click=move |_| state.selected.set(Selection::NewProvider(kind))
                        >
                            <b>{kind.label()}</b>
                            <span>{kind.note()}</span>
                        </button>
                    }).collect_view()}
                </div>
            </div>
        </section>
        <section class="pm-section">
            <SectionHead title="Model roles" add="Add role" disabled=true on_add=Callback::new(|_| ()) />
            <ul class="pm-list">
                {STANDARD_ROLES.into_iter().map(|role| {
                    let note = match (role, falls_back_to(role)) {
                        ("default", _) => "not set · every role below uses it".to_string(),
                        ("decider", _) => "not set · needs a decision-model provider".to_string(),
                        (_, Some(parent)) => format!("uses {parent}"),
                        _ => "not set".to_string(),
                    };
                    view! {
                        <li class="pm-row unset static">
                            <b class="pm-name">{role}</b>
                            <span class="pm-detail muted">{note}</span>
                        </li>
                    }
                }).collect_view()}
            </ul>
            <p class="pm-note">"Roles need a provider first."</p>
        </section>
        <section class="pm-section">
            <SectionHead title="Pricing" add="Add price" disabled=true on_add=Callback::new(|_| ()) />
            <div class="pm-empty dashed">"No prices. Usage is reported in tokens until you add one."</div>
        </section>
    }
}

#[component]
pub fn ModelsDetail(
    state: ModelsState,
    secrets: SecretsState,
    workspace: RwSignal<Option<WorkspaceState>>,
) -> impl IntoView {
    Effect::new(move |_| {
        if !matches!(
            state.selected.get(),
            Selection::NewProvider(_) | Selection::NewRole(_)
        ) {
            state.role_draft.set(None);
        }
    });
    view! {
        <div class="pm-detail-pane">
            {move || {
                let selected = state.selected.get();
                let loaded = state.loaded.get();
                let view = state.view.get_untracked();
                match selected {
                    Selection::None if view.is_empty() && loaded => view! { <SetupGuide view /> }.into_any(),
                    Selection::None => view! {
                        <p class="pm-hint">"Pick a provider, role or price to edit it."</p>
                    }
                    .into_any(),
                    Selection::Provider(name) => match view.provider(&name).cloned() {
                        Some(provider) if editable(&view, provider.origin) => {
                            view! { <ProviderForm state secrets existing=Some(provider) kind=None /> }.into_any()
                        }
                        Some(provider) => view! { <GlobalProvider provider view=view.clone() workspace state /> }.into_any(),
                        None => ().into_any(),
                    },
                    Selection::NewProvider(kind) => view! { <ProviderForm state secrets existing=None kind=Some(kind) /> }.into_any(),
                    Selection::Role(name) => match view.role(&name).cloned() {
                        Some(role) if editable(&view, role.origin) => view! { <RoleForm state existing=Some(role) preset=None /> }.into_any(),
                        Some(role) => view! { <GlobalRole role view=view.clone() workspace state /> }.into_any(),
                        None => ().into_any(),
                    },
                    Selection::NewRole(preset) => view! { <RoleForm state existing=None preset /> }.into_any(),
                    Selection::Price(model) => match view.price(&model).cloned() {
                        Some(price) if editable(&view, price.origin) => view! { <PriceForm state existing=Some(price) preset=None /> }.into_any(),
                        Some(price) => view! { <GlobalPrice price view=view.clone() workspace state /> }.into_any(),
                        None => ().into_any(),
                    },
                    Selection::NewPrice(preset) => view! { <PriceForm state existing=None preset /> }.into_any(),
                }
            }}
        </div>
    }
}

#[component]
fn PaneHead(
    #[prop(into)] name: String,
    #[prop(into)] sub: String,
    #[prop(optional)] tags: Option<AnyView>,
    #[prop(optional)] plain: bool,
) -> impl IntoView {
    view! {
        <div class="pm-pane-head">
            <span class="pm-pane-title">
                <h2 class:plain=plain>{name}</h2>
                {tags}
            </span>
            <span class="pm-pane-sub">{sub}</span>
        </div>
    }
}

fn file_label(view: &ModelsView) -> String {
    view.file.clone()
}

#[component]
fn Field(
    #[prop(into)] label: String,
    #[prop(optional, into)] hint: Option<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <label class="pm-field">
            <span class="pm-field-label">{label}{hint.map(|hint| view! { <span class="muted">{format!(" · {hint}")}</span> })}</span>
            {children()}
        </label>
    }
}

fn optional(text: String) -> Option<String> {
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn parse_number<T: std::str::FromStr>(text: &str) -> Result<Option<T>, ()> {
    let text = text.trim().trim_start_matches('$');
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(|_| ())
}

fn uses_line(used_by: &[String]) -> AnyView {
    if used_by.is_empty() {
        return view! { <span class="muted">"Nothing uses it yet."</span> }.into_any();
    }
    view! {
        <span class="pm-chips">
            {used_by.iter().map(|name| view! { <code class="secret-chip">{name.clone()}</code> }).collect_view()}
        </span>
    }
    .into_any()
}

#[component]
fn ProviderForm(
    state: ModelsState,
    secrets: SecretsState,
    existing: Option<ProviderItem>,
    kind: Option<ProviderType>,
) -> impl IntoView {
    let start_kind = existing
        .as_ref()
        .map(|p| p.kind)
        .or(kind)
        .unwrap_or(ProviderType::Anthropic);
    let for_role = existing
        .is_none()
        .then(|| state.role_draft.get_untracked())
        .flatten()
        .and_then(|draft| draft.kind);
    let choices: Vec<ProviderType> = ProviderType::CHOICES
        .into_iter()
        .filter(|choice| for_role.is_none_or(|kind| choice.serves() == kind))
        .collect();
    let taken: Vec<String> = state
        .view
        .with_untracked(|v| v.providers.iter().map(|p| p.name.clone()).collect());
    let default_name = {
        let base = start_kind.id().to_string();
        if taken.contains(&base) {
            (2..)
                .map(|n| format!("{base}{n}"))
                .find(|n| !taken.contains(n))
                .unwrap_or(base)
        } else {
            base
        }
    };
    let original = existing.as_ref().map(|p| p.name.clone());
    let name = RwSignal::new(
        existing
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or(default_name),
    );
    let kind = RwSignal::new(start_kind);
    let base_url = RwSignal::new(
        existing
            .as_ref()
            .and_then(|p| p.base_url.clone())
            .unwrap_or_default(),
    );
    let key_name = RwSignal::new(
        existing
            .as_ref()
            .and_then(|p| p.key_names.first().cloned())
            .or_else(|| start_kind.key_name().map(str::to_string))
            .unwrap_or_default(),
    );
    let probe = RwSignal::new(None::<Result<ProviderProbe, String>>);
    let testing = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let in_file = existing.as_ref().is_some_and(|p| p.key == KeyState::InFile);
    let moving = RwSignal::new(false);
    let move_key = {
        let original = original.clone();
        move |_| {
            let Some(original) = original.clone() else {
                return;
            };
            moving.set(true);
            spawn_local(async move {
                match ipc::move_provider_key(&original).await {
                    Ok(view) => state.saved(view, Selection::Provider(original.clone())),
                    Err(message) => error.set(Some(message)),
                }
                moving.set(false);
            });
        }
    };
    let key_state = existing.as_ref().map(|p| p.key);
    let used_by = existing
        .as_ref()
        .map(|p| p.used_by.clone())
        .unwrap_or_default();
    let in_use = !used_by.is_empty();
    let is_new = existing.is_none();
    let title = existing
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "New provider".to_string());
    let file = state.view.with_untracked(file_label);
    let origin = existing.as_ref().map(|p| p.origin);
    let global_workspace = state.view.with_untracked(|v| v.global_workspace);

    let live_name = original.clone();
    let edit = move || ProviderEdit {
        name: name.get_untracked(),
        kind: kind.get_untracked(),
        base_url: optional(base_url.get_untracked()),
        key_name: optional(key_name.get_untracked()),
        key_value: None,
    };
    let test = {
        let original = original.clone();
        move |_| {
            testing.set(true);
            probe.set(None);
            let edit = edit();
            let original = original.clone();
            spawn_local(async move {
                probe.set(Some(ipc::probe_provider(original.as_deref(), &edit).await));
                testing.set(false);
            });
        }
    };
    let save = {
        let original = original.clone();
        move |_| {
            saving.set(true);
            error.set(None);
            let edit = edit();
            let original = original.clone();
            spawn_local(async move {
                let saved_name = edit.name.trim().to_string();
                let next = Selection::Provider(saved_name.clone());
                match ipc::save_provider(original.as_deref(), &edit).await {
                    Ok(view) => {
                        state.models.update(|m| {
                            m.remove(edit.name.trim());
                        });
                        match state.role_draft.get_untracked() {
                            Some(mut draft) if draft.kind == Some(edit.kind.serves()) => {
                                draft.provider = saved_name;
                                draft.model = String::new();
                                state.role_draft.set(Some(draft));
                                state.saved(view, Selection::NewRole(None));
                            }
                            _ => state.saved(view, next),
                        }
                    }
                    Err(message) => error.set(Some(message)),
                }
                saving.set(false);
            });
        }
    };
    let remove = {
        let original = original.clone();
        move |_| {
            let Some(original) = original.clone() else {
                return;
            };
            spawn_local(async move {
                match ipc::remove_provider(&original).await {
                    Ok(view) => state.saved(view, Selection::None),
                    Err(message) => error.set(Some(message)),
                }
            });
        }
    };
    let set_key = {
        let provider = title.clone();
        move |_| {
            let name = key_name.get_untracked();
            if name.trim().is_empty() {
                return;
            }
            secrets.set(
                name.trim().to_string(),
                Some(format!(
                    "The {provider} provider needs {} before its models can run.",
                    name.trim()
                )),
                false,
                SecretScope::Project,
            );
        }
    };

    view! {
        <PaneHead
            name=title
            sub=format!("Provider · {file}")
            tags=origin.map(|origin| view! { <OriginPill origin global_workspace /> }.into_any()).unwrap_or_else(|| ().into_any())
        />
        <section class="pm-pane-section">
            <h3>"Connection"</h3>
            <Field label="Name">
                <input class="pm-input mono" type="text" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
            </Field>
            <Field label="Type">
                <select class="pm-input" on:change=move |ev| {
                    let next = match event_target_value(&ev).as_str() {
                        "openai" => ProviderType::Openai,
                        "openai_compat" => ProviderType::OpenaiCompat,
                        "systemone" => ProviderType::Systemone,
                        "gemini" => ProviderType::Gemini,
                        _ => ProviderType::Anthropic,
                    };
                    let old_default = kind.get_untracked().key_name().unwrap_or_default();
                    if key_name.get_untracked() == old_default {
                        key_name.set(next.key_name().unwrap_or_default().to_string());
                    }
                    kind.set(next);
                    probe.set(None);
                }>
                    {choices.into_iter().map(|choice| {
                        let id = serde_json::to_value(choice).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
                        view! { <option value=id selected=move || kind.get() == choice>{choice.label()}</option> }
                    }).collect_view()}
                </select>
            </Field>
            {move || {
                let k = kind.get();
                let (hint, placeholder) = match k {
                    ProviderType::OpenaiCompat => ("required", "http://localhost:11434/v1"),
                    ProviderType::Openai => ("optional", "https://api.openai.com/v1"),
                    ProviderType::Systemone => ("optional", "https://api.typesafe.ai"),
                    ProviderType::Gemini => ("optional", "https://generativelanguage.googleapis.com"),
                    _ => ("optional", "https://api.anthropic.com"),
                };
                view! {
                    <Field label="Base URL" hint=hint>
                        <input class="pm-input mono" type="text" placeholder=placeholder prop:value=move || base_url.get() on:input=move |ev| base_url.set(event_target_value(&ev)) />
                    </Field>
                }
            }}
            <Show when=move || kind.get().key_name().is_none()>
                <Field label="API key variable" hint="optional">
                    <input class="pm-input mono" type="text" spellcheck="false" placeholder=move || suggested_key_name(&name.get()) prop:value=move || key_name.get() on:input=move |ev| key_name.set(event_target_value(&ev).trim().to_ascii_uppercase()) />
                </Field>
            </Show>
            <div class="pm-test">
                <button type="button" class="ds-button secondary" disabled=move || testing.get() on:click=test>
                    {move || if testing.get() { "Testing…" } else { "Test connection" }}
                </button>
                {move || probe.get().map(|result| match result {
                    Ok(probe) if probe.ok => view! {
                        <span class="pm-test-ok">{format!("Connected · {} models · {} ms", probe.models.len(), probe.millis)}</span>
                    }.into_any(),
                    Ok(probe) => view! { <span class="pm-test-bad">{probe.error.unwrap_or_else(|| "couldn't connect".to_string())}</span> }.into_any(),
                    Err(message) => view! { <span class="pm-test-bad">{message}</span> }.into_any(),
                })}
            </div>
        </section>
        {move || {
            let name_now = key_name.get();
            let needed = !name_now.trim().is_empty();
            (in_file || needed).then(|| {
                let live = live_name
                    .as_deref()
                    .and_then(|name| state.view.with(|v| v.provider(name).map(|p| p.key)))
                    .or(key_state);
                let just_set = secrets.last_saved.get().as_deref() == Some(name_now.trim());
                let met = !in_file && (live.is_some_and(KeyState::available) || just_set);
                let on_set = set_key.clone();
                let on_move = move_key.clone();
                view! {
                    <section class="pm-pane-section">
                        <h3>"Requirements"</h3>
                        <ul class="pack-reqs">
                            <li class:unmet=!met>
                                <span class="pack-req-mark" aria-label=if met { "met" } else { "not met" }>{if met { "✓" } else { "!" }}</span>
                                {if in_file {
                                    view! {
                                        <span class="pack-req-text">"API key is written into "<code>"config.toml"</code></span>
                                        <button type="button" class="ds-button secondary small" disabled=move || moving.get() on:click=on_move>
                                            {move || if moving.get() { "Moving…" } else { "Move to Keychain" }}
                                        </button>
                                    }
                                    .into_any()
                                } else {
                                    view! {
                                        <span class="pack-req-text">
                                            <code>{name_now.clone()}</code>
                                            {if met {
                                                " is set"
                                            } else if live == Some(KeyState::Unreadable) {
                                                " is stored, but the Keychain wouldn't let Dive read it. Unlock the login keychain, or allow this app on the entry in Keychain Access."
                                            } else {
                                                " is not set"
                                            }}
                                        </span>
                                        {(!met && live != Some(KeyState::Unreadable)).then(|| view! {
                                            <button type="button" class="ds-button secondary small" on:click=on_set>"Set it"</button>
                                        })}
                                    }
                                    .into_any()
                                }}
                            </li>
                        </ul>
                        {(!met).then(|| view! {
                            <p class="pack-callout">
                                <span class="pack-callout-mark" aria-hidden="true">"!"</span>
                                "You won't be able to use this provider until all requirements are satisfied."
                            </p>
                        })}
                    </section>
                }
            })
        }}
        {(!is_new).then(|| view! {
            <section class="pm-pane-section">
                <h3>"Used by"</h3>
                {uses_line(&used_by)}
            </section>
        })}
        {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
        <div class="pm-actions">
            <button type="button" class="ds-button primary" disabled=move || saving.get() on:click=save>
                {move || if saving.get() { "Saving…" } else if is_new { "Add provider" } else { "Save" }}
            </button>
            <button type="button" class="ds-button secondary" on:click=move |_| {
                state.selected.set(if state.role_draft.with_untracked(Option::is_some) { Selection::NewRole(None) } else { Selection::None })
            }>"Cancel"</button>
            <span class="ds-spacer"></span>
            {(!is_new).then(|| view! {
                <button type="button" class="ds-button secondary" disabled=in_use on:click=remove>"Remove provider"</button>
            })}
        </div>
        {(in_use && !is_new).then(|| view! {
            <p class="pm-field-note">{format!("Remove is off while roles use {}. Point them at another provider first.", original.clone().unwrap_or_default())}</p>
        })}
        <p class="pm-field-note">"Saving runs graph's config check first."</p>
    }
}

fn suggested_key_name(provider: &str) -> String {
    let base: String = provider
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if base.is_empty() {
        "API_KEY".to_string()
    } else {
        format!("{base}_API_KEY")
    }
}

#[component]
fn ModelInput(
    state: ModelsState,
    provider: RwSignal<String>,
    model: RwSignal<String>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    Effect::new(move |_| state.models_for(provider.get()));
    let suggestions = move || {
        let typed = model.get().to_lowercase();
        let list = state.models.with(|m| m.get(&provider.get()).cloned());
        match list {
            Some(Ok(models)) => models
                .into_iter()
                .filter(|m| typed.is_empty() || m.to_lowercase().contains(&typed))
                .take(8)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        }
    };
    let note = move || {
        let lists = state
            .view
            .with(|v| v.provider(&provider.get()).map(|p| p.kind.lists_models()));
        match (
            lists,
            state.models.with(|m| m.get(&provider.get()).cloned()),
        ) {
            (Some(false), _) => {
                format!("{} can't list its models, so type the id.", provider.get())
            }
            (_, Some(Err(message))) => format!("Couldn't list models: {message}. Any id works."),
            (_, Some(Ok(list))) if list.is_empty() => "Loading the model list…".to_string(),
            (_, Some(Ok(_))) => format!("From {}'s model list · any id works", provider.get()),
            _ => String::new(),
        }
    };
    view! {
        <span class="pm-combo">
            <input
                class="pm-input mono"
                type="text"
                aria-label=label.unwrap_or_else(|| "Model".to_string())
                aria-expanded=move || open.get().to_string()
                prop:value=move || model.get()
                on:input=move |ev| { model.set(event_target_value(&ev)); open.set(true); }
                on:focus=move |_| open.set(true)
                on:blur=move |_| open.set(false)
            />
            <Show when=move || open.get() && !suggestions().is_empty()>
                <div class="pm-combo-list" role="listbox">
                    <ul>
                        {move || suggestions().into_iter().map(|id| {
                            let pick = id.clone();
                            let selected = model.get() == id;
                            view! {
                                <li role="option" aria-selected=selected.to_string() class:selected=selected on:mousedown=move |ev| {
                                    ev.prevent_default();
                                    model.set(pick.clone());
                                    open.set(false);
                                }>{id}</li>
                            }
                        }).collect_view()}
                    </ul>
                </div>
            </Show>
            <span class="pm-field-note">{note}</span>
        </span>
    }
}

#[component]
fn RoleForm(
    state: ModelsState,
    existing: Option<RoleItem>,
    preset: Option<String>,
) -> impl IntoView {
    let view_now = state.view.get_untracked();
    let is_new = existing.is_none();
    let draft = if is_new && preset.is_none() {
        state.role_draft.get_untracked()
    } else {
        None
    };
    state.role_draft.set(None);
    let original = existing.as_ref().map(|r| r.role.clone());
    let role_name = RwSignal::new(
        existing
            .as_ref()
            .map(|r| r.role.clone())
            .or(preset.clone())
            .or(draft.as_ref().map(|d| d.role.clone()))
            .unwrap_or_default(),
    );
    let chosen = RwSignal::new(
        existing
            .as_ref()
            .and_then(|r| r.kind)
            .or(draft.as_ref().and_then(|d| d.kind))
            .or_else(|| standard_role_type(&role_name.get_untracked()))
            .unwrap_or_default(),
    );
    let model_type = move || {
        if is_new {
            standard_role_type(&role_name.get()).unwrap_or(chosen.get())
        } else {
            chosen.get()
        }
    };
    let providers = view_now.providers.clone();
    let serving = {
        let providers = providers.clone();
        move |kind: ModelType| {
            providers
                .iter()
                .filter(|p| p.kind.serves() == kind)
                .map(|p| p.name.clone())
                .collect::<Vec<_>>()
        }
    };
    let start_type = model_type();
    let provider = RwSignal::new(
        existing
            .as_ref()
            .map(|r| r.provider.clone())
            .or(draft
                .as_ref()
                .map(|d| d.provider.clone())
                .filter(|p| !p.is_empty()))
            .unwrap_or_else(|| serving(start_type).first().cloned().unwrap_or_default()),
    );
    let model = RwSignal::new(
        existing
            .as_ref()
            .map(|r| r.model.clone())
            .or(draft.as_ref().map(|d| d.model.clone()))
            .unwrap_or_default(),
    );
    let temperature = RwSignal::new(
        existing
            .as_ref()
            .and_then(|r| r.temperature)
            .or(draft.as_ref().and_then(|d| d.temperature))
            .map(|t| t.to_string())
            .unwrap_or_default(),
    );
    let description = RwSignal::new(
        existing
            .as_ref()
            .and_then(|r| r.description.clone())
            .or(draft.as_ref().and_then(|d| d.description.clone()))
            .unwrap_or_default(),
    );
    let fallbacks = RwSignal::new(
        existing
            .as_ref()
            .map(|r| r.fallbacks.clone())
            .or(draft.as_ref().map(|d| d.fallbacks.clone()))
            .unwrap_or_default()
            .iter()
            .map(|f| {
                (
                    RwSignal::new(f.provider.clone()),
                    RwSignal::new(f.model.clone()),
                    f.temperature,
                    RwSignal::new(f.takes_images()),
                )
            })
            .collect::<Vec<_>>(),
    );
    let images = RwSignal::new(
        existing
            .as_ref()
            .map(RoleItem::takes_images)
            .or(draft.as_ref().map(|d| d.images.unwrap_or(true)))
            .unwrap_or(true),
    );
    let listed = RwSignal::new(None::<bool>);
    let looked_up = StoredValue::new(
        existing
            .as_ref()
            .map(|r| (r.provider.clone(), r.model.trim().to_string())),
    );
    Effect::new(move || {
        let picked = (provider.get(), model.get().trim().to_string());
        if picked.1.is_empty() {
            listed.set(None);
            return;
        }
        let first = looked_up.get_value().as_ref() == Some(&picked);
        looked_up.set_value(Some(picked.clone()));
        spawn_local(async move {
            let found = ipc::model_takes_images(&picked.0, &picked.1)
                .await
                .ok()
                .flatten();
            if (
                provider.get_untracked(),
                model.get_untracked().trim().to_string(),
            ) != picked
            {
                return;
            }
            listed.set(found);
            if let (Some(found), false) = (found, first) {
                images.set(found);
            }
        });
    });
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let file = file_label(&view_now);
    let global_workspace = view_now.global_workspace;
    let origin = existing.as_ref().map(|r| r.origin);
    let kind = existing.as_ref().and_then(|r| r.kind);
    let title = existing
        .as_ref()
        .map(|r| r.role.clone())
        .or(preset.clone())
        .unwrap_or_else(|| "New role".to_string());
    let sub = {
        let name = existing
            .as_ref()
            .map(|r| r.role.clone())
            .or(preset.clone())
            .unwrap_or_default();
        match standard_role_note(&name) {
            Some(note) => format!("Standard role · {note} · {file}"),
            None if is_new && preset.is_none() => format!("Custom or standard role · {file}"),
            None => format!("Custom role · {file}"),
        }
    };
    let unset_standard: Vec<String> = STANDARD_ROLES
        .iter()
        .filter(|r| view_now.role(r).is_none())
        .map(|r| r.to_string())
        .collect();
    let pick_type = {
        let serving = serving.clone();
        move |next: ModelType| {
            chosen.set(next);
            let options = serving(next);
            if !options.contains(&provider.get_untracked()) {
                provider.set(options.first().cloned().unwrap_or_default());
                model.set(String::new());
            }
            fallbacks
                .update(|list| list.retain(|(fp, _, _, _)| options.contains(&fp.get_untracked())));
        }
    };
    let takes_modes = move || model_type() != ModelType::Image;
    let edit_now = move || -> Result<RoleEdit, String> {
        let temperature = if model_type() == ModelType::Chat {
            parse_number::<f32>(&temperature.get_untracked())
                .map_err(|()| "Temperature must be a number.".to_string())?
        } else {
            None
        };
        let name = role_name.get_untracked().trim().to_string();
        Ok(RoleEdit {
            kind: standard_role_type(&name).is_none().then(model_type),
            role: name,
            provider: provider.get_untracked(),
            model: model.get_untracked(),
            temperature,
            description: Some(description.get_untracked().trim().to_string())
                .filter(|text| !text.is_empty()),
            fallbacks: fallbacks
                .get_untracked()
                .into_iter()
                .filter(|(_, m, _, _)| !m.get_untracked().trim().is_empty())
                .map(|(p, m, t, i)| FallbackItem {
                    provider: p.get_untracked(),
                    model: m.get_untracked(),
                    temperature: t,
                    images: (takes_modes() && !i.get_untracked()).then_some(false),
                })
                .collect(),
            images: (takes_modes() && !images.get_untracked()).then_some(false),
        })
    };
    let save = {
        let original = original.clone();
        move |_| {
            let edit = match edit_now() {
                Ok(edit) => edit,
                Err(message) => {
                    error.set(Some(message));
                    return;
                }
            };
            saving.set(true);
            error.set(None);
            let original = original.clone();
            spawn_local(async move {
                let next = Selection::Role(edit.role.clone());
                match ipc::save_role(original.as_deref(), &edit).await {
                    Ok(view) => state.saved(view, next),
                    Err(message) => error.set(Some(message)),
                }
                saving.set(false);
            });
        }
    };
    let add_provider = move |_| {
        let kind = model_type();
        let mut draft = edit_now().unwrap_or_else(|_| RoleEdit {
            kind: None,
            role: role_name.get_untracked(),
            provider: String::new(),
            model: String::new(),
            temperature: None,
            description: None,
            fallbacks: Vec::new(),
            images: None,
        });
        draft.kind = Some(kind);
        state.role_draft.set(Some(draft));
        state
            .selected
            .set(Selection::NewProvider(provider_for(kind)));
    };
    let remove = {
        let original = original.clone();
        move |_| {
            let Some(original) = original.clone() else {
                return;
            };
            spawn_local(async move {
                match ipc::remove_role(&original).await {
                    Ok(view) => state.saved(view, Selection::None),
                    Err(message) => error.set(Some(message)),
                }
            });
        }
    };
    let remove_note = original.as_deref().and_then(|role| {
        falls_back_to(role).map(|parent| format!("Removing {role} makes it use {parent} again."))
    });
    let fixed_note = move || {
        let name = role_name.get();
        match (is_new, standard_role_type(&name)) {
            (_, Some(_)) => Some(format!("fixed for the standard {name} role")),
            (false, None) => Some("fixed once saved".to_string()),
            (true, None) => None,
        }
    };
    let type_help = move || match model_type() {
        ModelType::Chat => "Agents, prompt tools and infer steps.",
        ModelType::Decision => {
            "decide gates and decision tools. Answers come back with a probability."
        }
        ModelType::Image => "Draws and edits images for builtin__generate_image.",
    };
    let builtin_now = {
        let view_now = view_now.clone();
        move || {
            view_now
                .builtin_description(role_name.get().trim())
                .map(str::to_string)
        }
    };
    let description_placeholder = {
        let builtin_now = builtin_now.clone();
        move || {
            builtin_now().unwrap_or_else(|| {
                match model_type() {
                    ModelType::Chat => "Fast and cheap, for short self-contained tasks",
                    ModelType::Decision => "Strict yes or no checks on code changes",
                    ModelType::Image => "Final artwork at 4K, slower and pricier than the default",
                }
                .to_string()
            })
        }
    };
    let description_help = move || {
        let what = match model_type() {
            ModelType::Image => "What this model is good for. Drafters see it beside the role's name, and agents choose between image roles by it in builtin__generate_image's model input.",
            _ => "What this model is good for. Drafters see it beside the role's name when they pick a model, and agents choose between roles by it in a prompt tool's model input.",
        };
        if builtin_now().is_some() {
            format!("{what} Leave it empty to use the built-in description shown.")
        } else {
            what.to_string()
        }
    };
    let options_now = {
        let serving = serving.clone();
        move || serving(model_type())
    };
    let all_providers = providers.clone();

    view! {
        <PaneHead
            name=title
            sub=sub
            tags=view! {
                {kind_pill(kind)}
                {origin.map(|origin| view! { <OriginPill origin global_workspace /> })}
            }.into_any()
        />
        <section class="pm-pane-section">
            <h3>"Role"</h3>
            {(is_new && preset.is_none()).then(|| view! {
                <Field label="Name">
                    <input class="pm-input mono" type="text" list="pm-role-names" placeholder="planner, or a name of your own" prop:value=move || role_name.get() on:input=move |ev| role_name.set(event_target_value(&ev)) />
                    <datalist id="pm-role-names">
                        {unset_standard.iter().map(|r| view! { <option value=r.clone()></option> }).collect_view()}
                    </datalist>
                </Field>
            })}
            <div class="pm-field">
                <span class="pm-field-label">"Type"</span>
                {move || match fixed_note() {
                    Some(note) => view! {
                        <span class=format!("pm-type-fixed {}", model_type().class())>
                            <crate::ds::icons::ModelIcon kind=model_type() size=13 />
                            {model_type().label()}
                            <span class="muted">{format!("· {note}")}</span>
                        </span>
                    }.into_any(),
                    None => {
                        let pick_type = pick_type.clone();
                        view! {
                            <div class="pm-type-seg" role="radiogroup" aria-label="Type">
                                {ModelType::ALL.into_iter().map(|choice| {
                                    let pick_type = pick_type.clone();
                                    view! {
                                        <button
                                            type="button"
                                            role="radio"
                                            class=format!("pm-type-option {}", choice.class())
                                            aria-checked=move || (model_type() == choice).to_string()
                                            on:click=move |_| pick_type(choice)
                                        >
                                            <crate::ds::icons::ModelIcon kind=choice size=13 />
                                            {choice.label()}
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }}
                <span class="pm-field-note">{type_help}</span>
            </div>
            <Field label="Description" hint="optional">
                <textarea class="pm-input" rows="2" placeholder=description_placeholder prop:value=move || description.get() on:input=move |ev| description.set(event_target_value(&ev))></textarea>
                <span class="pm-field-note">{description_help}</span>
            </Field>
        </section>
        <section class="pm-pane-section">
            <h3>"Model"</h3>
            {
                let options_now = options_now.clone();
                let all_providers = all_providers.clone();
                move || {
                    let kind = model_type();
                    if options_now().is_empty() {
                        let others = all_providers.clone();
                        return view! {
                            <div class="pm-no-provider">
                                <span>{format!("None of your providers serve {} yet.", kind.plural())}</span>
                                {(!others.is_empty()).then(|| view! {
                                    <ul class="pm-chips">
                                        {others.iter().map(|p| view! { <li class="muted"><code>{p.name.clone()}</code>{format!(" · {}", p.kind.serves().plural())}</li> }).collect_view()}
                                    </ul>
                                })}
                                <button type="button" class="ds-button secondary" on:click=add_provider>
                                    <PlusIcon />{add_provider_label(kind)}
                                </button>
                            </div>
                        }.into_any();
                    }
                    let all_providers = all_providers.clone();
                    view! {
                        <Field label="Provider">
                            <select class="pm-input mono" on:change=move |ev| { provider.set(event_target_value(&ev)); }>
                                {all_providers.iter().map(|p| {
                                    let name = p.name.clone();
                                    let current = name.clone();
                                    let serves = p.kind.serves();
                                    view! {
                                        <option value=name.clone() disabled=serves != kind selected=move || provider.get() == current>
                                            {format!("{name} · {}", serves.plural())}
                                        </option>
                                    }
                                }).collect_view()}
                            </select>
                        </Field>
                        <Field label="Model">
                            <ModelInput state provider model />
                        </Field>
                        {(kind == ModelType::Chat).then(|| view! {
                            <Field label="Temperature" hint="optional">
                                <input class="pm-input mono narrow" type="text" inputmode="decimal" prop:value=move || temperature.get() on:input=move |ev| temperature.set(event_target_value(&ev)) />
                            </Field>
                        })}
                    }.into_any()
                }
            }
        </section>
        {
            let options_now = options_now.clone();
            move || {
                (takes_modes() && !options_now().is_empty()).then(|| {
                    let note = move || {
                        let mut note = match (images.get(), model_type()) {
                            (true, ModelType::Decision) => "TypeSafe's images support is in preview. Dive sends images as PNG or JPEG between 280 and 1568 px a side, converting the rest.".to_string(),
                            (true, _) => "Images a step, tool or chat names are sent to this model with its request.".to_string(),
                            (false, _) => "Images a step, tool or chat names reach this model as refs, with a note saying it can't see them.".to_string(),
                        };
                        if let Some(found) = listed.get() {
                            let model = model.get();
                            note.push_str(&format!(
                                " models.dev lists {} as {}.",
                                model.trim(),
                                if found { "taking images" } else { "text only" }
                            ));
                        }
                        note
                    };
                    view! {
                        <section class="pm-pane-section">
                            <h3>"Modes"</h3>
                            <div class="pm-modes" role="group" aria-label="Modes">
                                <button type="button" class="toggle-button" aria-pressed="true" disabled title="Every model reads text">
                                    <span class="toggle-box"></span>"Text"
                                </button>
                                <button type="button" class="toggle-button" aria-pressed=move || images.get().to_string() on:click=move |_| images.update(|on| *on = !*on)>
                                    <span class="toggle-box"></span>"Images"
                                </button>
                            </div>
                            <p class="pm-field-note">{note}</p>
                        </section>
                    }
                })
            }
        }
        {
            let options_now = options_now.clone();
            move || {
                let options = options_now();
                (!options.is_empty()).then(|| {
                    let row_options = options.clone();
                    let plural = model_type().plural();
                    view! {
                        <section class="pm-pane-section">
                            <h3>"Fallbacks"</h3>
                            <span class="pm-field-note">{format!("Tried in order when the model fails. Only {plural}.")}</span>
                            <ol class="pm-fallback-edit">
                                {move || fallbacks.get().into_iter().enumerate().map(|(index, (fp, fm, _, fi))| {
                                    let options = row_options.clone();
                                    view! {
                                        <li>
                                            <span class="pm-fallback-index">{index + 1}</span>
                                            <select class="pm-input mono" aria-label="Fallback provider" on:change=move |ev| fp.set(event_target_value(&ev))>
                                                {options.into_iter().map(|name| {
                                                    let current = name.clone();
                                                    let value = name.clone();
                                                    view! { <option value=value selected=move || fp.get() == current>{name}</option> }
                                                }).collect_view()}
                                            </select>
                                            <ModelInput state provider=fp model=fm label="Fallback model" />
                                            {takes_modes().then(|| view! {
                                                <button
                                                    type="button"
                                                    class="pm-images-toggle"
                                                    aria-pressed=move || fi.get().to_string()
                                                    title=move || if fi.get() { "Takes images" } else { "Text only" }
                                                    on:click=move |_| fi.update(|on| *on = !*on)
                                                >
                                                    <ImageMark />"Images"
                                                </button>
                                            })}
                                            <button type="button" class="icon-button" aria-label="Remove fallback" title="Remove fallback" on:click=move |_| fallbacks.update(|list| { list.remove(index); })>
                                                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
                                            </button>
                                        </li>
                                    }
                                }).collect_view()}
                            </ol>
                            <button type="button" class="pm-add-fallback" on:click={
                                let first = options.first().cloned().unwrap_or_default();
                                move |_| fallbacks.update(|list| list.push((RwSignal::new(first.clone()), RwSignal::new(String::new()), None, RwSignal::new(true))))
                            }>
                                <PlusIcon />"Add fallback"
                            </button>
                        </section>
                    }
                })
            }
        }
        {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
        <div class="pm-actions">
            <button type="button" class="ds-button primary" disabled=move || saving.get() || options_now().is_empty() on:click=save>
                {move || if saving.get() { "Saving…" } else if is_new { "Add role" } else { "Save" }}
            </button>
            <button type="button" class="ds-button secondary" on:click=move |_| state.selected.set(Selection::None)>"Cancel"</button>
            <span class="ds-spacer"></span>
            {(!is_new).then(|| view! { <button type="button" class="ds-button secondary" on:click=remove>"Remove role"</button> })}
        </div>
        {remove_note.map(|note| view! { <p class="pm-field-note">{note}</p> })}
    }
}

fn provider_for(kind: ModelType) -> ProviderType {
    match kind {
        ModelType::Chat => ProviderType::Anthropic,
        ModelType::Decision => ProviderType::Systemone,
        ModelType::Image => ProviderType::Gemini,
    }
}

fn add_provider_label(kind: ModelType) -> &'static str {
    match kind {
        ModelType::Chat => "Add an LLM provider",
        ModelType::Decision => "Add a System One provider",
        ModelType::Image => "Add a Gemini provider",
    }
}

#[derive(Debug, Clone, Copy)]
struct TierRow {
    above: RwSignal<String>,
    input: RwSignal<String>,
    output: RwSignal<String>,
    cache_write: RwSignal<String>,
    cache_read: RwSignal<String>,
}

impl TierRow {
    fn empty() -> Self {
        Self {
            above: RwSignal::new(String::new()),
            input: RwSignal::new(String::new()),
            output: RwSignal::new(String::new()),
            cache_write: RwSignal::new(String::new()),
            cache_read: RwSignal::new(String::new()),
        }
    }
}

#[component]
fn PriceForm(
    state: ModelsState,
    existing: Option<PriceItem>,
    preset: Option<String>,
) -> impl IntoView {
    let view_now = state.view.get_untracked();
    let is_new = existing.is_none();
    let original = existing.as_ref().map(|p| p.model.clone());
    let model = RwSignal::new(
        existing
            .as_ref()
            .map(|p| p.model.clone())
            .or(preset.clone())
            .unwrap_or_default(),
    );
    let number = |value: Option<f64>| value.map(plain).unwrap_or_default();
    let input = RwSignal::new(number(existing.as_ref().map(|p| p.input)));
    let output = RwSignal::new(number(existing.as_ref().map(|p| p.output)));
    let output_image = RwSignal::new(number(existing.as_ref().and_then(|p| p.output_image)));
    let image_roles: Vec<String> = view_now
        .roles
        .iter()
        .filter(|role| role.kind == Some(ModelType::Image))
        .flat_map(|role| {
            std::iter::once(role.model.clone())
                .chain(role.fallbacks.iter().map(|f| f.model.clone()))
        })
        .collect();
    let images = {
        let had = existing.as_ref().is_some_and(|p| p.output_image.is_some());
        move || had || image_roles.contains(&model.get().trim().to_string())
    };
    let cache_write = RwSignal::new(number(existing.as_ref().and_then(|p| p.cache_write)));
    let cache_read = RwSignal::new(number(existing.as_ref().and_then(|p| p.cache_read)));
    let tiers = RwSignal::new(
        existing
            .as_ref()
            .map(|p| {
                let mut sorted = p.tiers.clone();
                sorted.sort_by_key(|tier| tier.above);
                sorted
                    .iter()
                    .map(|tier| TierRow {
                        above: RwSignal::new(token_count(tier.above)),
                        input: RwSignal::new(number(tier.input)),
                        output: RwSignal::new(number(tier.output)),
                        cache_write: RwSignal::new(number(tier.cache_write)),
                        cache_read: RwSignal::new(number(tier.cache_read)),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    let fetched = existing.as_ref().is_some_and(|p| p.fetched);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let global_workspace = view_now.global_workspace;
    let origin = existing.as_ref().map(|p| p.origin);
    let used_by = existing
        .as_ref()
        .map(|p| p.used_by.clone())
        .unwrap_or_default();
    let unpriced = view_now.unpriced.clone();
    let title = existing
        .as_ref()
        .map(|p| p.model.clone())
        .or(preset.clone())
        .unwrap_or_else(|| "New price".to_string());

    let save = {
        let original = original.clone();
        move |_| {
            let parsed = (
                parse_number::<f64>(&input.get_untracked()),
                parse_number::<f64>(&output.get_untracked()),
                parse_number::<f64>(&cache_write.get_untracked()),
                parse_number::<f64>(&cache_read.get_untracked()),
                parse_number::<f64>(&output_image.get_untracked()),
            );
            let (
                Ok(Some(input)),
                Ok(Some(output)),
                Ok(cache_write),
                Ok(cache_read),
                Ok(output_image),
            ) = parsed
            else {
                error.set(Some(
                    "Input and output need a price; every price is a number.".to_string(),
                ));
                return;
            };
            let mut parsed_tiers = Vec::new();
            for row in tiers.get_untracked() {
                let Some(above) = parse_tokens(&row.above.get_untracked()) else {
                    error.set(Some(
                        "Each tier needs a prompt size in tokens, like 100k or 272000.".to_string(),
                    ));
                    return;
                };
                let rates = (
                    parse_number::<f64>(&row.input.get_untracked()),
                    parse_number::<f64>(&row.output.get_untracked()),
                    parse_number::<f64>(&row.cache_write.get_untracked()),
                    parse_number::<f64>(&row.cache_read.get_untracked()),
                );
                let (Ok(input), Ok(output), Ok(cache_write), Ok(cache_read)) = rates else {
                    error.set(Some(format!(
                        "Every price over {} is a number or left blank.",
                        token_count(above)
                    )));
                    return;
                };
                parsed_tiers.push(PriceTierItem {
                    above,
                    input,
                    output,
                    cache_write,
                    cache_read,
                });
            }
            parsed_tiers.sort_by_key(|tier| tier.above);
            let edit = PriceEdit {
                model: model.get_untracked().trim().to_string(),
                input,
                output,
                output_image,
                cache_write,
                cache_read,
                tiers: Some(parsed_tiers),
            };
            saving.set(true);
            error.set(None);
            let original = original.clone();
            spawn_local(async move {
                let next = Selection::Price(edit.model.clone());
                match ipc::save_price(original.as_deref(), &edit).await {
                    Ok(view) => state.saved(view, next),
                    Err(message) => error.set(Some(message)),
                }
                saving.set(false);
            });
        }
    };
    let remove = {
        let original = original.clone();
        move |_| {
            let Some(original) = original.clone() else {
                return;
            };
            spawn_local(async move {
                match ipc::remove_price(&original).await {
                    Ok(view) => state.saved(view, Selection::None),
                    Err(message) => error.set(Some(message)),
                }
            });
        }
    };
    let base = move || {
        let read = |signal: RwSignal<String>| parse_number::<f64>(&signal.get()).ok().flatten();
        BaseRates::new(
            read(input).unwrap_or(0.0),
            read(output).unwrap_or(0.0),
            read(cache_write),
            read(cache_read),
        )
    };
    let cell = move |label: Signal<String>, signal: RwSignal<String>, hint: Signal<String>| {
        view! {
            <td>
                <input
                    type="text"
                    inputmode="decimal"
                    aria-label=move || label.get()
                    placeholder=move || hint.get()
                    prop:value=move || signal.get()
                    on:input=move |ev| signal.set(event_target_value(&ev))
                />
            </td>
        }
    };
    let first_size = move || {
        tiers
            .get()
            .iter()
            .filter_map(|row| parse_tokens(&row.above.get()))
            .min()
    };

    view! {
        <PaneHead
            name=title
            sub="Price · USD per million tokens"
            tags=origin.map(|origin| view! { <OriginPill origin global_workspace /> }.into_any()).unwrap_or_else(|| ().into_any())
        />
        {(is_new && preset.is_none()).then(|| view! {
            <Field label="Model id">
                <input class="pm-input mono" type="text" list="pm-unpriced" prop:value=move || model.get() on:input=move |ev| model.set(event_target_value(&ev)) />
                <datalist id="pm-unpriced">
                    {unpriced.iter().map(|m| view! { <option value=m.clone()></option> }).collect_view()}
                </datalist>
            </Field>
        })}
        <section class="pm-pane-section">
            <h3>"Prices"</h3>
            <table class="pm-tiers">
                <colgroup><col class="pm-tiers-size" /><col /><col /><col /><col /><col class="pm-tiers-remove" /></colgroup>
                <thead>
                    <tr><th scope="col">"Prompt"</th><th scope="col">"In"</th><th scope="col">"Out"</th><th scope="col">"Cache write"</th><th scope="col">"Cache read"</th><td></td></tr>
                </thead>
                <tbody>
                    <tr>
                        <th scope="row">{move || first_size().map(|size| format!("Up to {}", token_count(size))).unwrap_or_else(|| "Any size".to_string())}</th>
                        {cell(Signal::derive(|| "Input".to_string()), input, Signal::derive(String::new))}
                        {cell(Signal::derive(|| "Output".to_string()), output, Signal::derive(String::new))}
                        {cell(Signal::derive(|| "Cache write".to_string()), cache_write, Signal::derive(move || plain(base().cache_write)))}
                        {cell(Signal::derive(|| "Cache read".to_string()), cache_read, Signal::derive(move || plain(base().cache_read)))}
                        <td></td>
                    </tr>
                    {move || tiers.get().into_iter().enumerate().map(|(index, row)| {
                        let rates = Signal::derive(move || {
                            let read = |signal: RwSignal<String>| parse_number::<f64>(&signal.get()).ok().flatten();
                            base().tier(read(row.input), read(row.output))
                        });
                        let size = move || {
                            let text = row.above.get();
                            parse_tokens(&text).map(token_count).unwrap_or(text)
                        };
                        view! {
                            <tr>
                                <th scope="row">
                                    <span class="pm-tiers-over">
                                        "Over"
                                        <input
                                            type="text"
                                            aria-label="Prompt size in tokens"
                                            placeholder="100k"
                                            prop:value=move || row.above.get()
                                            on:input=move |ev| row.above.set(event_target_value(&ev))
                                        />
                                    </span>
                                </th>
                                {cell(Signal::derive(move || format!("Input over {}", size())), row.input, Signal::derive(move || plain(rates.get().input)))}
                                {cell(Signal::derive(move || format!("Output over {}", size())), row.output, Signal::derive(move || plain(rates.get().output)))}
                                {cell(Signal::derive(move || format!("Cache write over {}", size())), row.cache_write, Signal::derive(move || plain(rates.get().cache_write)))}
                                {cell(Signal::derive(move || format!("Cache read over {}", size())), row.cache_read, Signal::derive(move || plain(rates.get().cache_read)))}
                                <td>
                                    <button type="button" class="icon-button" aria-label="Remove tier" title="Remove tier" on:click=move |_| tiers.update(|list| { list.remove(index); })>
                                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
                                    </button>
                                </td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
            <button type="button" class="pm-add-fallback" on:click=move |_| tiers.update(|list| list.push(TierRow::empty()))>
                <PlusIcon />"Add tier"
            </button>
            <span class="pm-field-note">"A prompt over a tier's size is charged at that row for the whole call, output included. Blank cells use the grey rate. Runs and chats report cost from these; a model without a price reports tokens only."</span>
        </section>
        {
            let images = images.clone();
            move || images().then(|| view! {
                <section class="pm-pane-section">
                    <Field label="Image out" hint="image models">
                        <input class="pm-input mono narrow" type="text" inputmode="decimal" placeholder=move || plain(parse_number::<f64>(&output.get()).ok().flatten().unwrap_or(0.0)) prop:value=move || output_image.get() on:input=move |ev| output_image.set(event_target_value(&ev)) />
                    </Field>
                    <span class="pm-field-note">"The tokens of the images it draws. Blank bills them at the Out rate."</span>
                </section>
            })
        }
        {(!is_new).then(|| view! {
            <section class="pm-pane-section">
                <h3>"Source"</h3>
                <span class="pm-field-note">
                    {if fetched {
                        "From models.dev. Saving makes this price yours, and Fetch latest pricing leaves it alone after that."
                    } else {
                        "Set by hand. Fetch latest pricing leaves it alone."
                    }}
                </span>
            </section>
        })}
        {(!is_new).then(|| view! {
            <section class="pm-pane-section">
                <h3>"Roles with this model"</h3>
                {uses_line(&used_by)}
            </section>
        })}
        {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
        <div class="pm-actions">
            <button type="button" class="ds-button primary" disabled=move || saving.get() on:click=save>
                {move || if saving.get() { "Saving…" } else if is_new { "Add price" } else { "Save" }}
            </button>
            <button type="button" class="ds-button secondary" on:click=move |_| state.selected.set(Selection::None)>"Cancel"</button>
            <span class="ds-spacer"></span>
            {(!is_new).then(|| view! { <button type="button" class="ds-button secondary" on:click=remove>"Remove price"</button> })}
        </div>
    }
}

#[component]
fn GlobalNote(
    view: ModelsView,
    workspace: RwSignal<Option<WorkspaceState>>,
    state: ModelsState,
    #[prop(into)] what: String,
) -> impl IntoView {
    let open_default = move |_| {
        spawn_local(async move {
            if let Ok(next) = ipc::open_workspace(None).await {
                workspace.set(Some(next));
                state.models.set(HashMap::new());
                state.reload();
            }
        });
    };
    view! {
        <div class="pm-callout">
            <b>"Loaded from the global config"</b>
            <span>
                "Set in "<code class="secret-chip">{view.global_file.clone()}</code>", so it's read-only in this project. Open the default workspace to edit it. "
                {what}
            </span>
            <div><button type="button" class="ds-button secondary" on:click=open_default>"Open default workspace"</button></div>
        </div>
    }
}

#[component]
fn GlobalProvider(
    provider: ProviderItem,
    view: ModelsView,
    workspace: RwSignal<Option<WorkspaceState>>,
    state: ModelsState,
) -> impl IntoView {
    let what = if provider.key == KeyState::InFile {
        format!("Its API key is written into that file as plain text; open the default workspace to move it to the Keychain. A provider named {} added here would take its place for this project only.", provider.name)
    } else {
        format!(
            "A provider named {} added here would take its place for this project only.",
            provider.name
        )
    };
    view! {
        <PaneHead name=provider.name.clone() sub=format!("Provider · {}", provider.kind.label()) tags=view! { <OriginPill origin=EntryOrigin::Global global_workspace=false /> }.into_any() />
        <GlobalNote view workspace state what />
        <section class="pm-pane-section">
            <h3>"Connection"</h3>
            <dl class="pm-dl">
                <dt>"Type"</dt><dd>{provider.kind.label()}</dd>
                <dt>"API key"</dt><dd>{provider.key_names.first().map(|n| view! { <code class="secret-chip">{format!("${{{n}}}")}</code> })}" "{key_pill(&provider)}</dd>
                <dt>"Base URL"</dt><dd>{provider.base_url.clone().map(|u| view! { <code>{u}</code> }.into_any()).unwrap_or_else(|| view! { <span class="muted">"default"</span> }.into_any())}</dd>
            </dl>
        </section>
        <section class="pm-pane-section">
            <h3>"Used by"</h3>
            {uses_line(&provider.used_by)}
        </section>
    }
}

#[component]
fn GlobalRole(
    role: RoleItem,
    view: ModelsView,
    workspace: RwSignal<Option<WorkspaceState>>,
    state: ModelsState,
) -> impl IntoView {
    let builtin = view.builtin_description(&role.role).map(str::to_string);
    let sub = match standard_role_note(&role.role) {
        Some(note) => format!("Standard role · {note}"),
        None => "Custom role".to_string(),
    };
    let what = format!(
        "A {} role added here would take its place for this project only.",
        role.role
    );
    let fallbacks = if role.fallbacks.is_empty() {
        view! { <span class="muted">"none"</span> }.into_any()
    } else {
        role.fallbacks
            .iter()
            .map(|f| view! { <span class="pm-dl-line">{model_text(&f.provider, &f.model)}</span> })
            .collect_view()
            .into_any()
    };
    view! {
        <PaneHead name=role.role.clone() sub=sub tags=view! { {kind_pill(role.kind)}<OriginPill origin=EntryOrigin::Global global_workspace=false /> }.into_any() />
        <GlobalNote view workspace state what />
        <section class="pm-pane-section">
            <h3>"Model"</h3>
            <dl class="pm-dl">
                <dt>"Provider"</dt><dd><code class="secret-chip">{role.provider.clone()}</code></dd>
                <dt>"Model"</dt><dd><code class="secret-chip">{role.model.clone()}</code></dd>
                <dt>"Temperature"</dt><dd>{role.temperature.map(|t| t.to_string()).unwrap_or_else(|| "default".to_string())}</dd>
                <dt>"Description"</dt><dd>{match (role.description.clone(), builtin.clone()) {
                    (Some(own), _) => view! { <span>{own}</span> }.into_any(),
                    (None, Some(builtin)) => view! { <span>{builtin}<span class="muted">" · built-in"</span></span> }.into_any(),
                    (None, None) => view! { <span class="muted">"none"</span> }.into_any(),
                }}</dd>
                {(role.kind != Some(ModelType::Image)).then(|| view! {
                    <dt>"Modes"</dt><dd>{if role.takes_images() { "Text, images" } else { "Text only" }}</dd>
                })}
                <dt>"Fallbacks"</dt><dd>{fallbacks}</dd>
            </dl>
        </section>
    }
}

#[component]
fn GlobalPrice(
    price: PriceItem,
    view: ModelsView,
    workspace: RwSignal<Option<WorkspaceState>>,
    state: ModelsState,
) -> impl IntoView {
    let what = format!(
        "A price for {} added here would take its place for this project only.",
        price.model
    );
    view! {
        <PaneHead name=price.model.clone() sub="Price · USD per million tokens" tags=view! { <OriginPill origin=EntryOrigin::Global global_workspace=false /> }.into_any() />
        <GlobalNote view workspace state what />
        <section class="pm-pane-section">
            <h3>"Prices"</h3>
            <dl class="pm-dl">
                <dt>"Input"</dt><dd>{money(price.input)}</dd>
                <dt>"Output"</dt><dd>{money(price.output)}</dd>
                <dt>"Cache write"</dt><dd>{price.cache_write.map(money).unwrap_or_else(|| "default".to_string())}</dd>
                <dt>"Cache read"</dt><dd>{price.cache_read.map(money).unwrap_or_else(|| "default".to_string())}</dd>
                {price.tiers.iter().map(|tier| view! {
                    <dt>{format!("Over {}", token_count(tier.above))}</dt><dd>{tier_text(tier)}</dd>
                }).collect_view()}
            </dl>
        </section>
    }
}

#[component]
fn SetupGuide(view: ModelsView) -> impl IntoView {
    let steps = [
        ("Connect a provider", "Pick one on the left. Its API key goes in the Keychain for this project, never in a file."),
        ("Choose the default model", "Every role uses it until you give a role its own model."),
        ("Tune roles, if you like", "A cheaper model for judge, a stronger one for planner, fallbacks for any of them."),
    ];
    view! {
        <PaneHead name="Set up models" sub="Nothing is configured yet" plain=true />
        <p class="pm-intro">"Chats, plans and agents need at least one provider and a default model. Two steps get you running."</p>
        <ol class="pm-steps">
            {steps.into_iter().enumerate().map(|(index, (title, body))| view! {
                <li class:next=index == 0>
                    <span class="pm-step">{index + 1}</span>
                    <span class="pm-step-text"><b>{title}</b><span>{body}</span></span>
                </li>
            }).collect_view()}
        </ol>
        <p class="pm-field-note">"Saving creates "<code class="secret-chip">{view.file.clone()}</code>"."</p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_drop_trailing_zeros() {
        assert_eq!(money(3.0), "$3");
        assert_eq!(money(0.3), "$0.3");
        assert_eq!(money(3.75), "$3.75");
        assert_eq!(money(0.125), "$0.125");
    }

    #[test]
    fn form_values_keep_every_digit_a_price_has() {
        assert_eq!(plain(0.125), "0.125");
        assert_eq!(plain(0.0125), "0.0125");
        assert_eq!(plain(3.0), "3");
    }

    #[test]
    fn prompt_sizes_read_with_suffixes_and_separators() {
        assert_eq!(parse_tokens("100k"), Some(100_000));
        assert_eq!(parse_tokens(" 272,000 "), Some(272_000));
        assert_eq!(parse_tokens("1M"), Some(1_000_000));
        assert_eq!(parse_tokens("1.5k"), Some(1_500));
        assert_eq!(parse_tokens(""), None);
        assert_eq!(parse_tokens("0"), None);
        assert_eq!(parse_tokens("lots"), None);
    }

    #[test]
    fn blank_tier_cells_show_the_rate_the_cost_uses() {
        let base = BaseRates::new(0.1, 0.5, Some(0.125), Some(0.01));
        let tier = base.tier(Some(0.5), Some(2.5));
        assert_eq!(plain(tier.cache_write), "0.625");
        assert_eq!(plain(tier.cache_read), "0.05");
        let blank = BaseRates::new(3.0, 15.0, None, None).tier(Some(6.0), None);
        assert_eq!(plain(blank.output), "15");
        assert_eq!(plain(blank.cache_write), "7.5");
        assert_eq!(plain(blank.cache_read), "0.6");
    }

    #[test]
    fn numbers_parse_with_or_without_a_dollar_sign() {
        assert_eq!(parse_number::<f64>(" $1.50 "), Ok(Some(1.5)));
        assert_eq!(parse_number::<f64>(""), Ok(None));
        assert_eq!(parse_number::<f64>("abc"), Err(()));
    }

    #[test]
    fn global_entries_are_editable_only_in_the_global_workspace() {
        let mut view = ModelsView::default();
        assert!(editable(&view, EntryOrigin::Workspace));
        assert!(!editable(&view, EntryOrigin::Global));
        view.global_workspace = true;
        assert!(editable(&view, EntryOrigin::Global));
        view.blocked = Some("old".to_string());
        assert!(!editable(&view, EntryOrigin::Workspace));
    }
}
