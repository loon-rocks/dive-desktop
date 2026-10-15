use super::icons::{GlyphIcon, Tone, TypeIcon};
use super::link::{opener, target, Opener};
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
    let inner = view! {
        <TypeIcon kind size=12 tone=icon_tone(state) />
        <span class="ds-name" title=name.clone()>{name.clone()}</span>
        {match state {
            ItemState::Draft => view! { <Tag text="draft" /> }.into_any(),
            ItemState::Missing => view! { <GlyphIcon glyph=Glyph::Warn /> }.into_any(),
            _ => ().into_any(),
        }}
    };
    let exists = !matches!(
        state,
        ItemState::Draft | ItemState::Missing | ItemState::Queued | ItemState::Stub
    );
    match (opener(), target(kind, &name), exists) {
        (Some(Opener(open)), Some(item), true) => view! {
            <button
                type="button"
                class=format!("{} ds-chip-link", classes("ds-chip", Some(kind), state))
                title=format!("Open {} {}", item.0.label().to_lowercase(), item.1)
                on:click=move |event| {
                    event.stop_propagation();
                    open.run(item.clone());
                }
            >
                {inner}
            </button>
        }
        .into_any(),
        _ => view! { <span class=classes("ds-chip", Some(kind), state)>{inner}</span> }.into_any(),
    }
}
