use super::models::OriginPill;
use super::secrets::SecretsState;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    parse_connections, Credentials, EntryOrigin, FilesChoice, KeyState, PostgresProbe, SecretScope,
    StateBackend, StorageEdit, StorageIdentity, StorageKey, StorageProbe, StorageView,
    DEFAULT_MAX_CONNECTIONS,
};

#[derive(Clone, Copy)]
pub struct StoreProblem(pub RwSignal<Option<String>>);

pub const IDENTITY_NEEDED: &str = "Postgres needs a user and a tenant under Identity.";

pub fn store_problem_of(view: &StorageView, probe: Option<&PostgresProbe>) -> Option<String> {
    let postgres = match view.env_override.as_deref() {
        Some(backend) => backend == "postgres",
        None => view.state == StateBackend::Postgres,
    };
    if !postgres {
        return None;
    }
    if view.url_missing() {
        let name = view
            .url
            .name
            .clone()
            .unwrap_or_else(|| POSTGRES_URL_NAME.to_string());
        return Some(format!("{name} isn't set."));
    }
    if view.identity.incomplete_for(StateBackend::Postgres) {
        return Some(IDENTITY_NEEDED.to_string());
    }
    probe.filter(|probe| !probe.ok).map(|probe| {
        probe
            .error
            .clone()
            .unwrap_or_else(|| "the database didn't answer".to_string())
    })
}

pub async fn store_problem() -> Option<String> {
    let view = ipc::storage_view().await.ok()?;
    if let Some(problem) = store_problem_of(&view, None) {
        return Some(problem);
    }
    if view.state != StateBackend::Postgres {
        return None;
    }
    let probe = ipc::probe_postgres().await.ok()?;
    store_problem_of(&view, Some(&probe))
}

const POSTGRES_URL_NAME: &str = "DIVE_POSTGRES_URL";

fn url_key(view: &StorageView) -> StorageKey {
    if view.state == StateBackend::Postgres {
        return view.url.clone();
    }
    StorageKey {
        name: Some(POSTGRES_URL_NAME.to_string()),
        state: None,
    }
}

fn secret_purpose(name: &str, url: &str) -> String {
    if name == url {
        format!("The Postgres session store reads {name} to connect.")
    } else {
        format!("S3 file storage reads {name} to reach the bucket.")
    }
}

fn postgres_result(probe: &PostgresProbe) -> String {
    match (&probe.error, probe.schema) {
        (Some(error), _) => error.clone(),
        (None, Some(schema)) => format!(
            "Connected in {} ms · schema {schema} · can read and write",
            probe.millis
        ),
        (None, None) => format!("Connected in {} ms", probe.millis),
    }
}

#[derive(Clone, Copy)]
pub struct StorageState {
    pub view: RwSignal<StorageView>,
    pub draft: RwSignal<StorageEdit>,
    pub loaded: RwSignal<bool>,
}

impl StorageState {
    pub fn new() -> Self {
        Self {
            view: RwSignal::new(StorageView::default()),
            draft: RwSignal::new(StorageEdit::default()),
            loaded: RwSignal::new(false),
        }
    }

    pub fn reload(self) {
        spawn_local(async move {
            if let Ok(view) = ipc::storage_view().await {
                self.apply(view);
            }
        });
    }

    pub fn refresh(self) {
        spawn_local(async move {
            if let Ok(view) = ipc::storage_view().await {
                self.view.set(view);
            }
        });
    }

    pub fn apply(self, view: StorageView) {
        self.draft.set(view.edit());
        self.view.set(view);
        self.loaded.set(true);
    }

    pub fn dirty(self) -> bool {
        self.loaded.get() && self.draft.get() != self.view.with(StorageView::edit)
    }
}

impl Default for StorageState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn count(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn optional(text: String) -> Option<String> {
    (!text.trim().is_empty()).then_some(text)
}

#[component]
fn Origin(origin: Option<EntryOrigin>, global_workspace: bool) -> impl IntoView {
    match origin {
        Some(origin) => view! { <OriginPill origin global_workspace /> }.into_any(),
        None => view! { <span class="pm-pill neutral">"Default"</span> }.into_any(),
    }
}

#[component]
fn Text(
    label: &'static str,
    #[prop(optional)] hint: &'static str,
    #[prop(optional)] note: &'static str,
    #[prop(optional)] wide: bool,
    #[prop(optional)] placeholder: &'static str,
    value: Signal<String>,
    set: Callback<String>,
) -> impl IntoView {
    view! {
        <label class="pm-field storage-field" class:wide=wide>
            <span class="pm-field-label">{label}{(!hint.is_empty()).then(|| view! { " "<span class="muted">{hint}</span> })}</span>
            <input class="pm-input mono" type="text" spellcheck="false" placeholder=placeholder prop:value=move || value.get() on:input=move |ev| set.run(event_target_value(&ev)) />
            {(!note.is_empty()).then(|| view! { <p class="pm-field-note">{note}</p> })}
        </label>
    }
}

#[component]
fn KeyField(label: &'static str, key: StorageKey, set: Callback<String>) -> impl IntoView {
    let name = key.name.clone().unwrap_or_default();
    let state = match key.state {
        Some(KeyState::Set) => {
            view! { <span class="storage-key-ok">"In Keychain"</span> }.into_any()
        }
        Some(KeyState::InEnv) => {
            view! { <span class="storage-key-ok">"From environment"</span> }.into_any()
        }
        Some(KeyState::Unreadable) => {
            view! { <span class="storage-key-bad">"Can't read"</span> }.into_any()
        }
        Some(KeyState::InFile) => {
            view! { <span class="storage-key-bad">"Written in config"</span> }.into_any()
        }
        Some(KeyState::Missing) => {
            view! { <span class="storage-key-bad">"Not set"</span> }.into_any()
        }
        Some(KeyState::None) | None => {
            view! { <span class="storage-key-new">"Set after saving"</span> }.into_any()
        }
    };
    let missing = key.state == Some(KeyState::Missing);
    let settable = matches!(key.state, Some(KeyState::Missing | KeyState::Set));
    let action = if missing { "Set" } else { "Change" };
    view! {
        <div class="pm-field storage-field">
            <span class="pm-field-label">{label}</span>
            <div class="storage-key" class:missing=missing>
                <code class="secret-chip">{name.clone()}</code>
                {state}
                {settable.then(|| view! {
                    <button type="button" class="ds-button ghost small" on:click=move |_| set.run(name.clone())>{action}</button>
                })}
            </div>
        </div>
    }
}

fn identity_field(identity: &StorageIdentity, key: &str) -> Option<String> {
    match key {
        "user" => identity.user.clone(),
        "tenant" => identity.tenant.clone(),
        "deployment" => identity.deployment.clone(),
        _ => identity.environment.clone(),
    }
}

fn set_identity_field(identity: &mut StorageIdentity, key: &str, value: Option<String>) {
    match key {
        "user" => identity.user = value,
        "tenant" => identity.tenant = value,
        "deployment" => identity.deployment = value,
        _ => identity.environment = value,
    }
}

#[component]
fn IdentityFields(state: StorageState) -> impl IntoView {
    let draft = state.draft;
    let view = state.view;
    let defaults = move || view.with(|v| v.identity_defaults.clone());
    let fields: [(&'static str, &'static str, bool); 4] = [
        ("user", "User", false),
        ("tenant", "Tenant", false),
        ("deployment", "Deployment", true),
        ("environment", "Environment", true),
    ];
    view! {
        <div class="storage-form">
            {fields.into_iter().map(|(key, label, optional_field)| {
                let placeholder = move || {
                    let d = defaults();
                    match key {
                        "user" => d.user,
                        "tenant" => d.tenant,
                        "deployment" => d.deployment,
                        _ => d.environment,
                    }
                };
                view! {
                    <label class="pm-field storage-field">
                        <span class="pm-field-label">{label}{optional_field.then(|| view! { " "<span class="muted">"optional"</span> })}</span>
                        <input
                            class="pm-input mono"
                            type="text"
                            spellcheck="false"
                            placeholder=placeholder
                            prop:value=move || draft.with(|d| identity_field(&d.identity, key).unwrap_or_default())
                            on:input=move |ev| draft.update(|d| set_identity_field(&mut d.identity, key, optional(event_target_value(&ev))))
                        />
                    </label>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
pub fn StorageTab(state: StorageState, secrets: SecretsState) -> impl IntoView {
    let problem = use_context::<StoreProblem>();
    Effect::new(move |seen: Option<()>| {
        secrets.view.track();
        if seen.is_some() {
            state.refresh();
        }
    });
    let draft = state.draft;
    let view = state.view;
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let probe = RwSignal::new(None::<Result<StorageProbe, String>>);
    let probing = RwSignal::new(false);
    let gw = move || view.with(|v| v.global_workspace);

    let pg_probe = RwSignal::new(None::<Result<PostgresProbe, String>>);
    let pg_probing = RwSignal::new(false);
    let set_secret = Callback::new(move |name: String| {
        let url = view.with_untracked(|v| v.url.name.clone().unwrap_or_default());
        secrets.set(
            name.clone(),
            Some(secret_purpose(&name, &url)),
            false,
            SecretScope::Project,
        );
        pg_probe.set(None);
    });
    let test_postgres = move |_| {
        pg_probing.set(true);
        pg_probe.set(None);
        spawn_local(async move {
            pg_probe.set(Some(ipc::probe_postgres().await));
            pg_probing.set(false);
        });
    };
    let choose_state = move |backend: StateBackend| {
        draft.update(|d| {
            d.state = backend;
            if !d.files.allowed_with(backend) {
                d.files = FilesChoice::S3;
            }
        });
        pg_probe.set(None);
    };
    let save = move |_| {
        saving.set(true);
        error.set(None);
        let edit = draft.get_untracked();
        spawn_local(async move {
            match ipc::save_storage(&edit).await {
                Ok(next) => {
                    state.apply(next);
                    if let Some(problem) = problem {
                        problem.0.set(store_problem().await);
                    }
                }
                Err(message) => error.set(Some(message)),
            }
            saving.set(false);
        });
    };
    let revert = move |_| {
        draft.set(view.with_untracked(StorageView::edit));
        error.set(None);
        probe.set(None);
        pg_probe.set(None);
    };
    let test = move |_| {
        probing.set(true);
        probe.set(None);
        let edit = draft.get_untracked();
        spawn_local(async move {
            probe.set(Some(ipc::probe_storage(&edit).await));
            probing.set(false);
        });
    };
    let choose_dir = move |_| {
        spawn_local(async move {
            if let Ok(Some(dir)) = ipc::pick_data_dir().await {
                draft.update(|d| d.data_dir = dir);
            }
        });
    };
    let reveal = move |_| {
        spawn_local(async move {
            if let Err(message) = ipc::reveal_data_dir().await {
                error.set(Some(message));
            }
        });
    };
    let field = move |get: fn(&StorageEdit) -> Option<String>| {
        Signal::derive(move || draft.with(|d| get(d).unwrap_or_default()))
    };
    let setter = move |put: fn(&mut StorageEdit, Option<String>)| {
        Callback::new(move |text: String| {
            draft.update(|d| put(d, optional(text)));
            probe.set(None);
        })
    };

    let usage = move || {
        let v = view.get();
        let u = v.usage;
        let s3 = v.files == FilesChoice::S3;
        let files = if s3 {
            let place = match (v.bucket.clone(), v.prefix.clone()) {
                (Some(bucket), Some(prefix)) => format!("{bucket} / {prefix}"),
                (Some(bucket), None) => bucket,
                (None, _) => "No bucket set".to_string(),
            };
            view! {
                <div><span class="k">"Images and attachments"</span><span class="v">"In S3"</span><span class="s">{place}</span></div>
                <div><span class="k">"Download cache"</span><span class="v">{size(u.cache_bytes)}</span><span class="s">"of 512 MB, oldest cleared first"</span></div>
            }
            .into_any()
        } else {
            view! {
                <div><span class="k">"Images and attachments"</span><span class="v">{count(u.files, "file", "files")}</span><span class="s">{format!("{} on disk", size(u.file_bytes))}</span></div>
                <div><span class="k">"Data folder"</span><span class="v mono">{v.data_dir.clone()}</span><span class="s">{format!("{} total", size(u.session_bytes + u.file_bytes + u.cache_bytes))}</span></div>
            }
            .into_any()
        };
        let sessions = if v.state == StateBackend::Postgres {
            view! { <div><span class="k">"Sessions"</span><span class="v">"Postgres"</span><span class="s">"Shared with everyone on the database"</span></div> }.into_any()
        } else {
            view! { <div><span class="k">"Sessions"</span><span class="v">{count(u.sessions, "session", "sessions")}</span><span class="s">{format!("{} on disk", size(u.session_bytes))}</span></div> }.into_any()
        };
        view! {
            <div class="storage-usage">
                {sessions}
                {files}
            </div>
        }
    };

    let missing_banner = move || {
        let v = view.get();
        let d = draft.get();
        if d.files != FilesChoice::S3
            || d.credentials != Credentials::Keychain
            || v.files != FilesChoice::S3
            || v.credentials != Credentials::Keychain
        {
            return None;
        }
        let missing: Vec<String> = [&v.access_key, &v.secret_key]
            .into_iter()
            .filter(|key| key.state == Some(KeyState::Missing))
            .filter_map(|key| key.name.clone())
            .collect();
        let first = missing.first()?.clone();
        let names = missing.join(" and ");
        let (verb, until) = if missing.len() == 1 {
            ("isn't", "it is")
        } else {
            ("aren't", "they are")
        };
        Some(view! {
            <div class="storage-banner failed">
                <b>"Images can't be saved"</b>
                <span>{format!("{names} {verb} set, so generated images and attachments fail until {until}.")}</span>
                <button type="button" class="ds-button secondary small" on:click=move |_| set_secret.run(first.clone())>"Set secret"</button>
            </div>
        })
    };

    let url_banner = move || {
        let v = view.get();
        (draft.with(|d| d.state == StateBackend::Postgres) && v.url_missing()).then(|| {
            let name = v.url.name.clone().unwrap_or_else(|| POSTGRES_URL_NAME.to_string());
            view! {
                <div class="storage-banner failed">
                    <b>"Sessions can't load"</b>
                    <span>{format!("{name} isn't set, so Dive can't open the session store until it is.")}</span>
                    <button type="button" class="ds-button secondary small" on:click=move |_| set_secret.run(name.clone())>"Set secret"</button>
                </div>
            }
        })
    };

    let postgres_form = move || {
        (draft.with(|d| d.state == StateBackend::Postgres)).then(|| {
            let saved = move || view.with(|v| v.state == StateBackend::Postgres);
            let key = view.with(url_key);
            let ready = saved() && key.state.is_some_and(KeyState::available);
            view! {
                <div class="storage-form">
                    <KeyField label="Connection URL" key set=set_secret />
                    <label class="pm-field storage-field">
                        <span class="pm-field-label">"Connections"" "<span class="muted">"optional"</span></span>
                        <input
                            class="pm-input mono"
                            type="number"
                            min="1"
                            step="1"
                            placeholder=DEFAULT_MAX_CONNECTIONS.to_string()
                            prop:value=move || draft.with(|d| d.max_connections.map(|n| n.to_string()).unwrap_or_default())
                            on:input=move |ev| draft.update(|d| d.max_connections = parse_connections(&event_target_value(&ev)))
                        />
                        <p class="pm-field-note">{format!("The most connections Dive opens to the database. Empty means {DEFAULT_MAX_CONNECTIONS}.")}</p>
                    </label>
                    <p class="pm-field-note wide">"A role that can read and write sessions, runs, entries, spans and tool_shapes, and delete sessions. Dive never migrates from here: run dive store migrate, or let dive serve do it."</p>
                    <div class="pm-test wide">
                        <button type="button" class="ds-button secondary" disabled=move || pg_probing.get() || !ready on:click=test_postgres>
                            {move || if pg_probing.get() { "Testing…" } else { "Test connection" }}
                        </button>
                        {move || match pg_probe.get() {
                            Some(Ok(p)) if p.ok => Some(view! { <span class="pm-test-ok">{postgres_result(&p)}</span> }.into_any()),
                            Some(Ok(p)) => Some(view! { <span class="pm-test-bad">{postgres_result(&p)}</span> }.into_any()),
                            Some(Err(message)) => Some(view! { <span class="pm-test-bad">{message}</span> }.into_any()),
                            None if !saved() => Some(view! { <span class="pm-field-note">"Save first, then set the URL"</span> }.into_any()),
                            None => None,
                        }}
                    </div>
                </div>
            }
        })
    };

    let s3_form = move || {
        (draft.with(|d| d.files == FilesChoice::S3)).then(|| {
            let v = view.get();
            let keychain = move || draft.with(|d| d.credentials == Credentials::Keychain);
            view! {
                <div class="storage-form">
                    <Text label="Bucket" value=field(|d| d.bucket.clone()) set=setter(|d, v| d.bucket = v) />
                    <Text label="Prefix" hint="optional" value=field(|d| d.prefix.clone()) set=setter(|d, v| d.prefix = v) />
                    <Text label="Endpoint" hint="optional, for S3-compatible stores" wide=true placeholder="AWS" note="Leave empty for AWS. Garage, MinIO, R2 and other S3-compatible stores need their URL here." value=field(|d| d.endpoint.clone()) set=setter(|d, v| d.endpoint = v) />
                    <Text label="Region" hint="optional" value=field(|d| d.region.clone()) set=setter(|d, v| d.region = v) />
                    <div class="pm-field storage-field">
                        <span class="pm-field-label">"Credentials"</span>
                        <div class="segmented" role="radiogroup" aria-label="Credentials">
                            {Credentials::CHOICES.into_iter().map(|c| view! {
                                <button type="button" role="radio" aria-checked=move || (draft.with(|d| d.credentials) == c).to_string() on:click=move |_| { draft.update(|d| d.credentials = c); probe.set(None); }>{c.label()}</button>
                            }).collect_view()}
                        </div>
                    </div>
                    <Show when=keychain fallback=|| view! {
                        <p class="pm-field-note wide">"Uses AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY from Dive's environment, or the shared AWS profile."</p>
                    }>
                        <KeyField label="Access key ID" key=v.access_key.clone() set=set_secret />
                        <KeyField label="Secret access key" key=v.secret_key.clone() set=set_secret />
                    </Show>
                    <div class="pm-test wide">
                        <button type="button" class="ds-button secondary" disabled=move || probing.get() on:click=test>
                            {move || if probing.get() { "Testing…" } else { "Test connection" }}
                        </button>
                        {move || probe.get().map(|result| match result {
                            Ok(p) if p.ok => view! { <span class="pm-test-ok">{format!("Wrote, read and deleted a test file in {} ms", p.millis)}</span> }.into_any(),
                            Ok(p) => view! { <span class="pm-test-bad">{p.error.unwrap_or_else(|| "couldn't reach the bucket".to_string())}</span> }.into_any(),
                            Err(message) => view! { <span class="pm-test-bad">{message}</span> }.into_any(),
                        })}
                    </div>
                </div>
            }
        })
    };

    view! {
        <div class="storage">
            {move || problem.and_then(|problem| problem.0.get()).map(|reason| view! {
                <div class="storage-banner failed" role="alert">
                    <b>"Can't open the session store"</b>
                    <span>{reason}</span>
                </div>
            })}
            {move || view.with(|v| v.blocked.clone()).map(|reason| view! {
                <div class="storage-banner failed"><b>"Can't save"</b><span>{reason}</span></div>
            })}
            {move || state.loaded.get().then(usage)}

            <section class="storage-group">
                <div class="storage-group-head"><h3>"Data folder"</h3>{move || view! { <Origin origin=view.with(|v| v.data_dir_origin) global_workspace=gw() /> }}</div>
                <div class="storage-path">
                    <input id="storage-data-dir" class="pm-input mono" type="text" spellcheck="false" aria-label="Data folder" prop:value=move || draft.with(|d| d.data_dir.clone()) on:input=move |ev| draft.update(|d| d.data_dir = event_target_value(&ev)) />
                    <button type="button" class="ds-button secondary" on:click=choose_dir>"Choose…"</button>
                    <button type="button" class="ds-button ghost" on:click=reveal>"Show in Finder"</button>
                </div>
                <p class="hint">"Sessions, run history and local files live here. Changing it starts from an empty folder; Dive doesn't move what's already there."</p>
            </section>

            <section class="storage-group">
                <div class="storage-group-head"><h3>"Conversations and runs"</h3>{move || view! { <Origin origin=view.with(|v| v.state_origin) global_workspace=gw() /> }}</div>
                {move || view.with(|v| v.env_override.clone()).map(|value| view! {
                    <div class="storage-banner">
                        <b>{format!("DIVE_STORAGE={value}")}</b>
                        <span>"The environment overrides this choice. Unset DIVE_STORAGE to use the setting below."</span>
                    </div>
                })}
                <div class="segmented" role="radiogroup" aria-label="Conversations and runs">
                    {StateBackend::CHOICES.into_iter().map(|b| view! {
                        <button type="button" role="radio" aria-checked=move || (draft.with(|d| d.state) == b).to_string() on:click=move |_| choose_state(b)>{b.label()}</button>
                    }).collect_view()}
                </div>
                {url_banner}
                {postgres_form}
                <p class="hint">{move || match draft.with(|d| d.state) {
                    StateBackend::Postgres => "Shared with your team. Your runs hold a lease while they run, so a Mac that sleeps for 30 seconds mid-turn ends that turn as failed.",
                    _ => "In memory forgets every session when Dive quits. Use it for throwaway workspaces.",
                }}</p>
            </section>

            <section class="storage-group">
                <div class="storage-group-head"><h3>"Identity"</h3>{move || view! { <Origin origin=view.with(|v| v.identity_origin) global_workspace=gw() /> }}</div>
                <IdentityFields state />
                {move || draft.with(|d| d.identity.incomplete_for(d.state)).then(|| view! {
                    <p class="pm-test-bad">{IDENTITY_NEEDED}</p>
                })}
                <p class="hint">"Recorded on every chat and run you start. User and tenant are needed for Postgres; on disk, the user falls back to your login and then this Mac's name."</p>
            </section>

            <section class="storage-group">
                <div class="storage-group-head"><h3>"Images and attachments"</h3>{move || view! { <Origin origin=view.with(|v| v.files_origin) global_workspace=gw() /> }}</div>
                <div class="segmented" role="radiogroup" aria-label="Images and attachments">
                    {FilesChoice::CHOICES.into_iter().map(|f| view! {
                        <button type="button" role="radio" aria-checked=move || (draft.with(|d| d.files) == f).to_string() disabled=move || !f.allowed_with(draft.with(|d| d.state)) on:click=move |_| { draft.update(|d| d.files = f); probe.set(None); }>{f.label()}</button>
                    }).collect_view()}
                </div>
                {missing_banner}
                {s3_form}
                <p class="hint">{move || if draft.with(|d| d.state == StateBackend::Postgres) {
                    "Postgres sessions need a shared bucket so teammates can open each other's images and attachments. On disk and With conversations are unavailable while conversations are in Postgres."
                } else if draft.with(|d| d.files == FilesChoice::S3) {
                    "Files already saved on this Mac stay there; chats that show them won't find them in the bucket."
                } else {
                    "Generated images, images from tools and files you attach to chats. With conversations keeps them in the data folder, or in memory when conversations are."
                }}</p>
            </section>

            {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
            <div class="storage-actions">
                <span class="storage-where">"Saves to "<code>{move || view.with(|v| v.file.clone())}</code></span>
                <button type="button" class="ds-button ghost" disabled=move || !state.dirty() on:click=revert>"Revert"</button>
                <button type="button" class="ds-button primary" disabled=move || !state.dirty() || saving.get() || view.with(|v| v.blocked.is_some()) || draft.with(|d| d.identity.incomplete_for(d.state)) on:click=save>
                    {move || if saving.get() { "Saving…" } else { "Save" }}
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_finder() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(18_400_000), "17.5 MB");
        assert_eq!(size(412 * 1024 * 1024), "412 MB");
        assert_eq!(size(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn the_postgres_url_reads_set_after_saving_until_postgres_is_saved() {
        let saved = StorageView {
            state: StateBackend::Postgres,
            url: StorageKey {
                name: Some("TEAM_DB".into()),
                state: Some(KeyState::Set),
            },
            ..StorageView::default()
        };
        assert_eq!(url_key(&saved).name.as_deref(), Some("TEAM_DB"));
        let local = StorageView::default();
        assert_eq!(url_key(&local).name.as_deref(), Some(POSTGRES_URL_NAME));
        assert_eq!(url_key(&local).state, None);
    }

    #[test]
    fn a_postgres_test_reads_its_schema_or_its_error() {
        let ok = PostgresProbe {
            ok: true,
            millis: 42,
            schema: Some(2),
            error: None,
        };
        assert_eq!(
            postgres_result(&ok),
            "Connected in 42 ms · schema 2 · can read and write"
        );
        let refused = PostgresProbe {
            error: Some("dive_desktop can't insert into entries".into()),
            ..ok
        };
        assert_eq!(
            postgres_result(&refused),
            "dive_desktop can't insert into entries"
        );
    }

    #[test]
    fn secrets_are_explained_by_what_reads_them() {
        assert!(secret_purpose("DIVE_POSTGRES_URL", "DIVE_POSTGRES_URL").contains("Postgres"));
        assert!(secret_purpose("DIVE_S3_ACCESS_KEY_ID", "DIVE_POSTGRES_URL").contains("S3"));
    }

    #[test]
    fn the_store_problem_names_the_first_thing_stopping_postgres() {
        let local = StorageView::default();
        assert_eq!(store_problem_of(&local, None), None);
        let mut postgres = StorageView {
            state: StateBackend::Postgres,
            url: StorageKey {
                name: Some(POSTGRES_URL_NAME.into()),
                state: Some(KeyState::Missing),
            },
            ..StorageView::default()
        };
        assert_eq!(
            store_problem_of(&postgres, None).as_deref(),
            Some("DIVE_POSTGRES_URL isn't set.")
        );
        postgres.url.state = Some(KeyState::Set);
        assert_eq!(
            store_problem_of(&postgres, None).as_deref(),
            Some(IDENTITY_NEEDED)
        );
        postgres.identity = StorageIdentity {
            user: Some("ada@example.com".into()),
            tenant: Some("acme".into()),
            ..StorageIdentity::default()
        };
        assert_eq!(store_problem_of(&postgres, None), None);
        let refused = PostgresProbe {
            ok: false,
            millis: 3,
            schema: Some(4),
            error: Some("schema 4; this build of Dive reads schema 3".into()),
        };
        assert_eq!(
            store_problem_of(&postgres, Some(&refused)).as_deref(),
            Some("schema 4; this build of Dive reads schema 3")
        );
        let overridden = StorageView {
            env_override: Some("file".into()),
            ..postgres
        };
        assert_eq!(store_problem_of(&overridden, Some(&refused)), None);
    }

    #[test]
    fn counts_are_singular_or_plural() {
        assert_eq!(count(1, "session", "sessions"), "1 session");
        assert_eq!(count(0, "session", "sessions"), "0 sessions");
    }
}
