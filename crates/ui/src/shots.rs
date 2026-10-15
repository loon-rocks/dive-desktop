use crate::agents::AgentsState;
use crate::chats::ChatState;
use crate::ipc;
use crate::packs::PacksState;
use crate::plans::PlansState;
use crate::section::Section;
use crate::settings::Tab;
use crate::shell::palette::Palette;
use crate::tools::{Selection, ToolsState};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{Settings, Shot, ShotSection, ShotTab, ShotTheme, ThemeChoice, WorkspaceState};
use wasm_bindgen::JsCast;

#[derive(Clone, Copy)]
pub struct Targets {
    pub current: RwSignal<Section>,
    pub workspace: RwSignal<Option<WorkspaceState>>,
    pub settings: RwSignal<Settings>,
    pub settings_tab: RwSignal<Tab>,
    pub palette: Palette,
    pub chats: ChatState,
    pub agents: AgentsState,
    pub plans: PlansState,
    pub tools: ToolsState,
    pub packs: PacksState,
}

pub fn section(section: ShotSection) -> Section {
    match section {
        ShotSection::Chats => Section::Chats,
        ShotSection::Agents => Section::Agents,
        ShotSection::Plans => Section::Plans,
        ShotSection::Tools => Section::Tools,
        ShotSection::Packs => Section::Packs,
        ShotSection::Settings => Section::Settings,
        ShotSection::DesignSystem => Section::DesignSystem,
    }
}

pub fn tab(tab: ShotTab) -> Tab {
    match tab {
        ShotTab::General => Tab::General,
        ShotTab::Models => Tab::Models,
        ShotTab::Secrets => Tab::Secrets,
        ShotTab::Providers => Tab::Providers,
        ShotTab::Config => Tab::Config,
    }
}

pub fn staged(shot: &Shot, theme: ShotTheme) -> Settings {
    Settings {
        theme: match theme {
            ShotTheme::Light => ThemeChoice::Light,
            ShotTheme::Dark => ThemeChoice::Dark,
        },
        left_pane: shot.left_pane.unwrap_or(true),
        right_pane: shot.right_pane.unwrap_or(true),
    }
}

fn select(targets: Targets, shot: &Shot) {
    let select = shot.select.clone();
    match shot.section {
        ShotSection::Chats => match select {
            Some(id) => targets.chats.open(id),
            None => targets.chats.new_chat(),
        },
        ShotSection::Agents => targets.agents.selected.set(select),
        ShotSection::Plans => match select {
            Some(id) => targets.plans.open(id),
            None => targets.plans.selected.set(None),
        },
        ShotSection::Tools => targets.tools.selected.set(
            shot.server
                .clone()
                .map(Selection::Server)
                .or(select.map(Selection::Tool)),
        ),
        ShotSection::Packs => match (shot.available.clone(), select) {
            (Some(name), _) => targets.packs.select_available(name),
            (None, Some(name)) => targets.packs.select_installed(name),
            (None, None) => targets.packs.selected.set(None),
        },
        ShotSection::Settings => {
            targets
                .settings_tab
                .set(shot.tab.map(tab).unwrap_or(Tab::General));
        }
        ShotSection::DesignSystem => {}
    }
}

async fn sleep(ms: u32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms as i32);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

fn scroller() -> Option<web_sys::HtmlElement> {
    let found = document().query_selector_all(".main *").ok()?;
    (0..found.length())
        .filter_map(|index| found.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|element| {
            let scrolls = window()
                .get_computed_style(element)
                .ok()
                .flatten()
                .and_then(|style| style.get_property_value("overflow-y").ok())
                .is_some_and(|overflow| overflow == "auto" || overflow == "scroll");
            scrolls && element.scroll_height() > element.client_height() + 1
        })
}

async fn next_frame() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().request_animation_frame(&resolve);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

pub fn run(targets: Targets) {
    spawn_local(async move {
        let Ok(Some(script)) = ipc::shot_script().await else {
            return;
        };
        if let Some(root) = script.workspace.clone() {
            match ipc::open_workspace(Some(root)).await {
                Ok(state) => targets.workspace.set(Some(state)),
                Err(problem) => {
                    ipc::shot_done(vec![format!("opening the workspace: {problem}")]).await;
                    return;
                }
            }
        }
        sleep(script.start_ms).await;
        let mut failures = Vec::new();
        for shot in &script.shots {
            select(targets, shot);
            for frame in script.frames(shot) {
                if let Err(problem) =
                    ipc::shot_prepare(frame.width, frame.height, frame.theme).await
                {
                    failures.push(format!("{}: {problem}", frame.file(0)));
                    continue;
                }
                targets.palette.open.set(shot.palette);
                targets.settings.set(staged(shot, frame.theme));
                targets.current.set(section(shot.section));
                sleep(frame.settle_ms).await;
                let scroll = scroller();
                for page in 0..frame.pages {
                    if let Some(element) = &scroll {
                        element.set_scroll_top(page as i32 * element.client_height());
                        if page > 0 {
                            sleep(150).await;
                        }
                    }
                    next_frame().await;
                    next_frame().await;
                    let file = frame.file(page);
                    if let Err(problem) = ipc::shot_capture(&file).await {
                        failures.push(format!("{file}: {problem}"));
                    }
                }
                if let Some(element) = &scroll {
                    element.set_scroll_top(0);
                }
            }
        }
        targets.palette.open.set(false);
        ipc::shot_done(failures).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(json: &str) -> Shot {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn staging_sets_the_theme_and_shows_both_panes_unless_told_otherwise() {
        let plain = staged(&shot(r#"{"name":"a","section":"chats"}"#), ShotTheme::Dark);
        assert_eq!(plain.theme, ThemeChoice::Dark);
        assert!(plain.left_pane && plain.right_pane);
        let narrow = staged(
            &shot(r#"{"name":"a","section":"chats","right_pane":false}"#),
            ShotTheme::Light,
        );
        assert_eq!(narrow.theme, ThemeChoice::Light);
        assert!(narrow.left_pane && !narrow.right_pane);
    }

    #[test]
    fn every_shot_section_and_tab_maps_to_the_app() {
        assert_eq!(section(ShotSection::DesignSystem), Section::DesignSystem);
        assert_eq!(section(ShotSection::Packs), Section::Packs);
        assert_eq!(tab(ShotTab::Config), Tab::Config);
        assert_eq!(tab(ShotTab::Secrets), Tab::Secrets);
    }
}
