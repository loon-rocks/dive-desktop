use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::WorkspaceState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    NewProject,
    OpenFolder,
    Global,
    Recent {
        root: String,
        name: String,
        display: String,
    },
}

pub fn entries(state: &WorkspaceState) -> Vec<Entry> {
    let mut entries = vec![Entry::NewProject, Entry::OpenFolder];
    if !state.is_default {
        entries.push(Entry::Global);
    }
    entries.extend(state.recent.iter().map(|recent| Entry::Recent {
        root: recent.root.clone(),
        name: recent.name.clone(),
        display: recent.display.clone(),
    }));
    entries
}

pub fn switch(workspace: RwSignal<Option<WorkspaceState>>, entry: Entry) {
    spawn_local(async move {
        let next = match entry {
            Entry::NewProject => ipc::new_workspace().await.ok().flatten(),
            Entry::OpenFolder => ipc::pick_workspace().await.ok().flatten(),
            Entry::Global => ipc::open_workspace(None).await.ok(),
            Entry::Recent { root, .. } => ipc::open_workspace(Some(root)).await.ok(),
        };
        if let Some(state) = next {
            workspace.set(Some(state));
        }
    });
}

pub fn describe(entry: &Entry) -> (String, Option<String>) {
    match entry {
        Entry::NewProject => ("New project\u{2026}".to_string(), None),
        Entry::OpenFolder => ("Open folder\u{2026}".to_string(), None),
        Entry::Global => ("Global".to_string(), Some("~/.config/dive".to_string())),
        Entry::Recent { name, display, .. } => (name.clone(), Some(display.clone())),
    }
}

#[component]
pub fn ProjectPicker(workspace: RwSignal<Option<WorkspaceState>>) -> impl IntoView {
    let open = RwSignal::new(false);
    let choose = move |entry: Entry| {
        open.set(false);
        switch(workspace, entry);
    };
    let label = move || {
        workspace
            .get()
            .map(|state| format!("{} \u{b7} {}", state.current.name, state.current.display))
            .unwrap_or_default()
    };
    view! {
        <div class="switcher rail-switcher">
            <button
                type="button"
                class="rail-item"
                class:open=move || open.get()
                aria-haspopup="menu"
                aria-expanded=move || open.get().to_string()
                aria-label=move || format!("Project: {}, change project", label())
                title=label
                on:click=move |_| open.update(|open| *open = !*open)
            >
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M12 3l9 5-9 5-9-5z" />
                    <path d="M3 13l9 5 9-5" />
                </svg>
            </button>
            <Show when=move || open.get()>
                <div class="menu-scrim" on:click=move |_| open.set(false)></div>
                <div class="menu rail-menu" role="menu" aria-label="Projects">
                    {move || workspace.get().map(|state| view! {
                        <div class="menu-item current" role="menuitemradio" aria-checked="true" aria-disabled="true">
                            <span class="menu-title">
                                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
                                {state.current.name}
                            </span>
                            <span class="menu-detail">{state.current.display}</span>
                        </div>
                    })}
                    {move || {
                        workspace
                            .get()
                            .map(|state| entries(&state))
                            .unwrap_or_default()
                            .into_iter()
                            .map(|entry| menu_item(entry, choose))
                            .collect_view()
                    }}
                </div>
            </Show>
        </div>
    }
}

fn menu_item(entry: Entry, choose: impl Fn(Entry) + Copy + 'static) -> impl IntoView {
    let (title, detail) = describe(&entry);
    let separated = matches!(entry, Entry::Recent { .. });
    let hover = detail.clone().unwrap_or_default();
    view! {
        <button
            type="button"
            role="menuitem"
            class="menu-item"
            class:separated=separated
            title=hover
            on:click=move |_| choose(entry.clone())
        >
            <span class="menu-title">{title}</span>
            {detail.map(|detail| view! { <span class="menu-detail">{detail}</span> })}
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::{RecentWorkspace, WorkspaceStatus};

    fn recent(name: &str) -> RecentWorkspace {
        RecentWorkspace {
            root: format!("/p/{name}"),
            name: name.to_string(),
            display: format!("/p/{name}"),
        }
    }

    fn state(is_default: bool) -> WorkspaceState {
        WorkspaceState {
            current: recent("site"),
            is_default,
            status: WorkspaceStatus::Ready,
            recent: vec![recent("a"), recent("b")],
        }
    }

    #[test]
    fn a_project_offers_the_global_workspace_then_its_recents() {
        let entries = entries(&state(false));
        assert_eq!(entries[0], Entry::NewProject);
        assert_eq!(entries[1], Entry::OpenFolder);
        assert_eq!(entries[2], Entry::Global);
        assert_eq!(entries.len(), 5);
    }

    #[test]
    fn the_global_workspace_does_not_offer_itself() {
        let entries = entries(&state(true));
        assert!(!entries.contains(&Entry::Global));
        assert_eq!(entries.len(), 4);
    }
}
