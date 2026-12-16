use anyhow::Result;
use dive_config::{FilesBackend, StorageBackend};
use dive_runtime::ops::models::Layers;
use dive_runtime::ops::models::{KeyState as OpsKey, Origin};
use dive_runtime::ops::storage::{
    self as ops, FilesEdit, FilesEntry, KeyEntry, ACCESS_KEY_NAME, POSTGRES_URL_NAME,
    SECRET_KEY_NAME,
};
use dive_runtime::runtime::Workspace;
use dive_runtime::secrets::Secrets;
use loon_dive_ipc::{
    Credentials, EntryOrigin, FilesChoice, KeyState, PostgresProbe, RunIdentity, StateBackend,
    StorageEdit, StorageIdentity, StorageKey, StorageProbe, StorageUsage, StorageView,
};
use std::path::{Path, PathBuf};

const IDENTITY: &str = "identity";
const IDENTITY_KEYS: [&str; 4] = ["user", "tenant", "deployment", "environment"];
const DESKTOP_DEPLOYMENT: &str = "desktop";

fn identity_paths(layers: &Layers) -> Vec<(PathBuf, Origin)> {
    if layers.global_workspace || layers.isolated {
        vec![(layers.file.clone(), Origin::Workspace)]
    } else {
        vec![
            (layers.global.clone(), Origin::Global),
            (layers.file.clone(), Origin::Workspace),
        ]
    }
}

fn identity_value(identity: &StorageIdentity, key: &str) -> Option<String> {
    match key {
        "user" => identity.user.clone(),
        "tenant" => identity.tenant.clone(),
        "deployment" => identity.deployment.clone(),
        _ => identity.environment.clone(),
    }
}

fn set_identity_value(identity: &mut StorageIdentity, key: &str, value: Option<String>) {
    match key {
        "user" => identity.user = value,
        "tenant" => identity.tenant = value,
        "deployment" => identity.deployment = value,
        _ => identity.environment = value,
    }
}

pub fn read_identity(layers: &Layers) -> (StorageIdentity, Option<EntryOrigin>) {
    let mut identity = StorageIdentity::default();
    let mut found = None;
    for (path, layer) in identity_paths(layers) {
        let Some(table) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok())
        else {
            continue;
        };
        let Some(section) = table.get(IDENTITY).and_then(toml::Value::as_table) else {
            continue;
        };
        for key in IDENTITY_KEYS {
            if let Some(value) = section.get(key).and_then(toml::Value::as_str) {
                set_identity_value(&mut identity, key, trimmed(&Some(value.to_string())));
                found = Some(origin(layer));
            }
        }
    }
    (identity, found)
}

pub fn identity_defaults() -> RunIdentity {
    let local = dive_runtime::identity::local(
        &dive_config::IdentityConfig::default(),
        DESKTOP_DEPLOYMENT,
        std::env::var("USER").ok(),
        dive_runtime::identity::hostname,
    );
    crate::sessions::identity(&local)
}

pub fn identity_changes(
    shown: &StorageIdentity,
    edit: &StorageIdentity,
) -> Vec<(&'static str, Option<String>)> {
    IDENTITY_KEYS
        .into_iter()
        .filter_map(|key| {
            let wanted = trimmed(&identity_value(edit, key));
            (wanted != trimmed(&identity_value(shown, key))).then_some((key, wanted))
        })
        .collect()
}

fn write_identity(file: &Path, changes: &[(&'static str, Option<String>)]) -> Result<()> {
    if changes.is_empty() {
        return Ok(());
    }
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|error| anyhow::anyhow!("parsing {}: {error}", file.display()))?;
    let section = doc
        .entry(IDENTITY)
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
        .as_table_mut()
        .ok_or_else(|| anyhow::anyhow!("[{IDENTITY}] must be a table"))?;
    for (key, value) in changes {
        match value {
            Some(value) => {
                section.insert(key, toml_edit::value(value.as_str()));
            }
            None => {
                section.remove(key);
            }
        }
    }
    if section.is_empty() {
        doc.remove(IDENTITY);
    }
    let temp = file.with_extension("toml.tmp");
    std::fs::write(&temp, doc.to_string())?;
    std::fs::rename(&temp, file)?;
    Ok(())
}

fn origin(origin: Origin) -> EntryOrigin {
    match origin {
        Origin::Workspace => EntryOrigin::Workspace,
        Origin::Global => EntryOrigin::Global,
    }
}

fn state_backend(backend: StorageBackend) -> StateBackend {
    match backend {
        StorageBackend::File => StateBackend::File,
        StorageBackend::Memory => StateBackend::Memory,
        StorageBackend::Postgres => StateBackend::Postgres,
    }
}

fn storage_backend(backend: StateBackend) -> StorageBackend {
    match backend {
        StateBackend::File => StorageBackend::File,
        StateBackend::Memory => StorageBackend::Memory,
        StateBackend::Postgres => StorageBackend::Postgres,
    }
}

fn files_choice(files: Option<&FilesEntry>) -> FilesChoice {
    match files.map(|files| files.backend) {
        None => FilesChoice::Follow,
        Some(FilesBackend::File) => FilesChoice::File,
        Some(FilesBackend::Memory) => FilesChoice::Memory,
        Some(FilesBackend::S3) => FilesChoice::S3,
    }
}

fn key_state(state: OpsKey) -> KeyState {
    match state {
        OpsKey::None => KeyState::None,
        OpsKey::Set => KeyState::Set,
        OpsKey::InEnv => KeyState::InEnv,
        OpsKey::Missing => KeyState::Missing,
        OpsKey::InFile => KeyState::InFile,
        OpsKey::Unreadable => KeyState::Unreadable,
    }
}

fn key(entry: Option<&KeyEntry>, default: &str) -> StorageKey {
    match entry.filter(|entry| entry.value.is_some()) {
        Some(entry) => StorageKey {
            name: entry.names.first().cloned(),
            state: Some(key_state(entry.state)),
        },
        None => StorageKey {
            name: Some(default.to_string()),
            state: None,
        },
    }
}

fn uses_keys(files: Option<&FilesEntry>) -> bool {
    files.is_some_and(|files| {
        files.access_key_id.value.is_some() || files.secret_access_key.value.is_some()
    })
}

pub fn view(root: &Path, data_dir: &Path) -> StorageView {
    let workspace = Workspace::new(root);
    let view = ops::view(&workspace, &Secrets::system());
    let (identity, identity_origin) = read_identity(&Layers::of(&workspace));
    let files = view.files.as_ref();
    let choice = files_choice(files);
    let credentials = if choice == FilesChoice::S3 && !uses_keys(files) {
        Credentials::Environment
    } else {
        Credentials::Keychain
    };
    StorageView {
        file: crate::workspace::abbreviate(&view.file),
        global_workspace: view.global_workspace,
        blocked: view.blocked,
        state: state_backend(view.state),
        state_origin: view.state_origin.map(origin),
        env_override: view.env_override,
        url: key(view.url.as_ref(), POSTGRES_URL_NAME),
        url_origin: view.url_origin.map(origin),
        max_connections: view.max_connections,
        max_connections_origin: view.max_connections_origin.map(origin),
        data_dir: view
            .data_dir
            .clone()
            .unwrap_or_else(|| crate::workspace::abbreviate(data_dir)),
        data_dir_origin: view.data_dir_origin.map(origin),
        files: choice,
        files_origin: files.map(|files| origin(files.origin)),
        endpoint: files.and_then(|files| files.endpoint.clone()),
        bucket: files.and_then(|files| files.bucket.clone()),
        region: files.and_then(|files| files.region.clone()),
        prefix: files.and_then(|files| files.prefix.clone()),
        credentials,
        access_key: key(files.map(|files| &files.access_key_id), ACCESS_KEY_NAME),
        secret_key: key(files.map(|files| &files.secret_access_key), SECRET_KEY_NAME),
        usage: usage(data_dir),
        problems: view.problems,
        identity,
        identity_origin,
        identity_defaults: identity_defaults(),
    }
}

pub fn usage(data_dir: &Path) -> StorageUsage {
    let usage = ops::usage(data_dir);
    StorageUsage {
        sessions: usage.sessions,
        session_bytes: usage.session_bytes,
        files: usage.files,
        file_bytes: usage.file_bytes,
        cache_bytes: usage.cache_bytes,
    }
}

fn trimmed(text: &Option<String>) -> Option<String> {
    text.as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn reference(entry: &KeyEntry, default: &str) -> String {
    match &entry.value {
        Some(value) if !entry.names.is_empty() => value.clone(),
        _ => format!("${{{default}}}"),
    }
}

fn files_edit(edit: &StorageEdit, current: Option<&FilesEntry>) -> Option<FilesEdit> {
    let backend = match edit.files {
        FilesChoice::Follow => return None,
        FilesChoice::File => FilesBackend::File,
        FilesChoice::Memory => FilesBackend::Memory,
        FilesChoice::S3 => FilesBackend::S3,
    };
    if backend != FilesBackend::S3 {
        return Some(FilesEdit {
            backend,
            endpoint: None,
            bucket: None,
            region: None,
            prefix: None,
            access_key_id: None,
            secret_access_key: None,
        });
    }
    let keys = edit.credentials == Credentials::Keychain;
    let empty = KeyEntry {
        value: None,
        names: Vec::new(),
        state: OpsKey::None,
    };
    let access = current.map_or(&empty, |files| &files.access_key_id);
    let secret = current.map_or(&empty, |files| &files.secret_access_key);
    Some(FilesEdit {
        backend,
        endpoint: trimmed(&edit.endpoint),
        bucket: trimmed(&edit.bucket),
        region: trimmed(&edit.region),
        prefix: trimmed(&edit.prefix),
        access_key_id: keys.then(|| reference(access, ACCESS_KEY_NAME)),
        secret_access_key: keys.then(|| reference(secret, SECRET_KEY_NAME)),
    })
}

fn same_files(edit: &FilesEdit, current: &FilesEntry) -> bool {
    edit.backend == current.backend
        && edit.endpoint == current.endpoint
        && edit.bucket == current.bucket
        && edit.region == current.region
        && edit.prefix == current.prefix
        && edit.access_key_id == current.access_key_id.value
        && edit.secret_access_key == current.secret_access_key.value
}

pub fn change(view: &ops::StorageView, edit: &StorageEdit, data_dir: &Path) -> ops::StorageEdit {
    let owned = |origin: Option<Origin>| origin == Some(Origin::Workspace);
    let state = storage_backend(edit.state);
    let state = (owned(view.state_origin) || state != view.state).then_some(state);
    let shown_dir = view
        .data_dir
        .clone()
        .unwrap_or_else(|| crate::workspace::abbreviate(data_dir));
    let data_dir = trimmed(&Some(edit.data_dir.clone()))
        .filter(|dir| owned(view.data_dir_origin) || *dir != shown_dir);
    let current = view.files.as_ref();
    let files = match (files_edit(edit, current), current) {
        (Some(files), Some(current))
            if current.origin == Origin::Global && same_files(&files, current) =>
        {
            None
        }
        (None, Some(current)) if current.origin == Origin::Global => Some(FilesEdit {
            backend: match state.unwrap_or(view.state) {
                StorageBackend::Memory => FilesBackend::Memory,
                StorageBackend::File | StorageBackend::Postgres => FilesBackend::File,
            },
            endpoint: None,
            bucket: None,
            region: None,
            prefix: None,
            access_key_id: None,
            secret_access_key: None,
        }),
        (files, _) => files,
    };
    let postgres = edit.state == StateBackend::Postgres;
    let url = (postgres && (state.is_some() || owned(view.url_origin))).then(|| match &view.url {
        Some(entry) => reference(entry, POSTGRES_URL_NAME),
        None => format!("${{{POSTGRES_URL_NAME}}}"),
    });
    let max_connections = (postgres
        && (owned(view.max_connections_origin) || edit.max_connections != view.max_connections))
        .then_some(edit.max_connections)
        .flatten();
    ops::StorageEdit {
        state,
        url,
        max_connections,
        data_dir,
        files,
    }
}

pub fn save(root: &Path, data_dir: &Path, edit: &StorageEdit) -> Result<()> {
    if edit.identity.incomplete_for(edit.state) {
        anyhow::bail!("Postgres needs a user and a tenant under Identity");
    }
    let workspace = Workspace::new(root);
    let view = ops::view(&workspace, &Secrets::system());
    ops::save(&workspace, &change(&view, edit, data_dir))?;
    let layers = Layers::of(&workspace);
    let (shown, _) = read_identity(&layers);
    write_identity(&layers.file, &identity_changes(&shown, &edit.identity))
}

pub async fn probe(root: &Path, edit: &StorageEdit) -> StorageProbe {
    let workspace = Workspace::new(root);
    let secrets = Secrets::system();
    let view = ops::view(&workspace, &secrets);
    let Some(files) = files_edit(edit, view.files.as_ref()) else {
        return StorageProbe {
            ok: true,
            millis: 0,
            error: None,
        };
    };
    let probe = ops::probe(&workspace, &secrets, &files).await;
    StorageProbe {
        ok: probe.ok,
        millis: probe.millis,
        error: probe.error,
    }
}

pub async fn probe_postgres(root: &Path) -> PostgresProbe {
    let workspace = Workspace::new(root);
    let secrets = Secrets::system();
    let view = ops::view(&workspace, &secrets);
    let Some(url) = view
        .url
        .as_ref()
        .and_then(|entry| entry.value.clone())
        .filter(|_| view.state == StorageBackend::Postgres)
    else {
        return PostgresProbe {
            ok: false,
            millis: 0,
            schema: None,
            error: Some("Save first, then set the URL".to_string()),
        };
    };
    let probe = ops::probe_postgres(&workspace, &secrets, &url).await;
    PostgresProbe {
        ok: probe.ok,
        millis: probe.millis,
        schema: probe.schema,
        error: probe.error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_entry(value: Option<&str>) -> KeyEntry {
        KeyEntry {
            value: value.map(str::to_string),
            names: value
                .map(|value| {
                    vec![value
                        .trim_start_matches("${")
                        .trim_end_matches('}')
                        .to_string()]
                })
                .unwrap_or_default(),
            state: OpsKey::Set,
        }
    }

    fn s3_entry(origin: Origin) -> FilesEntry {
        FilesEntry {
            backend: FilesBackend::S3,
            endpoint: Some("https://s3.example.test".into()),
            bucket: Some("dive-files".into()),
            region: None,
            prefix: None,
            access_key_id: key_entry(Some("${GARAGE_KEY}")),
            secret_access_key: key_entry(Some("${GARAGE_SECRET}")),
            origin,
        }
    }

    fn base() -> ops::StorageView {
        ops::StorageView {
            file: "/w/.dive/config.toml".into(),
            global_file: "/g/config.toml".into(),
            global_workspace: false,
            blocked: None,
            state: StorageBackend::File,
            state_origin: None,
            env_override: None,
            url: None,
            url_origin: None,
            max_connections: None,
            max_connections_origin: None,
            data_dir: None,
            data_dir_origin: None,
            files: None,
            problems: Vec::new(),
        }
    }

    fn edit_of(view: &ops::StorageView) -> StorageEdit {
        let dir = Path::new("/data");
        let ipc = StorageView {
            state: state_backend(view.state),
            data_dir: view
                .data_dir
                .clone()
                .unwrap_or_else(|| crate::workspace::abbreviate(dir)),
            files: files_choice(view.files.as_ref()),
            endpoint: view.files.as_ref().and_then(|f| f.endpoint.clone()),
            bucket: view.files.as_ref().and_then(|f| f.bucket.clone()),
            credentials: if uses_keys(view.files.as_ref()) || view.files.is_none() {
                Credentials::Keychain
            } else {
                Credentials::Environment
            },
            ..StorageView::default()
        };
        ipc.edit()
    }

    #[test]
    fn an_untouched_form_writes_nothing() {
        let mut view = base();
        view.files = Some(s3_entry(Origin::Global));
        let change = change(&view, &edit_of(&view), Path::new("/data"));
        assert_eq!(change.state, None);
        assert_eq!(change.data_dir, None);
        assert!(change.files.is_none());
    }

    #[test]
    fn a_changed_choice_lands_in_the_workspace_and_keeps_custom_key_names() {
        let mut view = base();
        view.files = Some(s3_entry(Origin::Global));
        let mut edit = edit_of(&view);
        edit.state = StateBackend::Memory;
        edit.prefix = Some(" acme ".into());
        let change = change(&view, &edit, Path::new("/data"));
        assert_eq!(change.state, Some(StorageBackend::Memory));
        let files = change.files.unwrap();
        assert_eq!(files.prefix.as_deref(), Some("acme"));
        assert_eq!(files.access_key_id.as_deref(), Some("${GARAGE_KEY}"));
        assert_eq!(files.secret_access_key.as_deref(), Some("${GARAGE_SECRET}"));
    }

    #[test]
    fn new_s3_storage_refers_to_the_default_keys_or_none_for_the_aws_environment() {
        let view = base();
        let mut edit = edit_of(&view);
        edit.files = FilesChoice::S3;
        edit.bucket = Some("b".into());
        let files = change(&view, &edit, Path::new("/data")).files.unwrap();
        assert_eq!(
            files.access_key_id.as_deref(),
            Some("${DIVE_S3_ACCESS_KEY_ID}")
        );
        edit.credentials = Credentials::Environment;
        let files = change(&view, &edit, Path::new("/data")).files.unwrap();
        assert_eq!(files.access_key_id, None);
        assert_eq!(files.secret_access_key, None);
    }

    #[test]
    fn following_conversations_overrides_global_files_but_clears_a_workspace_section() {
        let mut view = base();
        view.files = Some(s3_entry(Origin::Global));
        let mut edit = edit_of(&view);
        edit.files = FilesChoice::Follow;
        let files = change(&view, &edit, Path::new("/data")).files.unwrap();
        assert_eq!(files.backend, FilesBackend::File);
        view.files = Some(s3_entry(Origin::Workspace));
        assert!(change(&view, &edit, Path::new("/data")).files.is_none());
    }

    #[test]
    fn a_workspace_owned_value_is_kept_and_an_emptied_folder_is_removed() {
        let mut view = base();
        view.state_origin = Some(Origin::Workspace);
        view.data_dir = Some("~/elsewhere".into());
        view.data_dir_origin = Some(Origin::Workspace);
        let mut edit = edit_of(&view);
        let kept = change(&view, &edit, Path::new("/data"));
        assert_eq!(kept.state, Some(StorageBackend::File));
        assert_eq!(kept.data_dir.as_deref(), Some("~/elsewhere"));
        edit.data_dir = "  ".into();
        assert_eq!(change(&view, &edit, Path::new("/data")).data_dir, None);
    }

    #[test]
    fn choosing_postgres_writes_the_backend_and_the_default_url_reference() {
        let view = base();
        let mut edit = edit_of(&view);
        edit.state = StateBackend::Postgres;
        edit.files = FilesChoice::S3;
        edit.bucket = Some("b".into());
        let change = change(&view, &edit, Path::new("/data"));
        assert_eq!(change.state, Some(StorageBackend::Postgres));
        assert_eq!(change.url.as_deref(), Some("${DIVE_POSTGRES_URL}"));
    }

    #[test]
    fn an_inherited_postgres_url_is_left_to_its_layer_and_a_custom_name_is_kept() {
        let mut view = base();
        view.state = StorageBackend::Postgres;
        view.state_origin = Some(Origin::Global);
        view.url = Some(key_entry(Some("${TEAM_DB}")));
        view.url_origin = Some(Origin::Global);
        view.files = Some(s3_entry(Origin::Global));
        let edit = edit_of(&view);
        let change = change(&view, &edit, Path::new("/data"));
        assert_eq!(change.state, None);
        assert_eq!(change.url, None);
        view.state_origin = Some(Origin::Workspace);
        let change = super::change(&view, &edit, Path::new("/data"));
        assert_eq!(change.url.as_deref(), Some("${TEAM_DB}"));
    }

    #[test]
    fn the_pool_size_is_written_when_changed_and_left_to_its_layer_otherwise() {
        let mut view = base();
        view.state = StorageBackend::Postgres;
        view.state_origin = Some(Origin::Global);
        view.max_connections = Some(20);
        view.max_connections_origin = Some(Origin::Global);
        let mut edit = edit_of(&view);
        edit.max_connections = view.max_connections;
        assert_eq!(
            change(&view, &edit, Path::new("/data")).max_connections,
            None
        );
        edit.max_connections = Some(4);
        assert_eq!(
            change(&view, &edit, Path::new("/data")).max_connections,
            Some(4)
        );
        edit.state = StateBackend::File;
        assert_eq!(
            change(&view, &edit, Path::new("/data")).max_connections,
            None
        );
        view.max_connections_origin = Some(Origin::Workspace);
        let mut kept = edit_of(&view);
        kept.state = StateBackend::Postgres;
        kept.max_connections = Some(20);
        assert_eq!(
            change(&view, &kept, Path::new("/data")).max_connections,
            Some(20)
        );
    }

    #[test]
    fn leaving_postgres_drops_the_url_from_the_project() {
        let mut view = base();
        view.state = StorageBackend::Postgres;
        view.state_origin = Some(Origin::Workspace);
        view.url = Some(key_entry(Some("${DIVE_POSTGRES_URL}")));
        view.url_origin = Some(Origin::Workspace);
        let mut edit = edit_of(&view);
        edit.state = StateBackend::File;
        let change = change(&view, &edit, Path::new("/data"));
        assert_eq!(change.state, Some(StorageBackend::File));
        assert_eq!(change.url, None);
    }

    fn layers(dir: &Path) -> Layers {
        Layers {
            global: dir.join("global.toml"),
            file: dir.join("project.toml"),
            global_workspace: false,
            isolated: false,
            load_paths: Vec::new(),
        }
    }

    #[test]
    fn identity_reads_through_the_layers_and_writes_only_what_changed() {
        let dir = tempfile::tempdir().unwrap();
        let layers = layers(dir.path());
        std::fs::write(
            &layers.global,
            "version = 10\n[identity]\nuser = \"ada@example.com\"\ntenant = \"acme\"\n",
        )
        .unwrap();
        std::fs::write(&layers.file, "version = 10\n").unwrap();
        let (shown, origin) = read_identity(&layers);
        assert_eq!(shown.user.as_deref(), Some("ada@example.com"));
        assert_eq!(origin, Some(EntryOrigin::Global));
        let mut edit = shown.clone();
        edit.environment = Some(" staging ".into());
        let changes = identity_changes(&shown, &edit);
        assert_eq!(changes, vec![("environment", Some("staging".to_string()))]);
        write_identity(&layers.file, &changes).unwrap();
        let text = std::fs::read_to_string(&layers.file).unwrap();
        assert!(text.contains("environment = \"staging\""), "{text}");
        assert!(!text.contains("ada@example.com"), "{text}");
        let (read, origin) = read_identity(&layers);
        assert_eq!(read.environment.as_deref(), Some("staging"));
        assert_eq!(read.tenant.as_deref(), Some("acme"));
        assert_eq!(origin, Some(EntryOrigin::Workspace));
        write_identity(&layers.file, &[("environment", None)]).unwrap();
        assert!(!std::fs::read_to_string(&layers.file)
            .unwrap()
            .contains("[identity]"));
    }

    #[test]
    fn saving_postgres_without_a_user_or_tenant_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let edit = StorageEdit {
            state: StateBackend::Postgres,
            ..StorageEdit::default()
        };
        let error = save(dir.path(), dir.path(), &edit).unwrap_err();
        assert!(error.to_string().contains("user and a tenant"), "{error}");
    }

    #[test]
    fn desktop_runs_default_to_the_desktop_deployment_and_local_environment() {
        let defaults = identity_defaults();
        assert_eq!(defaults.deployment, "desktop");
        assert_eq!(defaults.environment, "local");
        assert_eq!(defaults.tenant, "local");
    }

    #[tokio::test]
    async fn testing_postgres_before_saving_it_asks_for_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let probe = probe_postgres(dir.path()).await;
        assert!(!probe.ok);
        assert_eq!(probe.error.as_deref(), Some("Save first, then set the URL"));
    }
}
