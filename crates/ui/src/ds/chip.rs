use super::icons::{GlyphIcon, Tone, TypeIcon};
use super::state::{classes, Glyph, ItemState};
use super::tag::Tag;
use super::Kind;
use leptos::prelude::*;

pub fn icon_tone(state: ItemState) -> Tone {
    match state {
        ItemState::Queued | ItemState::Stub | ItemState::Disabled => Tone::Faint,
        _ => Tone::Ink,
    }
}

#[component]
pub fn Chip(
    kind: Kind,
    #[prop(into)] name: String,
    #[prop(optional)] state: ItemState,
) -> impl IntoView {
    view! {
        <span class=classes("ds-chip", Some(kind), state)>
            <TypeIcon kind size=12 tone=icon_tone(state) />
            <span class="ds-name" title=name.clone()>{name.clone()}</span>
            {match state {
                ItemState::Draft => view! { <Tag text="draft" /> }.into_any(),
                ItemState::Missing => view! { <GlyphIcon glyph=Glyph::Warn /> }.into_any(),
                _ => ().into_any(),
            }}
        </span>
    }
}
