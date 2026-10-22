use loon_dive_ipc::{Settings, ThemeChoice};
use std::path::Path;

const SETTINGS_FILE: &str = "settings.json";

pub fn load(data_dir: &Path) -> Settings {
    std::fs::read_to_string(data_dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(data_dir: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join(SETTINGS_FILE);
    let staged = path.with_extension("json.tmp");
    std::fs::write(&staged, serde_json::to_string_pretty(settings)?)?;
    std::fs::rename(staged, path)
}

pub fn window_theme(choice: ThemeChoice) -> Option<tauri::Theme> {
    match choice {
        ThemeChoice::System => None,
        ThemeChoice::Light => Some(tauri::Theme::Light),
        ThemeChoice::Dark => Some(tauri::Theme::Dark),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_when_absent_and_survive_a_relaunch() {
        let data = tempfile::tempdir().unwrap();
        assert_eq!(load(data.path()), Settings::default());
        let settings = Settings {
            theme: ThemeChoice::Dark,
            light_theme: "chalk".into(),
            dark_theme: "dusk".into(),
            left_pane: false,
            right_pane: false,
            right_width: 480,
            onboarding: loon_dive_ipc::Onboarding {
                step: 2,
                finished: false,
            },
            installed_web_pack: true,
        };
        save(data.path(), &settings).unwrap();
        assert_eq!(load(data.path()), settings);
    }

    #[test]
    fn system_leaves_the_window_theme_to_the_os() {
        assert_eq!(window_theme(ThemeChoice::System), None);
        assert_eq!(window_theme(ThemeChoice::Dark), Some(tauri::Theme::Dark));
    }
}
