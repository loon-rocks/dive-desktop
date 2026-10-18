use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailIcon {
    Network,
    Items,
    Evidence,
    Usage,
    Details,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailView {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: RailIcon,
}

fn icon(icon: RailIcon) -> AnyView {
    match icon {
        RailIcon::Network => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
                <circle cx="6" cy="6" r="3" />
                <circle cx="18" cy="6" r="3" />
                <circle cx="12" cy="18" r="3" />
                <path d="M8 8l3 7M16 8l-3 7" />
            </svg>
        }
        .into_any(),
        RailIcon::Items => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="6" rx="1.5" />
                <rect x="3" y="14" width="18" height="6" rx="1.5" />
            </svg>
        }
        .into_any(),
        RailIcon::Evidence => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 3l9 16H3z" />
                <path d="M12 10v4M12 17h.01" />
            </svg>
        }
        .into_any(),
        RailIcon::Usage => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
                <path d="M4 20V10M10 20V4M16 20v-7M22 20H2" />
            </svg>
        }
        .into_any(),
        RailIcon::Details => view! {
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="9" />
                <path d="M12 11v5.5M12 7.5v.5" />
            </svg>
        }
        .into_any(),
    }
}

#[component]
pub fn ViewRail(
    #[prop(into)] views: Signal<Vec<RailView>>,
    #[prop(into)] current: Signal<Option<&'static str>>,
    #[prop(into)] open: Signal<bool>,
    choose: Callback<&'static str>,
    toggle: Callback<()>,
    #[prop(into)] enabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <nav class="view-rail" aria-label="Detail views">
            {move || views.get().into_iter().map(|view| {
                let key = view.key;
                let pressed = move || open.get() && current.get() == Some(key);
                view! {
                    <button
                        type="button"
                        class="view-rail-button"
                        aria-label=view.label
                        title=view.label
                        aria-pressed=move || pressed().to_string()
                        on:click=move |_| choose.run(key)
                    >
                        {icon(view.icon)}
                    </button>
                }
            }).collect_view()}
            <span class="ds-spacer"></span>
            <button
                type="button"
                class="view-rail-button"
                disabled=move || !enabled.get()
                aria-label=move || if open.get() { "Hide detail panel" } else { "Show detail panel" }
                title=move || if open.get() { "Hide detail panel (\u{2325}\u{2318}B)" } else { "Show detail panel (\u{2325}\u{2318}B)" }
                aria-expanded=move || open.get().to_string()
                on:click=move |_| toggle.run(())
            >
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="3" y="4" width="18" height="16" rx="2"></rect>
                    <path d="M15 4v16"></path>
                    <Show when=move || open.get()>
                        <path d="M15.9 5h4.2v14h-4.2z" fill="currentColor" stroke="none"></path>
                    </Show>
                </svg>
            </button>
        </nav>
    }
}
