use super::models::OriginPill;
use super::secrets::SecretsState;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    Credentials, EntryOrigin, FilesChoice, KeyState, SecretScope, StateBackend, StorageEdit,
    StorageKey, StorageProbe, StorageView,
};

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

#[component]
pub fn StorageTab(state: StorageState, secrets: SecretsState) -> impl IntoView {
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

    let set_secret = Callback::new(move |name: String| {
        secrets.set(
            name.clone(),
            Some(format!("S3 file storage reads {name} to reach the bucket.")),
            false,
            SecretScope::Project,
        );
    });
    let save = move |_| {
        saving.set(true);
        error.set(None);
        let edit = draft.get_untracked();
        spawn_local(async move {
            match ipc::save_storage(&edit).await {
                Ok(next) => state.apply(next),
                Err(message) => error.set(Some(message)),
            }
            saving.set(false);
        });
    };
    let revert = move |_| {
        draft.set(view.with_untracked(StorageView::edit));
        error.set(None);
        probe.set(None);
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
        view! {
            <div class="storage-usage">
                <div><span class="k">"Sessions"</span><span class="v">{count(u.sessions, "session", "sessions")}</span><span class="s">{format!("{} on disk", size(u.session_bytes))}</span></div>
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
                        <button type="button" role="radio" aria-checked=move || (draft.with(|d| d.state) == b).to_string() on:click=move |_| draft.update(|d| d.state = b)>{b.label()}</button>
                    }).collect_view()}
                </div>
                <p class="hint">"In memory forgets every session when Dive quits. Use it for throwaway workspaces."</p>
            </section>

            <section class="storage-group">
                <div class="storage-group-head"><h3>"Images and attachments"</h3>{move || view! { <Origin origin=view.with(|v| v.files_origin) global_workspace=gw() /> }}</div>
                <div class="segmented" role="radiogroup" aria-label="Images and attachments">
                    {FilesChoice::CHOICES.into_iter().map(|f| view! {
                        <button type="button" role="radio" aria-checked=move || (draft.with(|d| d.files) == f).to_string() on:click=move |_| { draft.update(|d| d.files = f); probe.set(None); }>{f.label()}</button>
                    }).collect_view()}
                </div>
                {missing_banner}
                {s3_form}
                <p class="hint">{move || if draft.with(|d| d.files == FilesChoice::S3) {
                    "Files already saved on this Mac stay there; chats that show them won't find them in the bucket."
                } else {
                    "Generated images, images from tools and files you attach to chats. With conversations keeps them in the data folder, or in memory when conversations are."
                }}</p>
            </section>

            {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
            <div class="storage-actions">
                <span class="storage-where">"Saves to "<code>{move || view.with(|v| v.file.clone())}</code></span>
                <button type="button" class="ds-button ghost" disabled=move || !state.dirty() on:click=revert>"Revert"</button>
                <button type="button" class="ds-button primary" disabled=move || !state.dirty() || saving.get() || view.with(|v| v.blocked.is_some()) on:click=save>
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
    fn counts_are_singular_or_plural() {
        assert_eq!(count(1, "session", "sessions"), "1 session");
        assert_eq!(count(0, "session", "sessions"), "0 sessions");
    }
}
