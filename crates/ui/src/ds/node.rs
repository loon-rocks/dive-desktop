use super::icons::{Tone, TypeIcon};
use super::state::{classes, ItemState};
use super::trail::Trail;
use super::Kind;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Kind,
    Grey,
    Amber,
}

pub fn badge_tone(state: ItemState) -> BadgeTone {
    match state {
        ItemState::Queued | ItemState::Stub => BadgeTone::Grey,
        ItemState::Missing => BadgeTone::Amber,
        _ => BadgeTone::Kind,
    }
}

impl BadgeTone {
    fn class(self) -> &'static str {
        match self {
            BadgeTone::Kind => "ds-node-badge",
            BadgeTone::Grey => "ds-node-badge grey",
            BadgeTone::Amber => "ds-node-badge amber",
        }
    }
}

#[component]
pub fn Node(
    kind: Kind,
    #[prop(into)] name: String,
    #[prop(into)] sub: String,
    #[prop(optional)] state: ItemState,
    #[prop(default = true)] trail: bool,
) -> impl IntoView {
    view! {
        <div class=classes("ds-node", Some(kind), state)>
            <span class=badge_tone(state).class()>
                <TypeIcon kind size=14 tone=Tone::OnFill />
            </span>
            <span class="ds-node-text">
                <b class="ds-name" title=name.clone()>{name.clone()}</b>
                <span class="ds-node-sub">{sub}</span>
            </span>
            {trail.then(|| view! { <Trail state /> })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_is_the_type_colour_except_for_queued_stub_and_missing() {
        assert_eq!(badge_tone(ItemState::Default), BadgeTone::Kind);
        assert_eq!(badge_tone(ItemState::Selected), BadgeTone::Kind);
        assert_eq!(badge_tone(ItemState::Draft), BadgeTone::Kind);
        assert_eq!(badge_tone(ItemState::Queued), BadgeTone::Grey);
        assert_eq!(badge_tone(ItemState::Stub), BadgeTone::Grey);
        assert_eq!(badge_tone(ItemState::Missing), BadgeTone::Amber);
    }
}
