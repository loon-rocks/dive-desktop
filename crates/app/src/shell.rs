use crate::config_watch::{self, Signature};
use crate::workspace::{self, Loaded, Remembered};
use dive_runtime::runtime::{Host, Runtime, RuntimeOptions};
use loon_dive_ipc::{WorkspaceState, WorkspaceStatus};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct Shell {
    data_dir: PathBuf,
    default_root: PathBuf,
    inner: Mutex<Inner>,
}

struct Inner {
    root: PathBuf,
    runtime: Option<Arc<Runtime>>,
    status: WorkspaceStatus,
    remembered: Remembered,
    seen: Signature,
}

impl Shell {
    pub fn new(data_dir: PathBuf, default_root: PathBuf) -> Self {
        let remembered = Remembered::load(&data_dir);
        let root = remembered.initial_root(&default_root);
        Self {
            data_dir,
            default_root,
            inner: Mutex::new(Inner {
                root,
                runtime: None,
                status: WorkspaceStatus::Ready,
                remembered,
                seen: Signature::new(),
            }),
        }
    }

    pub async fn start(&self) -> WorkspaceState {
        let root = self.inner.lock().await.root.clone();
        self.open(Some(root)).await
    }

    pub async fn open(&self, root: Option<PathBuf>) -> WorkspaceState {
        let root = root.unwrap_or_else(|| self.default_root.clone());
        let mut inner = self.inner.lock().await;
        self.load(&mut inner, root).await
    }

    pub async fn reload(&self, root: &Path) -> Option<WorkspaceState> {
        let mut inner = self.inner.lock().await;
        if inner.root != root {
            return None;
        }
        Some(self.load(&mut inner, root.to_path_buf()).await)
    }

    pub async fn watched(&self) -> (PathBuf, Vec<PathBuf>, Signature) {
        let inner = self.inner.lock().await;
        (
            inner.root.clone(),
            self.watched_dirs(&inner.root, inner.runtime.as_deref()),
            inner.seen.clone(),
        )
    }

    fn config_dirs(&self, root: &Path) -> Vec<PathBuf> {
        vec![
            self.default_root.clone(),
            dive_config::legacy::project_dir(root),
        ]
    }

    fn watched_dirs(&self, root: &Path, runtime: Option<&Runtime>) -> Vec<PathBuf> {
        let mut dirs = self.config_dirs(root);
        if let Some(runtime) = runtime {
            let configured = config_watch::configured_dirs(&runtime.config, root, &dirs);
            dirs.extend(configured);
        }
        dirs
    }

    async fn load(&self, inner: &mut Inner, root: PathBuf) -> WorkspaceState {
        if let Some(previous) = inner.runtime.take() {
            previous.shutdown().await;
        }
        if root == self.default_root {
            let _ = std::fs::create_dir_all(&root);
        }
        if root.is_dir() {
            let _ = std::env::set_current_dir(&root);
            inner.remembered.opened(&root, &self.default_root);
            let _ = inner.remembered.save(&self.data_dir);
        }
        let base = self.config_dirs(&root);
        let seen = config_watch::signature(&base);
        let (runtime, status) = match workspace::load(
            &root,
            RuntimeOptions {
                host: Host::Desktop,
                ..RuntimeOptions::default()
            },
        ) {
            Loaded::Ready(runtime) => (Some(Arc::<Runtime>::from(runtime)), WorkspaceStatus::Ready),
            Loaded::Failed(problems) => (None, WorkspaceStatus::Failed { problems }),
        };
        let configured = runtime.as_deref().map_or_else(Vec::new, |runtime| {
            config_watch::configured_dirs(&runtime.config, &root, &base)
        });
        inner.seen = config_watch::merged(seen, config_watch::signature(&configured));
        crate::events::record("workspace", workspace_fields(&root, &status));
        inner.root = root;
        inner.runtime = runtime;
        inner.status = status;
        self.describe(inner)
    }

    pub async fn runtime(&self) -> Option<Arc<Runtime>> {
        self.inner.lock().await.runtime.clone()
    }

    pub async fn shutdown(&self) {
        let runtime = self.inner.lock().await.runtime.take();
        if let Some(runtime) = runtime {
            runtime.shutdown().await;
        }
    }

    pub async fn root(&self) -> PathBuf {
        self.inner.lock().await.root.clone()
    }

    pub async fn state(&self) -> WorkspaceState {
        let inner = self.inner.lock().await;
        self.describe(&inner)
    }

    fn describe(&self, inner: &Inner) -> WorkspaceState {
        workspace::state(
            &inner.root,
            &self.default_root,
            inner.status.clone(),
            &inner.remembered,
        )
    }
}

fn workspace_fields(root: &std::path::Path, status: &WorkspaceStatus) -> serde_json::Value {
    let root = crate::scrub::home(&root.display().to_string());
    match status {
        WorkspaceStatus::Ready => serde_json::json!({ "root": root, "status": "ready" }),
        WorkspaceStatus::Failed { problems } => serde_json::json!({
            "root": root,
            "status": "failed",
            "problems": problems.iter().map(|problem| crate::scrub::error(problem)).collect::<Vec<_>>(),
        }),
    }
}
