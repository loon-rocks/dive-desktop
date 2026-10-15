pub mod secrets;

use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ipc;
use crate::theme::CHOICES;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{ConfigInfo, Settings, ThemeChoice};
use secrets::{SecretsState, SecretsTab};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    General,
    Models,
    Secrets,
    Providers,
    Config,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::General,
        Tab::Models,
        Tab::Secrets,
        Tab::Providers,
        Tab::Config,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Models => "Models",
            Tab::Secrets => "Secrets",
            Tab::Providers => "Providers",
            Tab::Config => "Config layers",
        }
    }
}

pub fn missing_count(info: &ConfigInfo) -> usize {
    info.providers
        .iter()
        .map(|provider| provider.missing.len())
        .sum()
}

#[component]
pub fn SettingsPage(
    settings: RwSignal<Settings>,
    tab: RwSignal<Tab>,
    save: Callback<Settings>,
    secrets: SecretsState,
    open_tools: Callback<()>,
) -> impl IntoView {
    let info = RwSignal::new(ConfigInfo::default());
    secrets.reload();
    spawn_local(async move {
        if let Ok(loaded) = ipc::config_info().await {
            info.set(loaded);
        }
    });
    let missing = move |t: Tab| match t {
        Tab::Secrets => secrets::missing(&secrets.view.get()),
        Tab::Providers => missing_count(&info.get()),
        _ => 0,
    };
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
                                {move || (missing(t) > 0).then(|| view! {
                                    <span class="settings-tab-missing">{format!("{} missing", missing(t))}</span>
                                })}
                            </button>
                        }).collect_view()}
                    </div>
                    <button type="button" class="settings-tools-link" on:click=move |_| open_tools.run(())>"MCP servers live in Tools"</button>
                </div>
            </header>
            <div class="settings-body">
                {move || match tab.get() {
                    Tab::General => view! { <General settings save /> }.into_any(),
                    Tab::Models => view! { <Models info /> }.into_any(),
                    Tab::Secrets => view! { <SecretsTab state=secrets /> }.into_any(),
                    Tab::Providers => view! { <Providers info /> }.into_any(),
                    Tab::Config => view! { <Layers info /> }.into_any(),
                }}
            </div>
        </section>
    }
}

#[component]
fn General(settings: RwSignal<Settings>, save: Callback<Settings>) -> impl IntoView {
    let choose = move |choice: ThemeChoice| {
        let mut next = settings.get_untracked();
        next.theme = choice;
        save.run(next);
    };
    view! {
        <fieldset class="theme-picker">
            <legend>"Theme"</legend>
            <div class="segmented" role="radiogroup" aria-label="Theme">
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
            <p class="hint">"System follows your Mac's appearance. Dark uses the Dimmed palette."</p>
        </fieldset>
    }
}

#[component]
fn Models(info: RwSignal<ConfigInfo>) -> impl IntoView {
    view! {
        <table class="table">
            <thead><tr><th>"Role"</th><th>"Provider"</th><th>"Model"</th><th>"Fallbacks"</th></tr></thead>
            <tbody>
                {move || info.get().roles.into_iter().map(|role| view! {
                    <tr title=role.description.clone().unwrap_or_default()>
                        <td><code>{role.role.clone()}</code></td>
                        <td>{role.provider.clone()}</td>
                        <td><code>{role.model.clone()}</code></td>
                        <td class="muted">{if role.fallbacks.is_empty() { "—".to_string() } else { role.fallbacks.join(", ") }}</td>
                    </tr>
                }).collect_view()}
            </tbody>
        </table>
        <p class="hint">"Edit roles in "<code>"config.toml"</code>" under "<code>"[models]"</code>". Roles without an entry fall back to "<code>"default"</code>"."</p>
    }
}

#[component]
fn Providers(info: RwSignal<ConfigInfo>) -> impl IntoView {
    view! {
        <div class="cards">
            {move || info.get().providers.into_iter().map(|provider| view! {
                <div class="setting-card">
                    <div class="setting-card-head">
                        <b>{provider.name.clone()}</b>
                        <span class="muted">{provider.kind.clone()}</span>
                        <span class="ds-spacer"></span>
                        {if provider.missing.is_empty() {
                            view! { <StatusLabel status=Status::Ready text="configured" /> }.into_any()
                        } else {
                            view! { <StatusLabel status=Status::Missing text=format!("{} not set", provider.missing.join(", ")) /> }.into_any()
                        }}
                    </div>
                    {provider.base_url.clone().map(|url| view! { <code class="muted">{url}</code> })}
                </div>
            }).collect_view()}
        </div>
    }
}

#[component]
fn Layers(info: RwSignal<ConfigInfo>) -> impl IntoView {
    view! {
        <table class="table">
            <thead><tr><th>"Layer"</th><th>"Status"</th></tr></thead>
            <tbody>
                {move || info.get().layers.into_iter().map(|layer| view! {
                    <tr>
                        <td><code>{layer.path.clone()}</code></td>
                        <td>{match (layer.exists, layer.version) {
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
        <p class="hint">"Project layer over global, the same files the CLI reads. Data directory: "<code>{move || info.get().data_dir}</code></p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::ProviderInfo;

    #[test]
    fn missing_secrets_are_counted_across_providers() {
        let provider = |missing: &[&str]| ProviderInfo {
            name: "p".to_string(),
            kind: "anthropic".to_string(),
            base_url: None,
            missing: missing.iter().map(|m| m.to_string()).collect(),
        };
        let info = ConfigInfo {
            providers: vec![provider(&["A"]), provider(&[]), provider(&["B", "C"])],
            ..Default::default()
        };
        assert_eq!(missing_count(&info), 3);
        assert_eq!(Tab::ALL[0], Tab::General);
    }
}
