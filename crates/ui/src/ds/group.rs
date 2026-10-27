use leptos::prelude::*;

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
        </button>
    }
}

pub fn origin_key(origin: loon_dive_ipc::Origin) -> &'static str {
    match origin {
        loon_dive_ipc::Origin::User => "User",
        loon_dive_ipc::Origin::Pack => "Packs",
        loon_dive_ipc::Origin::Builtin => BUILT_IN,
    }
}
