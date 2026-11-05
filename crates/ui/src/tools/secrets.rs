use crate::settings::secrets::{badges, SecretsState};
use leptos::prelude::*;
use loon_dive_ipc::{SecretScope, SecretsView, ToolInfo, ToolSecret};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub badges: Vec<(&'static str, String)>,
    pub value: Option<String>,
    pub missing: bool,
    pub set: bool,
}

pub fn row(secret: &ToolSecret, view: &SecretsView) -> Row {
    let item = view.secrets.iter().find(|item| item.name == secret.name);
    let in_use = item.and_then(|item| item.in_use);
    if let (Some(item), Some(layer)) = (item, in_use) {
        return Row {
            badges: badges(item)
                .into_iter()
                .map(|badge| (badge.tone, badge.text))
                .collect(),
            value: item.value(layer).cloned(),
            missing: false,
            set: true,
        };
    }
    if secret.default.is_some() {
        return Row {
            badges: vec![("neutral", "Default".to_string())],
            value: None,
            missing: false,
            set: false,
        };
    }
    let unreadable = item.is_some_and(|item| item.read_error.is_some());
    Row {
        badges: vec![(
            "missing",
            if unreadable { "Can't read" } else { "Missing" }.to_string(),
        )],
        value: None,
        missing: true,
        set: false,
    }
}

pub fn missing(tool: &ToolInfo, view: &SecretsView) -> Vec<String> {
    if view.root.is_empty() {
        return Vec::new();
    }
    tool.secrets
        .iter()
        .filter(|secret| row(secret, view).missing)
        .map(|secret| secret.name.clone())
        .collect()
}

pub fn ask(secrets: SecretsState, tool: &str, name: String) {
    let why = format!("{tool} reads {name} from its environment.");
    secrets.set(name, Some(why), false, SecretScope::Project);
}

#[component]
pub fn MissingCallout(tool: String, names: Vec<String>, secrets: SecretsState) -> impl IntoView {
    let first = names.first().cloned().unwrap_or_default();
    let listed = names.join(", ");
    let label = format!("Set {first}");
    view! {
        <div class="secret-callout" role="status">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="4" y="10" width="16" height="11" rx="2" />
                <path d="M8 10V7a4 4 0 0 1 8 0v3" />
            </svg>
            <span class="secret-callout-text">
                "This tool can't run until "<span class="mono">{listed}</span>
                {if names.len() == 1 { " is set." } else { " are set." }}
                " Agents and plans that call it get an error until then."
            </span>
            <button type="button" class="ds-button primary" on:click=move |_| ask(secrets, &tool, first.clone())>{label}</button>
        </div>
    }
}

#[component]
pub fn SecretRows(
    tool: ToolInfo,
    secrets: SecretsState,
    open_secret: Callback<String>,
) -> impl IntoView {
    let name = tool.name.clone();
    view! {
        <section class="overview-section">
            <h2 class="page-section">"Secrets"</h2>
            <div class="tool-secrets">
                {move || {
                    let view = secrets.view.get();
                    tool.secrets.iter().map(|secret| {
                        let state = row(secret, &view);
                        let target = secret.name.clone();
                        let tool_name = name.clone();
                        let detail = match (&state.value, &secret.default) {
                            (Some(value), _) => format!(" \u{b7} {value}"),
                            (None, Some(default)) if !state.set => format!(" \u{b7} falls back to {default}"),
                            _ if state.missing => " \u{b7} required, no default".to_string(),
                            _ => String::new(),
                        };
                        let action = if state.missing {
                            view! { <button type="button" class="ds-button primary small" on:click=move |_| ask(secrets, &tool_name, target.clone())>"Set"</button> }.into_any()
                        } else if state.set {
                            view! { <button type="button" class="link-button" on:click=move |_| open_secret.run(target.clone())>"Manage"</button> }.into_any()
                        } else {
                            view! { <button type="button" class="link-button" on:click=move |_| ask(secrets, &tool_name, target.clone())>"Override"</button> }.into_any()
                        };
                        view! {
                            <div class="tool-secret">
                                <div class="tool-secret-main">
                                    <div class="tool-secret-name">
                                        <span class="mono">{secret.name.clone()}</span>
                                        {state.badges.into_iter().map(|(tone, text)| view! { <span class=format!("secret-badge {tone}")>{text}</span> }).collect_view()}
                                    </div>
                                    <span class="tool-secret-meta"><span class="mono">{secret.field.clone()}</span>{detail}</span>
                                </div>
                                {action}
                            </div>
                        }
                    }).collect_view()
                }}
            </div>
            <p class="hint">"Resolved at run time from the environment, then this project, then shared. Values never go into the tool file."</p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::{SecretItem, SecretLayer, SecretState};

    fn secret(name: &str, default: Option<&str>) -> ToolSecret {
        ToolSecret {
            name: name.into(),
            field: format!("env.{name}"),
            default: default.map(str::to_string),
            description: None,
        }
    }

    fn item(name: &str, in_use: Option<SecretLayer>) -> SecretItem {
        SecretItem {
            name: name.into(),
            state: if in_use.is_some() {
                SecretState::Store
            } else {
                SecretState::Missing
            },
            used_by: Vec::new(),
            in_use,
            read_error: None,
            env_value: None,
            project_value: None,
            shared_value: in_use.map(|_| "****9f2c".into()),
            description: None,
        }
    }

    fn listing(items: Vec<SecretItem>) -> SecretsView {
        SecretsView {
            secrets: items,
            root: "~/.config/dive".into(),
            ..SecretsView::default()
        }
    }

    #[test]
    fn a_required_secret_nobody_set_is_missing_and_a_default_never_is() {
        let view = listing(vec![item("KEY", None), item("URL", None)]);
        let tool = ToolInfo {
            scope: Default::default(),
            secrets: vec![secret("KEY", None), secret("URL", Some("http://x"))],
            ..crate::tools::page::sample_tool()
        };
        assert_eq!(missing(&tool, &view), vec!["KEY".to_string()]);
        assert_eq!(
            row(&tool.secrets[1], &view).badges,
            vec![("neutral", "Default".to_string())]
        );
    }

    #[test]
    fn a_stored_secret_shows_its_layer_and_masked_value() {
        let view = listing(vec![item("KEY", Some(SecretLayer::Shared))]);
        let state = row(&secret("KEY", None), &view);
        assert!(state.set && !state.missing);
        assert_eq!(state.value.as_deref(), Some("****9f2c"));
        assert_eq!(state.badges[0], ("store", "Shared".to_string()));
    }

    #[test]
    fn nothing_counts_as_missing_before_the_secrets_listing_loads() {
        let tool = ToolInfo {
            scope: Default::default(),
            secrets: vec![secret("KEY", None)],
            ..crate::tools::page::sample_tool()
        };
        assert!(missing(&tool, &SecretsView::default()).is_empty());
    }
}
