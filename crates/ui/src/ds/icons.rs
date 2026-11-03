use super::state::Glyph;
use super::Kind;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Ink,
    Faint,
    OnFill,
    Plain,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Ink => "tone-ink",
            Tone::Faint => "tone-faint",
            Tone::OnFill => "tone-on-fill",
            Tone::Plain => "tone-plain",
        }
    }
}

#[component]
pub fn ModelIcon(kind: loon_dive_ipc::ModelType, #[prop(default = 12)] size: u32) -> impl IntoView {
    let shape = match kind {
        loon_dive_ipc::ModelType::Decision => view! {
            <path d="M7 7h10M7 7l5 10M17 7l-5 10" fill="none" stroke="currentColor" stroke-width="2" />
            <circle cx="6" cy="7" r="3.2" fill="currentColor" />
            <circle cx="18" cy="7" r="3.2" fill="currentColor" />
            <circle cx="12" cy="18" r="3.2" fill="currentColor" />
        }
        .into_any(),
        loon_dive_ipc::ModelType::Image => view! {
            <rect x="3" y="4" width="18" height="16" rx="2.5" fill="none" stroke="currentColor" stroke-width="2" />
            <circle cx="9" cy="9.5" r="2" fill="currentColor" />
            <path d="M4 18l5.5-5.5 3.5 3.5 2.5-2.5L20 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" />
        }
        .into_any(),
        loon_dive_ipc::ModelType::Chat => view! {
            <rect x="3" y="9" width="3" height="6" rx="1.5" fill="currentColor" />
            <rect x="8" y="5" width="3" height="14" rx="1.5" fill="currentColor" />
            <rect x="13" y="2" width="3" height="20" rx="1.5" fill="currentColor" />
            <rect x="18" y="7" width="3" height="10" rx="1.5" fill="currentColor" />
        }
        .into_any(),
    };
    let label = match kind {
        loon_dive_ipc::ModelType::Decision => "decision model",
        loon_dive_ipc::ModelType::Image => "image model",
        loon_dive_ipc::ModelType::Chat => "LLM",
    };
    view! {
        <svg class="ds-model-icon" width=size height=size viewBox="0 0 24 24" role="img" aria-label=label>
            {shape}
        </svg>
    }
}

#[component]
pub fn TypeIcon(
    kind: Kind,
    #[prop(default = 14)] size: u32,
    #[prop(optional)] tone: Tone,
) -> impl IntoView {
    let class = format!("ds-type-icon {} {}", kind.class(), tone.class());
    let shape = match kind {
        Kind::Agent => view! {
            <circle cx="12" cy="7.5" r="4.5" fill="currentColor" />
            <path d="M3.5 21c.8-4.6 4.3-7.5 8.5-7.5s7.7 2.9 8.5 7.5z" fill="currentColor" />
        }
        .into_any(),
        Kind::Plan => view! {
            <rect x="2.5" y="2.5" width="8" height="6.5" rx="1.5" fill="currentColor" />
            <rect x="13.5" y="15" width="8" height="6.5" rx="1.5" fill="currentColor" />
            <path d="M6.5 9v3.5a2 2 0 0 0 2 2h9V15" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
        }
        .into_any(),
        Kind::Tool => view! {
            <path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3.5 17.5a1.8 1.8 0 0 0 2.5 2.5l5.8-5.8a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.3-.6-.6-2.3z" fill="currentColor" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" />
        }
        .into_any(),
    };
    view! {
        <svg class=class width=size height=size viewBox="0 0 24 24" aria-hidden="true">
            {shape}
        </svg>
    }
}

#[component]
pub fn GlyphIcon(glyph: Glyph) -> impl IntoView {
    match glyph {
        Glyph::Spin => view! {
            <svg class="ds-glyph ds-spin" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke-width="3" stroke-linecap="round" aria-hidden="true">
                <circle class="track" cx="12" cy="12" r="9" />
                <path class="arc" d="M12 3a9 9 0 0 1 9 9" />
            </svg>
        }
        .into_any(),
        Glyph::Check => view! {
            <svg class="ds-glyph" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M5 12.5l4.5 4.5L19 7.5" />
            </svg>
        }
        .into_any(),
        Glyph::Cross => view! {
            <svg class="ds-glyph" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true">
                <path d="M6 6l12 12M18 6L6 18" />
            </svg>
        }
        .into_any(),
        Glyph::Warn => view! {
            <svg class="ds-glyph" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 3l10 18H2z" />
                <path d="M12 10v5M12 18v.5" />
            </svg>
        }
        .into_any(),
    }
}

#[component]
pub fn OfficialBadge() -> impl IntoView {
    view! {
        <svg class="ds-official" role="img" aria-label="Official pack" width="14" height="14" viewBox="0 0 24 24">
            <title>"Official pack, from the loon-rocks/packs registry"</title>
            <path class="rosette" d="M12 1.8l2.6 1.9 3.2-.1 1 3.1 2.6 1.9-1 3.1 1 3.1-2.6 1.9-1 3.1-3.2-.1L12 22.2l-2.6-1.9-3.2.1-1-3.1-2.6-1.9 1-3.1-1-3.1 2.6-1.9 1-3.1 3.2.1z" />
            <path class="check" d="M7.8 12.2l2.9 2.9 5.5-5.6" fill="none" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
    }
}

#[component]
pub fn PackName(#[prop(into)] name: String, official: bool) -> impl IntoView {
    view! {
        <span class="ds-pack-name">
            <span class="ds-pack-name-text" title=name.clone()>{name.clone()}</span>
            {official.then(|| view! { <OfficialBadge /> })}
        </span>
    }
}

#[component]
pub fn LockIcon() -> impl IntoView {
    view! {
        <svg class="ds-lock" role="img" aria-label="Read-only" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <rect x="5" y="11" width="14" height="10" rx="2" />
            <path d="M8 11V8a4 4 0 0 1 8 0v3" />
        </svg>
    }
}
