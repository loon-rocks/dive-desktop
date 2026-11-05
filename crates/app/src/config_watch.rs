use crate::bridge::runs::Runs;
use crate::shell::Shell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tauri::{Emitter, Manager};

pub const CHANGED: &str = "config-changed";
const POLL: Duration = Duration::from_secs(1);
const CONFIG_EXTENSIONS: [&str; 4] = ["yaml", "yml", "toml", "lock"];
const SKIPPED_DIRS: [&str; 3] = [".git", "target", "node_modules"];

pub type Signature = Vec<(PathBuf, Option<SystemTime>, u64)>;

pub fn signature(dirs: &[PathBuf]) -> Signature {
    let mut entries = Vec::new();
    for dir in dirs {
        collect(dir, &mut entries);
    }
    entries.sort();
    entries
}

pub fn configured_dirs(
    config: &dive_config::Config,
    root: &Path,
    watched: &[PathBuf],
) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = config
        .plans
        .paths
        .iter()
        .chain(&config.tools.paths)
        .map(|path| root.join(dive_config::expand_tilde(path)))
        .filter(|dir| !watched.iter().any(|base| dir.starts_with(base)))
        .collect();
    dirs.sort();
    dirs.dedup();
    dirs
}

pub fn merged(mut left: Signature, right: Signature) -> Signature {
    left.extend(right);
    left.sort();
    left
}

fn collect(dir: &Path, entries: &mut Signature) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let skipped = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| SKIPPED_DIRS.contains(&name));
            if !skipped {
                collect(&path, entries);
            }
        } else if is_config(&path) {
            let meta = std::fs::metadata(&path).ok();
            entries.push((
                path,
                meta.as_ref().and_then(|m| m.modified().ok()),
                meta.map_or(0, |m| m.len()),
            ));
        }
    }
}

fn is_config(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| CONFIG_EXTENSIONS.contains(&ext))
}

pub fn watch(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut pending: Option<Signature> = None;
        loop {
            tokio::time::sleep(POLL).await;
            let shell = app.state::<Shell>();
            let (root, dirs, seen) = shell.watched().await;
            let now = tauri::async_runtime::spawn_blocking(move || signature(&dirs))
                .await
                .unwrap_or_default();
            if now == seen {
                pending = None;
                continue;
            }
            if pending.as_ref() != Some(&now) {
                pending = Some(now);
                continue;
            }
            if !app.state::<Arc<Runs>>().is_idle() {
                continue;
            }
            pending = None;
            if let Some(state) = shell.reload(&root).await {
                let _ = app.emit(CHANGED, &state);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn editing_a_config_file_changes_the_signature() {
        let dir = tempfile::tempdir().unwrap();
        let agent = dir.path().join("agents/chat.yaml");
        write(&agent, "name: chat\n");
        let before = signature(&[dir.path().to_path_buf()]);
        write(&agent, "name: chat\nmodel: fast\n");
        assert_ne!(before, signature(&[dir.path().to_path_buf()]));
    }

    #[test]
    fn files_that_are_not_config_and_skipped_folders_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("config.toml"), "");
        let before = signature(&[dir.path().to_path_buf()]);
        write(&dir.path().join("state.db"), "rows");
        write(&dir.path().join("packs/web/README.md"), "# web");
        write(&dir.path().join("packs/web/target/out.toml"), "");
        write(&dir.path().join(".git/config.yaml"), "");
        assert_eq!(before, signature(&[dir.path().to_path_buf()]));
    }

    #[test]
    fn a_configured_plan_folder_outside_the_dive_folders_is_watched() {
        let mut config = dive_config::Config::default();
        config.plans.paths = vec![PathBuf::from("/srv/plans")];
        config.tools.paths = Vec::new();
        let dirs = configured_dirs(&config, Path::new("/work/site"), &[]);
        assert_eq!(dirs, [PathBuf::from("/srv/plans")]);
    }

    #[test]
    fn a_configured_folder_inside_a_watched_folder_is_not_watched_twice() {
        let mut config = dive_config::Config::default();
        config.plans.paths = vec![PathBuf::from("./.dive/plans")];
        config.tools.paths = Vec::new();
        let dirs = configured_dirs(
            &config,
            Path::new("/work/site"),
            &[PathBuf::from("/work/site/./.dive")],
        );
        assert!(dirs.is_empty());
    }

    #[test]
    fn a_relative_configured_folder_resolves_against_the_workspace_root() {
        let mut config = dive_config::Config::default();
        config.plans.paths = Vec::new();
        config.tools.paths = vec![PathBuf::from("shared/tools")];
        let dirs = configured_dirs(&config, Path::new("/work/site"), &[]);
        assert_eq!(dirs, [PathBuf::from("/work/site/shared/tools")]);
    }

    #[test]
    fn merging_the_signatures_of_two_folder_sets_matches_one_signature_over_both() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a/config.toml"), "");
        write(&dir.path().join("b/plans/p.yaml"), "");
        let base = vec![dir.path().join("a"), dir.path().join("a")];
        let extra = vec![dir.path().join("b")];
        let both: Vec<PathBuf> = base.iter().chain(&extra).cloned().collect();
        assert_eq!(
            merged(signature(&base), signature(&extra)),
            signature(&both)
        );
    }

    #[test]
    fn a_missing_folder_has_an_empty_signature() {
        let dir = tempfile::tempdir().unwrap();
        assert!(signature(&[dir.path().join(".dive")]).is_empty());
    }
}
