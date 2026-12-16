use crate::models::{EntryOrigin, KeyState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateBackend {
    #[default]
    File,
    Memory,
    Postgres,
}

impl StateBackend {
    pub const CHOICES: [StateBackend; 3] = [
        StateBackend::File,
        StateBackend::Memory,
        StateBackend::Postgres,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StateBackend::File => "On disk",
            StateBackend::Memory => "In memory",
            StateBackend::Postgres => "Postgres",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilesChoice {
    #[default]
    Follow,
    File,
    Memory,
    S3,
}

impl FilesChoice {
    pub fn allowed_with(self, state: StateBackend) -> bool {
        state != StateBackend::Postgres || matches!(self, FilesChoice::Memory | FilesChoice::S3)
    }

    pub const CHOICES: [FilesChoice; 4] = [
        FilesChoice::Follow,
        FilesChoice::File,
        FilesChoice::Memory,
        FilesChoice::S3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilesChoice::Follow => "With conversations",
            FilesChoice::File => "On disk",
            FilesChoice::Memory => "In memory",
            FilesChoice::S3 => "S3 bucket",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Credentials {
    #[default]
    Keychain,
    Environment,
}

impl Credentials {
    pub const CHOICES: [Credentials; 2] = [Credentials::Keychain, Credentials::Environment];

    pub fn label(self) -> &'static str {
        match self {
            Credentials::Keychain => "Keychain",
            Credentials::Environment => "AWS environment",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageKey {
    pub name: Option<String>,
    pub state: Option<KeyState>,
}

pub const DEFAULT_MAX_CONNECTIONS: u32 = 10;

pub fn parse_connections(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|count| *count >= 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageIdentity {
    pub user: Option<String>,
    pub tenant: Option<String>,
    pub deployment: Option<String>,
    pub environment: Option<String>,
}

impl StorageIdentity {
    pub fn incomplete_for(&self, state: StateBackend) -> bool {
        let blank = |value: &Option<String>| value.as_deref().is_none_or(|v| v.trim().is_empty());
        state == StateBackend::Postgres && (blank(&self.user) || blank(&self.tenant))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageUsage {
    pub sessions: u64,
    pub session_bytes: u64,
    pub files: u64,
    pub file_bytes: u64,
    pub cache_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageView {
    pub file: String,
    pub global_workspace: bool,
    pub blocked: Option<String>,
    pub state: StateBackend,
    pub state_origin: Option<EntryOrigin>,
    pub env_override: Option<String>,
    pub url: StorageKey,
    pub url_origin: Option<EntryOrigin>,
    pub max_connections: Option<u32>,
    pub max_connections_origin: Option<EntryOrigin>,
    pub data_dir: String,
    pub data_dir_origin: Option<EntryOrigin>,
    pub files: FilesChoice,
    pub files_origin: Option<EntryOrigin>,
    pub endpoint: Option<String>,
    pub bucket: Option<String>,
    pub region: Option<String>,
    pub prefix: Option<String>,
    pub credentials: Credentials,
    pub access_key: StorageKey,
    pub secret_key: StorageKey,
    pub usage: StorageUsage,
    pub problems: Vec<String>,
    pub identity: StorageIdentity,
    pub identity_origin: Option<EntryOrigin>,
    pub identity_defaults: crate::RunIdentity,
}

impl StorageView {
    pub fn missing_keys(&self) -> usize {
        let url = usize::from(self.url_missing());
        if self.files != FilesChoice::S3 || self.credentials != Credentials::Keychain {
            return url;
        }
        url + [&self.access_key, &self.secret_key]
            .into_iter()
            .filter(|key| key.state == Some(KeyState::Missing))
            .count()
    }

    pub fn url_missing(&self) -> bool {
        self.state == StateBackend::Postgres && self.url.state == Some(KeyState::Missing)
    }

    pub fn edit(&self) -> StorageEdit {
        StorageEdit {
            state: self.state,
            max_connections: self.max_connections,
            data_dir: self.data_dir.clone(),
            files: self.files,
            endpoint: self.endpoint.clone(),
            bucket: self.bucket.clone(),
            region: self.region.clone(),
            prefix: self.prefix.clone(),
            credentials: self.credentials,
            identity: self.identity.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageEdit {
    pub state: StateBackend,
    pub max_connections: Option<u32>,
    pub data_dir: String,
    pub files: FilesChoice,
    pub endpoint: Option<String>,
    pub bucket: Option<String>,
    pub region: Option<String>,
    pub prefix: Option<String>,
    pub credentials: Credentials,
    pub identity: StorageIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PostgresProbe {
    pub ok: bool,
    pub millis: u64,
    pub schema: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StorageProbe {
    pub ok: bool,
    pub millis: u64,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s3(credentials: Credentials) -> StorageView {
        StorageView {
            files: FilesChoice::S3,
            credentials,
            access_key: StorageKey {
                name: Some("DIVE_S3_ACCESS_KEY_ID".into()),
                state: Some(KeyState::Set),
            },
            secret_key: StorageKey {
                name: Some("DIVE_S3_SECRET_ACCESS_KEY".into()),
                state: Some(KeyState::Missing),
            },
            ..StorageView::default()
        }
    }

    #[test]
    fn only_keychain_s3_keys_count_as_missing() {
        assert_eq!(s3(Credentials::Keychain).missing_keys(), 1);
        assert_eq!(s3(Credentials::Environment).missing_keys(), 0);
        let local = StorageView {
            files: FilesChoice::File,
            ..s3(Credentials::Keychain)
        };
        assert_eq!(local.missing_keys(), 0);
    }

    #[test]
    fn an_unset_postgres_url_counts_as_missing_only_while_postgres_is_saved() {
        let url = StorageKey {
            name: Some("DIVE_POSTGRES_URL".into()),
            state: Some(KeyState::Missing),
        };
        let postgres = StorageView {
            state: StateBackend::Postgres,
            url: url.clone(),
            ..StorageView::default()
        };
        assert_eq!(postgres.missing_keys(), 1);
        let local = StorageView {
            url,
            ..StorageView::default()
        };
        assert_eq!(local.missing_keys(), 0);
    }

    #[test]
    fn connections_are_a_whole_number_of_at_least_one_or_the_default() {
        assert_eq!(parse_connections(" 4 "), Some(4));
        assert_eq!(parse_connections(""), None);
        assert_eq!(parse_connections("0"), None);
        assert_eq!(parse_connections("-2"), None);
        assert_eq!(parse_connections("2.5"), None);
    }

    #[test]
    fn postgres_needs_a_user_and_a_tenant() {
        let named = StorageIdentity {
            user: Some("ada@example.com".into()),
            tenant: Some("acme".into()),
            ..StorageIdentity::default()
        };
        assert!(!named.incomplete_for(StateBackend::Postgres));
        let unnamed = StorageIdentity {
            tenant: Some("  ".into()),
            ..named
        };
        assert!(unnamed.incomplete_for(StateBackend::Postgres));
        assert!(!unnamed.incomplete_for(StateBackend::File));
    }

    #[test]
    fn postgres_keeps_files_in_s3_or_memory_only() {
        let allowed: Vec<FilesChoice> = FilesChoice::CHOICES
            .into_iter()
            .filter(|choice| choice.allowed_with(StateBackend::Postgres))
            .collect();
        assert_eq!(allowed, vec![FilesChoice::Memory, FilesChoice::S3]);
        assert!(FilesChoice::CHOICES
            .into_iter()
            .all(|choice| choice.allowed_with(StateBackend::File)));
    }

    #[test]
    fn a_view_round_trips_and_starts_an_unchanged_edit() {
        let view = s3(Credentials::Keychain);
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""files":"s3""#), "{text}");
        assert_eq!(serde_json::from_str::<StorageView>(&text).unwrap(), view);
        assert_eq!(view.edit().files, FilesChoice::S3);
    }
}
