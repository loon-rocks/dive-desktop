use crate::ds::button::{Button, Variant};
use crate::ds::state::Status;
use crate::ds::status::StatusLabel;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{SecretItem, SecretState, SecretsView};

pub fn label(state: SecretState) -> (Status, &'static str) {
    match state {
        SecretState::Env => (Status::Ready, "Environment"),
        SecretState::Store => (Status::Ready, "Keychain"),
        SecretState::EnvShadowsStore => (Status::Testing, "Environment shadows Keychain"),
        SecretState::Missing => (Status::Missing, "Missing"),
    }
}

pub fn can_remove(state: SecretState) -> bool {
    matches!(state, SecretState::Store | SecretState::EnvShadowsStore)
}

pub fn missing(view: &SecretsView) -> usize {
    view.secrets
        .iter()
        .filter(|s| s.state == SecretState::Missing)
        .count()
}

#[component]
pub fn SecretsTab(view: RwSignal<SecretsView>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    view! {
        <p class="hint">
            "Stored in the macOS Keychain under service "<code>"graph"</code>". Values never go into config or project files; config refers to them as "<code>"${NAME}"</code>". Each name resolves in order: environment, then Keychain."
        </p>
        {move || (!view.get().store_available).then(|| view! {
            <p class="run-error">{format!("The Keychain isn't available: {}", view.get().store_reason.unwrap_or_default())}</p>
        })}
        {move || error.get().map(|message| view! { <p class="run-error">{message}</p> })}
        <div class="cards">
            {move || {
                let secrets = view.get().secrets;
                if secrets.is_empty() {
                    return view! { <p class="muted">"Nothing in this workspace's config, tools or packs refers to a ${NAME}."</p> }.into_any();
                }
                secrets.into_iter().map(|secret| view! { <SecretRow secret view error /> }).collect_view().into_any()
            }}
        </div>
        <p class="hint">"Listed from this workspace's config layers, tools and installed packs. In a terminal: "<code>"graph secret set NAME"</code></p>
    }
}

#[component]
fn SecretRow(
    secret: SecretItem,
    view: RwSignal<SecretsView>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let editing = RwSignal::new(false);
    let value = RwSignal::new(String::new());
    let (status, text) = label(secret.state);
    let name = secret.name.clone();
    let save = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            let entered = value.get_untracked();
            spawn_local(async move {
                match ipc::set_secret(&name, &entered).await {
                    Ok(next) => {
                        view.set(next);
                        error.set(None);
                        editing.set(false);
                        value.set(String::new());
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
        })
    };
    let remove = {
        let name = name.clone();
        Callback::new(move |_: ()| {
            let name = name.clone();
            spawn_local(async move {
                match ipc::remove_secret(&name).await {
                    Ok(next) => {
                        view.set(next);
                        error.set(None);
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
        })
    };
    let value_shown = secret.env_value.clone().or(secret.store_value.clone());
    let set_label = if secret.state == SecretState::Missing {
        "Set"
    } else {
        "Replace"
    };
    let removable = can_remove(secret.state);
    let settable = secret.state != SecretState::Env;
    view! {
        <div class="setting-card">
            <div class="setting-card-head">
                <code class="secret-name">{secret.name.clone()}</code>
                <StatusLabel status text=text />
                <span class="ds-spacer"></span>
                <code class="muted">{value_shown.unwrap_or_else(|| "not set".to_string())}</code>
            </div>
            <span class="muted secret-uses">{format!("used by {}", secret.used_by.join(" · "))}</span>
            <Show
                when=move || editing.get()
                fallback=move || view! {
                    <div class="row-actions">
                        {settable.then(|| view! { <Button on_click=Callback::new(move |_| editing.set(true))>{set_label}</Button> })}
                        {removable.then(|| view! { <Button variant=Variant::Ghost on_click=remove>"Remove from Keychain"</Button> })}
                    </div>
                }
            >
                <form class="secret-form" on:submit=move |event| { event.prevent_default(); save.run(()); }>
                    <input
                        type="password"
                        autocomplete="off"
                        aria-label=format!("{} value", name)
                        prop:value=move || value.get()
                        on:input=move |event| value.set(event_target_value(&event))
                    />
                    <Button variant=Variant::Primary on_click=save>"Save to Keychain"</Button>
                    <Button variant=Variant::Ghost on_click=Callback::new(move |_| { editing.set(false); value.set(String::new()); })>"Cancel"</Button>
                </form>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_map_to_labels_and_only_stored_values_can_be_removed() {
        assert_eq!(label(SecretState::Missing).1, "Missing");
        assert_eq!(label(SecretState::EnvShadowsStore).0, Status::Testing);
        assert!(can_remove(SecretState::Store) && can_remove(SecretState::EnvShadowsStore));
        assert!(!can_remove(SecretState::Env) && !can_remove(SecretState::Missing));
    }
}
