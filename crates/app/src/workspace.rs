use dive_runtime::runtime::{Runtime, RuntimeOptions, Workspace};
use loon_dive_ipc::{RecentWorkspace, WorkspaceState, WorkspaceStatus};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const RECENT_LIMIT: usize = 10;
const STATE_FILE: &str = "workspaces.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remembered {
    pub last: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
}

impl Remembered {
    pub fn load(data_dir: &Path) -> Self {
        std::fs::read_to_string(data_dir.join(STATE_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let path = data_dir.join(STATE_FILE);
        let staged = path.with_extension("json.tmp");
        std::fs::write(&staged, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(staged, path)
    }

    pub fn opened(&mut self, root: &Path, default_root: &Path) {
        self.last = Some(root.to_path_buf());
        if root == default_root {
            return;
        }
        self.recent.retain(|path| path != root);
        self.recent.insert(0, root.to_path_buf());
        self.recent.truncate(RECENT_LIMIT);
    }

    pub fn initial_root(&self, default_root: &Path) -> PathBuf {
        self.last
            .as_ref()
            .filter(|path| path.is_dir())
            .cloned()
            .unwrap_or_else(|| default_root.to_path_buf())
    }
}

pub fn default_root() -> PathBuf {
    dive_config::expand_tilde(&dive_config::global_config_path())
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub enum Loaded {
    Ready(Box<Runtime>),
    Failed(Vec<String>),
}

pub fn load(root: &Path, options: RuntimeOptions) -> Loaded {
    if !root.is_dir() {
        return Loaded::Failed(vec![format!("{} is not a folder", root.display())]);
    }
    let workspace = Workspace::new(root);
    let opened = (|| -> anyhow::Result<Runtime> {
        let mut runtime = Runtime::open(&workspace, options.clone())?;
        if !workspace.is_global() {
            let had_id = dive_config::project_id(&workspace.layers()).is_some();
            dive_config::ensure_project_id(&workspace.project_dir().join("config.toml"))?;
            if !had_id {
                runtime = Runtime::open(&workspace, options)?;
            }
        }
        Ok(runtime
            .in_project(workspace.project())
            .signing_in_for(&workspace))
    })();
    match opened {
        Ok(runtime) => Loaded::Ready(Box::new(runtime)),
        Err(error) => Loaded::Failed(vec![format!("{error:#}")]),
    }
}

pub fn describe(root: &Path, default_root: &Path) -> RecentWorkspace {
    let name = if root == default_root {
        "Global".to_string()
    } else {
        root.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string())
    };
    RecentWorkspace {
        root: root.display().to_string(),
        name,
        display: abbreviate(root),
    }
}

pub fn abbreviate(path: &Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(&home).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

pub fn state(
    root: &Path,
    default_root: &Path,
    status: WorkspaceStatus,
    remembered: &Remembered,
) -> WorkspaceState {
    WorkspaceState {
        current: describe(root, default_root),
        is_default: root == default_root,
        status,
        recent: remembered
            .recent
            .iter()
            .filter(|path| path.as_path() != root)
            .map(|path| describe(path, default_root))
            .collect(),
    }
}

pub fn create(root: &Path) -> anyhow::Result<()> {
    if root.is_file() {
        anyhow::bail!("{} is a file, not a folder", root.display());
    }
    std::fs::create_dir_all(root)
        .map_err(|error| anyhow::anyhow!("creating {}: {error}", root.display()))?;
    let dir = dive_config::legacy::project_dir(root);
    let config = dir.join("config.toml");
    if config.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)
        .map_err(|error| anyhow::anyhow!("creating {}: {error}", dir.display()))?;
    std::fs::write(
        &config,
        format!(
            "{} = {}\n",
            dive_config::FORMAT_KEY,
            dive_config::CONFIG_FORMAT
        ),
    )
    .map_err(|error| anyhow::anyhow!("writing {}: {error}", config.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_gets_a_folder_and_a_starter_config_and_keeps_an_existing_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("research");
        create(&root).unwrap();
        let config = root.join(".dive").join("config.toml");
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            format!("version = {}\n", dive_config::CONFIG_FORMAT)
        );
        std::fs::write(&config, "version = 5\n").unwrap();
        create(&root).unwrap();
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "version = 5\n");
        let file = dir.path().join("note.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(create(&file).is_err());
    }

    #[test]
    fn opening_moves_a_project_to_the_front_and_caps_the_list() {
        let default = PathBuf::from("/home/me/.config/dive");
        let mut remembered = Remembered::default();
        for n in 0..12 {
            remembered.opened(&PathBuf::from(format!("/p/{n}")), &default);
        }
        remembered.opened(&PathBuf::from("/p/5"), &default);
        assert_eq!(remembered.recent.len(), RECENT_LIMIT);
        assert_eq!(remembered.recent[0], PathBuf::from("/p/5"));
        assert_eq!(remembered.recent[1], PathBuf::from("/p/11"));
        assert_eq!(
            remembered
                .recent
                .iter()
                .filter(|p| p.as_path() == Path::new("/p/5"))
                .count(),
            1
        );
        assert!(!remembered.recent.contains(&PathBuf::from("/p/0")));
    }

    #[test]
    fn the_default_workspace_is_remembered_as_last_but_never_listed_as_recent() {
        let default = PathBuf::from("/home/me/.config/dive");
        let mut remembered = Remembered::default();
        remembered.opened(&PathBuf::from("/p/site"), &default);
        remembered.opened(&default, &default);
        assert_eq!(remembered.last.as_deref(), Some(default.as_path()));
        assert_eq!(remembered.recent, vec![PathBuf::from("/p/site")]);
    }

    #[test]
    fn first_launch_and_a_vanished_last_folder_open_the_default() {
        let default = PathBuf::from("/home/me/.config/dive");
        assert_eq!(Remembered::default().initial_root(&default), default);
        let gone = Remembered {
            last: Some(PathBuf::from("/definitely/not/here")),
            recent: Vec::new(),
        };
        assert_eq!(gone.initial_root(&default), default);
        let dir = tempfile::tempdir().unwrap();
        let present = Remembered {
            last: Some(dir.path().to_path_buf()),
            recent: Vec::new(),
        };
        assert_eq!(present.initial_root(&default), dir.path());
    }

    #[test]
    fn remembered_workspaces_survive_a_relaunch() {
        let data = tempfile::tempdir().unwrap();
        assert_eq!(Remembered::load(data.path()), Remembered::default());
        let mut remembered = Remembered::default();
        remembered.opened(&PathBuf::from("/p/site"), &PathBuf::from("/d"));
        remembered.save(data.path()).unwrap();
        assert_eq!(Remembered::load(data.path()), remembered);
    }

    #[test]
    fn a_broken_project_config_fails_with_the_config_check_text() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(".dive")).unwrap();
        std::fs::write(
            root.path().join(".dive/config.toml"),
            "version = 4\ndata_dir = \"/tmp\"\n",
        )
        .unwrap();
        let expected = match dive_runtime::runtime::load_config(&Workspace::new(root.path())) {
            Err(error) => format!("{error:#}"),
            Ok(_) => panic!("the config should not load"),
        };
        match load(root.path(), RuntimeOptions::default()) {
            Loaded::Failed(problems) => assert_eq!(problems, vec![expected]),
            Loaded::Ready(_) => panic!("the workspace should fail to open"),
        }
    }

    fn id_of(root: &Path) -> Option<String> {
        dive_runtime::secrets::project_id(&Workspace::new(root))
    }

    #[test]
    fn loading_a_project_gives_it_an_id_and_keeps_it() {
        let root = tempfile::tempdir().unwrap();
        create(root.path()).unwrap();
        assert_eq!(id_of(root.path()), None);
        let Loaded::Ready(runtime) = load(root.path(), RuntimeOptions::default()) else {
            panic!("the project should open");
        };
        let id = id_of(root.path()).expect("loading should create the id");
        assert_eq!(
            runtime.project(),
            Workspace::new(root.path()).project().as_deref()
        );
        assert!(matches!(
            load(root.path(), RuntimeOptions::default()),
            Loaded::Ready(_)
        ));
        assert_eq!(id_of(root.path()), Some(id));
    }

    #[test]
    fn a_plain_folder_becomes_a_project_when_loaded() {
        let root = tempfile::tempdir().unwrap();
        let Loaded::Ready(runtime) = load(root.path(), RuntimeOptions::default()) else {
            panic!("the folder should open");
        };
        assert!(id_of(root.path()).is_some());
        assert!(runtime.project().is_some());
    }

    #[test]
    fn a_project_that_cannot_store_its_id_fails_on_load() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        create(root.path()).unwrap();
        let dir = root.path().join(".dive");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let loaded = load(root.path(), RuntimeOptions::default());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(loaded, Loaded::Failed(_)));
    }

    #[test]
    fn a_read_only_project_that_has_an_id_still_opens() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        create(root.path()).unwrap();
        assert!(matches!(
            load(root.path(), RuntimeOptions::default()),
            Loaded::Ready(_)
        ));
        let dir = root.path().join(".dive");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let loaded = load(root.path(), RuntimeOptions::default());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(loaded, Loaded::Ready(_)));
    }

    #[test]
    fn a_broken_config_is_not_written_to() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(".dive")).unwrap();
        let broken = "version = 4\ndata_dir = \"/tmp\"\n";
        std::fs::write(root.path().join(".dive/config.toml"), broken).unwrap();
        assert!(matches!(
            load(root.path(), RuntimeOptions::default()),
            Loaded::Failed(_)
        ));
        assert_eq!(
            std::fs::read_to_string(root.path().join(".dive/config.toml")).unwrap(),
            broken
        );
    }

    #[test]
    fn a_missing_folder_fails_without_touching_the_runtime() {
        match load(Path::new("/definitely/not/here"), RuntimeOptions::default()) {
            Loaded::Failed(problems) => assert!(problems[0].ends_with("is not a folder")),
            Loaded::Ready(_) => panic!("a missing folder cannot open"),
        }
    }

    #[test]
    fn the_default_workspace_is_named_global_and_paths_abbreviate_home() {
        let default = default_root();
        let described = describe(&default, &default);
        assert_eq!(described.name, "Global");
        assert!(
            matches!(
                described.display.as_str(),
                "~/.config/dive" | "~/.config/graph"
            ),
            "{}",
            described.display
        );
        let site = describe(Path::new("/work/site"), &default);
        assert_eq!(site.name, "site");
        assert_eq!(site.display, "/work/site");
    }

    #[test]
    fn the_state_lists_recents_without_the_open_workspace() {
        let default = PathBuf::from("/d");
        let mut remembered = Remembered::default();
        remembered.opened(&PathBuf::from("/p/a"), &default);
        remembered.opened(&PathBuf::from("/p/b"), &default);
        let state = state(
            Path::new("/p/b"),
            &default,
            WorkspaceStatus::Ready,
            &remembered,
        );
        assert!(!state.is_default);
        assert_eq!(
            state
                .recent
                .iter()
                .map(|r| r.root.as_str())
                .collect::<Vec<_>>(),
            vec!["/p/a"]
        );
    }
}
