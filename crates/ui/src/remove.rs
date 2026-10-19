use crate::ds::button::{Button, Variant};
use crate::ds::dialog::ConfirmDialog;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{DraftKind, ItemRemoval};

#[derive(Clone, Copy)]
pub struct Removing {
    pub pending: RwSignal<Option<ItemRemoval>>,
    pub open: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl Removing {
    pub fn new() -> Self {
        Self {
            pending: RwSignal::new(None),
            open: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }

    pub fn ask(self, kind: DraftKind, name: String) {
        spawn_local(async move {
            match ipc::item_removal(kind, &name).await {
                Ok(removal) => {
                    self.pending.set(Some(removal));
                    self.open.set(true);
                }
                Err(error) => self.error.set(Some(error)),
            }
        });
    }

    fn confirm(self, on_removed: Callback<()>) {
        let Some(removal) = self.pending.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match ipc::remove_item(removal.item.kind, &removal.item.name).await {
                Ok(_) => on_removed.run(()),
                Err(error) => self.error.set(Some(error)),
            }
        });
    }
}

fn shown(removal: &ItemRemoval) -> &str {
    match removal.item.kind {
        DraftKind::Tool => removal
            .item
            .name
            .strip_prefix("user__")
            .unwrap_or(&removal.item.name),
        _ => &removal.item.name,
    }
}

pub fn title(removal: &ItemRemoval) -> String {
    match removal.overrides {
        true => format!("Delete override of \u{201c}{}\u{201d}?", shown(removal)),
        false => format!("Delete \u{201c}{}\u{201d}?", shown(removal)),
    }
}

pub fn detail(removal: &ItemRemoval) -> String {
    let kind = removal.item.kind.label();
    match removal.takes_over.as_deref() {
        Some("built-in") => format!(
            "This deletes {} and brings back the built-in {kind}.",
            removal.path
        ),
        Some(other) => format!(
            "This deletes {}. The {kind} at {other} takes over.",
            removal.path
        ),
        None => format!("This deletes {}. It can't be undone.", removal.path),
    }
}

pub fn users_label(removal: &ItemRemoval) -> String {
    match removal.takes_over.as_deref() {
        None => "These still use it and will fail until you update them:".to_string(),
        Some("built-in") => "These still use it and switch to the built-in:".to_string(),
        Some(_) => "These still use it and switch to the copy that takes over:".to_string(),
    }
}

pub fn users(removal: &ItemRemoval) -> Vec<String> {
    removal
        .users
        .iter()
        .map(|user| format!("{} {}", user.kind.label(), user.name))
        .collect()
}

#[component]
pub fn RemoveButton(
    kind: DraftKind,
    #[prop(into)] name: String,
    overrides: bool,
    removing: Removing,
) -> impl IntoView {
    let name = StoredValue::new(name);
    view! {
        <Button
            variant=Variant::Ghost
            on_click=Callback::new(move |_| removing.ask(kind, name.get_value()))
        >
            {if overrides { "Delete override" } else { "Delete" }}
        </Button>
    }
}

#[component]
pub fn RemoveDialog(removing: Removing, on_removed: Callback<()>) -> impl IntoView {
    let pending = move || removing.pending.get();
    view! {
        <ConfirmDialog
            open=removing.open
            title=Signal::derive(move || pending().map(|r| title(&r)).unwrap_or_default())
            detail=Signal::derive(move || pending().map(|r| detail(&r)).unwrap_or_default())
            list_label=Signal::derive(move || pending().map(|r| users_label(&r)).unwrap_or_default())
            list=Signal::derive(move || pending().map(|r| users(&r)).unwrap_or_default())
            confirm=Signal::derive(move || match pending().is_some_and(|r| r.overrides) {
                true => "Delete override".to_string(),
                false => "Delete".to_string(),
            })
            on_confirm=Callback::new(move |_| removing.confirm(on_removed))
        />
        <Show when=move || removing.error.get().is_some()>
            <div class="ds-scrim" on:click=move |_| removing.error.set(None)>
                <div class="ds-dialog" role="alertdialog" aria-modal="true" on:click=|event| event.stop_propagation()>
                    <h2>"Couldn\u{2019}t delete"</h2>
                    <p>{move || removing.error.get().unwrap_or_default()}</p>
                    <div class="ds-dialog-actions">
                        <Button variant=Variant::Ghost on_click=Callback::new(move |_| removing.error.set(None))>"Close"</Button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::EditItem;

    fn removal(
        kind: DraftKind,
        name: &str,
        overrides: bool,
        takes_over: Option<&str>,
    ) -> ItemRemoval {
        ItemRemoval {
            item: EditItem {
                kind,
                name: name.to_string(),
            },
            path: "~/w/.graph/x.yaml".to_string(),
            overrides,
            takes_over: takes_over.map(str::to_string),
            users: vec![
                EditItem {
                    kind: DraftKind::Plan,
                    name: "caller".to_string(),
                },
                EditItem {
                    kind: DraftKind::Agent,
                    name: "helper".to_string(),
                },
            ],
        }
    }

    #[test]
    fn a_user_tool_is_named_without_its_prefix_and_warns_its_users_will_fail() {
        let removal = removal(DraftKind::Tool, "user__echo", false, None);
        assert_eq!(title(&removal), "Delete \u{201c}echo\u{201d}?");
        assert_eq!(
            detail(&removal),
            "This deletes ~/w/.graph/x.yaml. It can't be undone."
        );
        assert!(users_label(&removal).contains("fail until you update them"));
        assert_eq!(users(&removal), ["plan caller", "agent helper"]);
    }

    #[test]
    fn an_override_says_the_built_in_comes_back() {
        let removal = removal(DraftKind::Agent, "chat", true, Some("built-in"));
        assert_eq!(title(&removal), "Delete override of \u{201c}chat\u{201d}?");
        assert_eq!(
            detail(&removal),
            "This deletes ~/w/.graph/x.yaml and brings back the built-in agent."
        );
        assert!(users_label(&removal).contains("switch to the built-in"));
    }

    #[test]
    fn a_shadowed_copy_is_named_when_it_takes_over() {
        let removal = removal(
            DraftKind::Plan,
            "caller",
            false,
            Some("~/.config/graph/plans/caller.yaml"),
        );
        assert_eq!(
            detail(&removal),
            "This deletes ~/w/.graph/x.yaml. The plan at ~/.config/graph/plans/caller.yaml takes over."
        );
    }
}
