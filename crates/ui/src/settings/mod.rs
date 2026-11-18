pub mod models;
pub mod secrets;
pub mod storage;
pub mod themes;

use crate::ipc;
use crate::theme::{ThemesState, CHOICES};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{ConfigInfo, Settings, ThemeChoice, ThemeMode};
use models::{ModelsState, ModelsTab};
use secrets::{SecretsState, SecretsTab};
use storage::{StorageState, StorageTab};
use themes::ThemePicker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    General,
    Models,
    Secrets,
    Storage,
    Config,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::General,
        Tab::Models,
        Tab::Secrets,
        Tab::Storage,
        Tab::Config,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Models => "Providers & Models",
            Tab::Secrets => "Secrets",
            Tab::Storage => "Storage",
            Tab::Config => "Config layers",
        }
    }
}

#[component]
pub fn SettingsPage(
    settings: RwSignal<Settings>,
    tab: RwSignal<Tab>,
    save: Callback<Settings>,
    secrets: SecretsState,
    models: ModelsState,
    themes: ThemesState,
    open_tools: Callback<()>,
) -> impl IntoView {
    let info = RwSignal::new(ConfigInfo::default());
    secrets.reload();
    models.reload();
    let storage = StorageState::new();
    storage.reload();
    spawn_local(async move {
        if let Ok(loaded) = ipc::config_info().await {
            info.set(loaded);
        }
    });
    let missing = move |t: Tab| match t {
        Tab::Secrets => secrets::missing(&secrets.view.get()),
        Tab::Models => models.view.get().missing_keys(),
        Tab::Storage => storage.view.get().missing_keys(),
        _ => 0,
    };
    let setup =
        move |t: Tab| t == Tab::Models && models.loaded.get() && models.view.get().is_empty();
    view! {
        <section class="settings-page" aria-label="Settings">
            <header class="settings-head">
                <div class="settings-title-row">
                    <h1>"Settings"</h1>
                    <Show when=move || tab.get() == Tab::Secrets>
                        <button type="button" class="ds-button secondary settings-head-button" on:click=move |_| secrets.add()>"Add secret"</button>
                    </Show>
                </div>
                <div class="settings-tabs-row">
                    <div class="settings-tabs" role="tablist" aria-label="Settings">
                        {Tab::ALL.into_iter().map(|t| view! {
                            <button
                                type="button"
                                role="tab"
                                class="settings-tab"
                                aria-selected=move || (tab.get() == t).to_string()
                                on:click=move |_| tab.set(t)
                            >
                                {t.label()}
                                {move || if setup(t) {
                                    Some(view! { <span class="settings-tab-setup">"Setup needed"</span> }.into_any())
                                } else {
                                    (missing(t) > 0).then(|| view! {
                                        <span class="settings-tab-missing">{format!("{} missing", missing(t))}</span>
                                    }.into_any())
                                }}
                            </button>
                        }).collect_view()}
                    </div>
                    <button type="button" class="settings-tools-link" on:click=move |_| open_tools.run(())>"MCP servers live in Tools"</button>
                </div>
            </header>
            <div class="settings-body">
                {move || match tab.get() {
                    Tab::General => view! { <General settings save themes /> }.into_any(),
                    Tab::Models => view! { <ModelsTab state=models /> }.into_any(),
                    Tab::Secrets => view! { <SecretsTab state=secrets /> }.into_any(),
                    Tab::Storage => view! { <StorageTab state=storage secrets /> }.into_any(),
                    Tab::Config => view! { <Layers info /> }.into_any(),
                }}
            </div>
        </section>
    }
}

#[component]
fn General(
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
    themes: ThemesState,
) -> impl IntoView {
    let choose = move |choice: ThemeChoice| {
        let mut next = settings.get_untracked();
        next.theme = choice;
        save.run(next);
    };
    view! {
        <div class="appearance">
            <fieldset class="theme-picker">
                <legend>"Appearance"</legend>
                <div class="segmented" role="radiogroup" aria-label="Appearance">
                    {CHOICES
                        .into_iter()
                        .map(|(choice, label)| view! {
                            <button
                                type="button"
                                role="radio"
                                aria-checked=move || (settings.get().theme == choice).to_string()
                                on:click=move |_| choose(choice)
                            >
                                {label}
                            </button>
                        })
                        .collect_view()}
                </div>
                <p class="hint">"System follows your Mac, switching between your light and dark themes."</p>
            </fieldset>
            <ThemePicker mode=ThemeMode::Light settings save themes />
            <ThemePicker mode=ThemeMode::Dark settings save themes />
        </div>
    }
}

#[component]
fn Layers(info: RwSignal<ConfigInfo>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let toggle = move |isolate: bool| {
        spawn_local(async move {
            match ipc::set_project_isolated(isolate).await {
                Ok(loaded) => {
                    error.set(None);
                    info.set(loaded);
                }
                Err(message) => error.set(Some(message)),
            }
        });
    };
    view! {
        {move || info.get().isolated.map(|isolated| view! {
            <label class="isolate-toggle">
                <input type="checkbox" prop:checked=isolated on:change=move |event| toggle(event_target_checked(&event)) />
                <span class="isolate-text">
                    <span>"Isolate this project"</span>
                    <span class="hint">"Read only this project's .dive/config.toml. Everything in ~/.config/dive is ignored, including its agents, tools, plans and packs."</span>
                </span>
            </label>
        })}
        {move || error.get().map(|message| view! { <p class="isolate-error">{message}</p> })}
        <table class="table">
            <thead><tr><th>"Layer"</th><th>"Status"</th></tr></thead>
            <tbody>
                {move || info.get().layers.into_iter().map(|layer| view! {
                    <tr>
                        <td><code>{layer.path.clone()}</code></td>
                        <td>{match (layer.exists, layer.version) {
                            _ if layer.ignored => "ignored, project is isolated".to_string(),
                            (false, _) => "not present".to_string(),
                            (true, Some(version)) => format!("version {version}"),
                            (true, None) => "present".to_string(),
                        }}</td>
                    </tr>
                }).collect_view()}
            </tbody>
        </table>
        {move || {
            let notices = info.get().notices;
            (!notices.is_empty()).then(|| view! {
                <ul class="note-list">{notices.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}</ul>
            })
        }}
        <p class="hint">
            {move || if info.get().isolated == Some(true) { "Project layer only, the same file the CLI reads. Data directory: " } else { "Project layer over global, the same files the CLI reads. Data directory: " }}
            <code>{move || info.get().data_dir}</code>
        </p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_and_models_share_one_tab() {
        assert_eq!(Tab::ALL[0], Tab::General);
        assert_eq!(Tab::Models.label(), "Providers & Models");
        assert_eq!(Tab::ALL.len(), 5);
        assert_eq!(Tab::ALL[3], Tab::Storage);
    }
}
