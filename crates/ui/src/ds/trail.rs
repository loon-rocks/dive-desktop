use super::state::ItemState;
use super::status::StatusLabel;
use super::tag::Tag;
use leptos::prelude::*;

#[component]
pub fn Trail(state: ItemState) -> impl IntoView {
    match (state.tag(), state.status()) {
        (Some(text), _) => view! { <Tag text=text /> }.into_any(),
        (None, Some(status)) => view! { <StatusLabel status /> }.into_any(),
        (None, None) => ().into_any(),
    }
}
