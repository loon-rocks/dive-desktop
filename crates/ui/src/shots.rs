use crate::agents::AgentsState;
use crate::chats::ChatState;
use crate::ipc;
use crate::packs::PacksState;
use crate::plans::PlansState;
use crate::section::Section;
use crate::settings::secrets::SecretsState;
use crate::settings::Tab;
use crate::shell::palette::Palette;
use crate::timing::{next_frame, sleep};

const REQUEST_EVENT: &str = "shots-request";
use crate::tools::{Selection, ToolsState};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    Onboarding, SecretScope, Settings, Shot, ShotScript, ShotSection, ShotTab, ShotTheme,
    ThemeChoice, WorkspaceState, DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME,
};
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
    pub secrets: SecretsState,
    pub models: crate::settings::models::ModelsState,
    pub removing: crate::remove::Removing,
    pub groups: Option<crate::chats::turn::OpenGroups>,
    pub themes: crate::theme::ThemesState,
}

pub fn section_of(section: ShotSection) -> Section {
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
        ShotTab::Providers => Tab::Models,
        ShotTab::Storage => Tab::Storage,
        ShotTab::Config => Tab::Config,
    }
}

pub fn staged(base: &Settings, shot: &Shot, theme: Option<ShotTheme>) -> Settings {
    Settings {
        theme: match theme {
            Some(ShotTheme::Light) => ThemeChoice::Light,
            Some(ShotTheme::Dark) => ThemeChoice::Dark,
            None => base.theme,
        },
        light_theme: match theme {
            Some(_) => shot
                .light_theme
                .clone()
                .unwrap_or_else(|| DEFAULT_LIGHT_THEME.to_string()),
            None => base.light_theme.clone(),
        },
        dark_theme: match theme {
            Some(_) => shot
                .dark_theme
                .clone()
                .unwrap_or_else(|| DEFAULT_DARK_THEME.to_string()),
            None => base.dark_theme.clone(),
        },
        left_pane: shot.left_pane.unwrap_or(base.left_pane),
        right_pane: shot.right_pane.unwrap_or(base.right_pane),
        right_width: base.right_width,
        installed_web_pack: base.installed_web_pack,
        onboarding: match shot.onboarding {
            Some(step) => Onboarding {
                step,
                finished: false,
            },
            None => Onboarding {
                step: 0,
                finished: true,
            },
        },
    }
}

fn select(targets: Targets, shot: &Shot, section: ShotSection) {
    let select = shot.select.clone();
    if let Some(groups) = targets.groups {
        let expand = shot.expand;
        groups.0.update(|set| {
            if expand {
                set.insert(crate::chats::turn::EXPAND_ALL.to_string());
            } else {
                set.remove(crate::chats::turn::EXPAND_ALL);
            }
        });
    }
    targets.removing.open.set(false);
    if let (Some("delete"), Some(name)) = (shot.step.as_deref(), select.clone()) {
        let kind = match section {
            ShotSection::Agents => Some(loon_dive_ipc::DraftKind::Agent),
            ShotSection::Plans => Some(loon_dive_ipc::DraftKind::Plan),
            ShotSection::Tools => Some(loon_dive_ipc::DraftKind::Tool),
            _ => None,
        };
        if let Some(kind) = kind {
            targets.removing.ask(kind, name);
        }
    }
    if shot.draft.as_deref() == Some("edit-start") {
        targets.chats.begin_edit(loon_dive_ipc::DraftStart::edit(
            vec![loon_dive_ipc::EditItem {
                kind: loon_dive_ipc::DraftKind::Tool,
                name: "git_diff".into(),
            }],
            None,
        ));
        return;
    }
    if shot
        .draft
        .as_deref()
        .is_some_and(|name| crate::chats::shared_fixtures::stage(targets.chats, name))
    {
        return;
    }
    if let Some((staged, attachments)) = shot
        .draft
        .as_deref()
        .and_then(crate::chats::edit_fixtures::stage)
    {
        targets.chats.draft.set(String::new());
        targets.chats.sending.set(false);
        targets.chats.show_staged(staged, attachments);
        if matches!(
            shot.draft.as_deref(),
            Some("improve-turn-start") | Some("improve-call-start")
        ) {
            targets.chats.sending.set(true);
        }
        let pane = targets.chats.pane;
        let chosen = pane.get_untracked();
        spawn_local(async move {
            next_frame().await;
            next_frame().await;
            pane.set(chosen);
        });
        if shot.draft.as_deref() == Some("improve-turn-saved") {
            targets
                .chats
                .saved
                .set(Some(crate::chats::edit_fixtures::improve_saved()));
        }
        if shot.right_pane == Some(true) {
            targets.chats.pane_open.set(true);
        }
        return;
    }
    if shot.draft.as_deref() == Some("start") {
        targets.chats.new_chat();
        targets
            .chats
            .agent
            .set(crate::chats::start::BUILDER.to_string());
        let draft = targets.chats.draft;
        draft.set(String::new());
        spawn_local(async move {
            next_frame().await;
            next_frame().await;
            draft.set(crate::chats::fixtures::REQUEST.to_string());
        });
        return;
    }
    if let Some((network, view)) = shot
        .draft
        .as_deref()
        .and_then(crate::chats::fixtures::stage)
    {
        targets.chats.draft.set(String::new());
        targets.chats.sending.set(false);
        let busy = matches!(
            shot.draft.as_deref(),
            Some("validate") | Some("working") | Some("network-tested")
        );
        targets.chats.show(network, view, busy);
        if shot.draft.as_deref() == Some("working") {
            targets.chats.sending.set(true);
        }
        if let Some(live) = shot.draft.as_deref().and_then(crate::chats::fixtures::live) {
            targets.chats.live.set(Some(live));
        }
        if matches!(
            shot.draft.as_deref(),
            Some("saved") | Some("saved-untested")
        ) {
            let text = if shot.draft.as_deref() == Some("saved") {
                crate::chats::fixtures::SAVED
            } else {
                crate::chats::fixtures::SAVED_UNTESTED
            };
            targets.chats.view.update(|view| {
                if let Some(view) = view {
                    view.attachments = vec![loon_dive_ipc::AttachmentView::Network(
                        loon_dive_ipc::NetworkAttachmentView {
                            state: loon_dive_ipc::AttachmentState::Saved,
                            saved: Some(text.to_string()),
                            network: loon_dive_ipc::DraftNetwork::default(),
                            item: None,
                        },
                    )];
                }
            });
        }
        if let Some(node) = shot.select.clone() {
            targets.chats.node.set(Some(node));
        }
        if shot.right_pane == Some(true) {
            targets.chats.pane_open.set(true);
        }
        return;
    }
    match section {
        ShotSection::Chats => {
            match select {
                Some(id) => targets.chats.open(id),
                None => targets.chats.new_chat(),
            }
            if shot.right_pane == Some(true) {
                targets.chats.pane_open.set(true);
            }
            if let Some(call) = shot.call.clone() {
                spawn_local(open_call(call));
            }
        }
        ShotSection::Agents => {
            targets.agents.selected.set(select);
            if let Some(shown) = shot.show_plans {
                targets.agents.show_plans.set(shown);
            }
            targets.agents.tab.set(match shot.step.as_deref() {
                Some("yaml") => crate::agents::AgentTab::Yaml,
                Some("network") => crate::agents::AgentTab::Network,
                _ if shot.show_plans.is_some() => crate::agents::AgentTab::Network,
                _ => crate::agents::AgentTab::Overview,
            });
        }
        ShotSection::Plans => {
            match select {
                Some(id) => targets.plans.open(id),
                None => targets.plans.selected.set(None),
            }
            let (step, expand) = match shot.step.as_deref().map(|s| s.split_once('>')) {
                Some(Some((step, fields))) => (
                    Some(step.to_string()),
                    fields.split(',').map(str::to_string).collect(),
                ),
                _ => (shot.step.clone(), Vec::new()),
            };
            let plans = targets.plans;
            plans.run.open.set(step.as_deref() == Some("run"));
            match step.as_deref() {
                None | Some("overview") | Some("run") | Some("delete") => {
                    plans.tab.set(crate::plans::PlanTab::Overview);
                    plans.step.set(None);
                }
                Some("yaml") => {
                    plans.tab.set(crate::plans::PlanTab::Yaml);
                    plans.step.set(None);
                }
                Some(_) => {
                    plans.tab.set(crate::plans::PlanTab::Yaml);
                    plans.step.set(step);
                }
            }
            plans.expand.set(expand);
        }
        ShotSection::Tools => {
            let selection = if shot.add_server {
                Some(Selection::AddServer)
            } else {
                shot.server
                    .clone()
                    .map(Selection::Server)
                    .or(select.map(Selection::Tool))
            };
            match selection {
                Some(selection) => targets.tools.select(selection),
                None => targets.tools.selected.set(None),
            }
            if let (true, Some(server)) = (shot.connect, shot.server.clone()) {
                if !targets
                    .tools
                    .connections
                    .get_untracked()
                    .contains_key(&server)
                {
                    targets.tools.connect(server);
                }
            }
            if shot.step.as_deref() == Some("yaml") {
                targets.tools.tab.set(crate::tools::ToolTab::Yaml);
            }
        }
        ShotSection::Packs => match (shot.available.clone(), select) {
            (Some(source), _) if source.contains('/') => targets.packs.look(source, |_| {}),
            (Some(name), _) => targets.packs.select_available(name),
            (None, Some(name)) => targets.packs.select_installed(name),
            (None, None) => targets.packs.pick.set(None),
        },
        ShotSection::Settings => {
            targets
                .settings_tab
                .set(shot.tab.map(tab).unwrap_or(Tab::General));
            use crate::settings::models::Selection;
            let picked = select.as_deref().and_then(|name| {
                if let Some(model) = name.strip_prefix("price:") {
                    return Some(Selection::Price(model.to_string()));
                }
                if let Some(role) = name.strip_prefix("role:") {
                    return Some(Selection::Role(role.to_string()));
                }
                if let Some(kind) = name.strip_prefix("new-provider:") {
                    return serde_json::from_value(serde_json::Value::String(kind.to_string()))
                        .ok()
                        .map(Selection::NewProvider);
                }
                if let Some(provider) = name.strip_prefix("provider:") {
                    return Some(Selection::Provider(provider.to_string()));
                }
                (name == "new-role").then_some(Selection::NewRole(None))
            });
            let theme = select
                .as_deref()
                .and_then(|name| name.strip_prefix("theme:"))
                .and_then(|id| {
                    targets
                        .themes
                        .list
                        .get_untracked()
                        .into_iter()
                        .find(|t| t.id == id)
                });
            targets.themes.draft.set(theme.clone());
            match picked {
                Some(selection) => targets.models.selected.set(selection),
                None if theme.is_some() => {}
                None if select.is_some() => targets.secrets.selected.set(select),
                None => {}
            }
        }
        ShotSection::DesignSystem => {}
    }
    match (shot.ask.clone(), shot.select.clone()) {
        (Some(name), Some(pack)) if section == ShotSection::Packs => {
            let why = crate::settings::secrets::why(&name, &pack);
            targets
                .secrets
                .set(name, Some(why), false, SecretScope::Project);
        }
        (Some(name), _) => {
            let scope = targets.secrets.default_scope();
            targets.secrets.set(name, None, false, scope)
        }
        (None, _) => targets.secrets.ask.set(None),
    }
}

async fn open_call(target: String) {
    let mut path = target.split('>').map(str::to_string);
    let name = path.next().unwrap_or_default();
    let keys: Vec<String> = path.collect();
    click_call(&name).await;
    for key in keys {
        open_key(&key).await;
    }
}

async fn open_key(key: &str) {
    for _ in 0..40 {
        let found = document()
            .query_selector_all(".call-detail .output-key[aria-expanded=\"false\"]")
            .ok()
            .and_then(|keys| {
                (0..keys.length())
                    .filter_map(|index| keys.item(index))
                    .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
                    .find(|button| {
                        button
                            .query_selector(".output-name")
                            .ok()
                            .flatten()
                            .and_then(|name| name.text_content())
                            .is_some_and(|text| text == key)
                    })
            });
        if let Some(button) = found {
            button.click();
            return;
        }
        sleep(100).await;
    }
}

async fn click_call(name: &str) {
    for _ in 0..40 {
        let rows = document().query_selector_all(".call-row").ok();
        let button = rows.and_then(|rows| {
            (0..rows.length())
                .filter_map(|index| rows.item(index))
                .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
                .filter(|row| {
                    row.query_selector(".call-name")
                        .ok()
                        .flatten()
                        .and_then(|label| label.text_content())
                        .is_some_and(|text| text.contains(name))
                })
                .find_map(|row| row.query_selector(".call-open").ok().flatten())
                .and_then(|button| button.dyn_into::<web_sys::HtmlElement>().ok())
        });
        if let Some(button) = button {
            button.click();
            return;
        }
        sleep(100).await;
    }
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

pub fn run(targets: Targets) {
    spawn_local(async move {
        if let Ok(Some(script)) = ipc::shot_script().await {
            play(targets, script, false).await;
            return;
        }
        ipc::listen(REQUEST_EVENT, move |script: ShotScript| {
            spawn_local(play(targets, script, true));
        })
        .await;
    });
}

async fn play(targets: Targets, script: ShotScript, live: bool) {
    let saved = targets.settings.get_untracked();
    let saved_section = targets.current.get_untracked();
    let base = if live {
        saved.clone()
    } else {
        Settings::default()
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
        if let Some(section) = shot.section {
            select(targets, shot, section);
        }
        for frame in script.frames(shot) {
            if let Err(problem) = ipc::shot_prepare(frame.width, frame.height, frame.theme).await {
                failures.push(format!("{}: {problem}", frame.file(0)));
                continue;
            }
            targets.palette.open.set(shot.palette);
            targets.settings.set(staged(&base, shot, frame.theme));
            if let Some(section) = shot.section {
                targets.current.set(section_of(section));
            }
            sleep(frame.settle_ms).await;
            let scroll = if frame.pages > 1 { scroller() } else { None };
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
    if live {
        targets.current.set(saved_section);
        targets.settings.set(saved.clone());
        let _ = ipc::update_settings(&saved).await;
    }
    ipc::shot_done(failures).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(json: &str) -> Shot {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn staging_overrides_only_what_the_shot_names() {
        let base = Settings {
            theme: ThemeChoice::System,
            light_theme: "nord-light".into(),
            dark_theme: "nord".into(),
            left_pane: false,
            right_pane: true,
            right_width: 360,
            onboarding: Onboarding::default(),
            installed_web_pack: false,
        };
        let plain = staged(
            &base,
            &shot(r#"{"name":"a","section":"chats"}"#),
            Some(ShotTheme::Dark),
        );
        assert_eq!(plain.theme, ThemeChoice::Dark);
        assert_eq!(
            (plain.light_theme.as_str(), plain.dark_theme.as_str()),
            ("github-light", "github-dark-dimmed")
        );
        assert!(!plain.left_pane && plain.right_pane);
        let narrow = staged(
            &base,
            &shot(r#"{"name":"a","left_pane":true,"right_pane":false}"#),
            None,
        );
        assert_eq!(narrow.theme, ThemeChoice::System);
        assert_eq!(narrow.dark_theme, "nord");
        assert!(narrow.left_pane && !narrow.right_pane);
        assert!(narrow.onboarding.finished);
        let tour = staged(&base, &shot(r#"{"name":"a","onboarding":5}"#), None);
        assert_eq!(
            tour.onboarding,
            Onboarding {
                step: 5,
                finished: false
            }
        );
    }

    #[test]
    fn every_shot_section_and_tab_maps_to_the_app() {
        assert_eq!(section_of(ShotSection::DesignSystem), Section::DesignSystem);
        assert_eq!(section_of(ShotSection::Packs), Section::Packs);
        assert_eq!(tab(ShotTab::Config), Tab::Config);
        assert_eq!(tab(ShotTab::Secrets), Tab::Secrets);
    }
}
