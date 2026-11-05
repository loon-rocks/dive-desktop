use leptos::prelude::*;
use loon_dive_ipc::Scope;

pub const BUILT_IN: &str = "Built-in";

#[derive(Clone, Copy)]
pub struct Groups(RwSignal<Vec<String>>);

impl Groups {
    pub fn new() -> Self {
        Self(RwSignal::new(vec![BUILT_IN.to_string()]))
    }

    pub fn collapsed(self, key: &str) -> bool {
        self.0.with(|keys| keys.iter().any(|k| k == key))
    }

    pub fn expand(self, key: &str) {
        self.0.update(|keys| keys.retain(|k| k != key));
    }

    pub fn toggle(self, key: &str) {
        self.0.update(|keys| {
            if keys.iter().any(|k| k == key) {
                keys.retain(|k| k != key);
            } else {
                keys.push(key.to_string());
            }
        });
    }
}

impl Default for Groups {
    fn default() -> Self {
        Self::new()
    }
}

#[component]
pub fn GroupHead(
    groups: Groups,
    key: &'static str,
    #[prop(into)] label: Signal<String>,
    #[prop(into)] open: Signal<bool>,
    #[prop(optional, into)] count: Option<Signal<usize>>,
    #[prop(optional, into)] warn: Option<Signal<usize>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="side-group"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| groups.toggle(key)
        >
            <svg class="side-chevron" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="m9 6 6 6-6 6" />
            </svg>
            <span class="side-group-label">{move || label.get()}</span>
            {count.map(|count| view! { <span class="side-group-count">{move || count.get()}</span> })}
            {warn.map(|warn| view! {
                <Show when=move || { warn.get() > 0 }>
                    <span class="side-group-warn" title=move || cant_run_title(warn.get())>{move || warn.get()}</span>
                </Show>
            })}
        </button>
    }
}

pub const SCOPES: [Scope; 4] = [Scope::Project, Scope::Global, Scope::Pack, Scope::Builtin];

pub fn scope_key(scope: Scope) -> &'static str {
    match scope {
        Scope::Project => "Project",
        Scope::Global => "Global",
        Scope::Pack => "Packs",
        Scope::Builtin => BUILT_IN,
    }
}

pub fn scope_label<'a>(scope: Scope, sources: impl IntoIterator<Item = &'a str>) -> String {
    let name = match scope {
        Scope::Project => "This project",
        Scope::Global => "Global",
        Scope::Pack => return "Packs".to_string(),
        Scope::Builtin => return BUILT_IN.to_string(),
    };
    match sources
        .into_iter()
        .find_map(|source| source.rsplit_once('/').map(|(folder, _)| folder))
    {
        Some(folder) => format!("{name} \u{b7} {folder}"),
        None => name.to_string(),
    }
}

pub fn scope_name(scope: Scope) -> &'static str {
    match scope {
        Scope::Project => "This project",
        Scope::Global => "Global",
        Scope::Pack => "Pack",
        Scope::Builtin => BUILT_IN,
    }
}

pub fn source_label(scope: Scope, overrides: bool) -> String {
    if overrides {
        format!("{} \u{b7} overrides built-in", scope_name(scope))
    } else {
        scope_name(scope).to_string()
    }
}

pub fn cant_run_title(count: usize) -> String {
    format!("{count} can't run here")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_group_names_the_folder_its_items_live_in() {
        assert_eq!(
            scope_label(Scope::Project, ["./.dive/plans/deploy_check.yaml"]),
            "This project \u{b7} ./.dive/plans"
        );
    }

    #[test]
    fn a_global_group_names_the_folder_its_items_live_in() {
        assert_eq!(
            scope_label(Scope::Global, ["~/.config/dive/agents/chat.yaml"]),
            "Global \u{b7} ~/.config/dive/agents"
        );
    }

    #[test]
    fn a_global_group_with_no_items_is_just_global() {
        assert_eq!(scope_label(Scope::Global, []), "Global");
    }

    #[test]
    fn a_global_file_that_overrides_a_built_in_says_so() {
        assert_eq!(
            source_label(Scope::Global, true),
            "Global \u{b7} overrides built-in"
        );
    }

    #[test]
    fn a_project_file_reads_as_this_project() {
        assert_eq!(source_label(Scope::Project, false), "This project");
    }

    #[test]
    fn the_pack_group_is_packs_whatever_its_sources() {
        assert_eq!(scope_label(Scope::Pack, ["web pack"]), "Packs");
    }

    #[test]
    fn project_comes_before_global_before_packs_before_built_in() {
        assert_eq!(
            SCOPES.map(scope_key),
            ["Project", "Global", "Packs", BUILT_IN]
        );
    }
}
