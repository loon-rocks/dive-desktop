use super::icons::{Tone, TypeIcon};
use super::state::Status;
use super::status::StatusLabel;
use super::tag::Tag;
use super::Kind;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftState {
    Queued,
    Drafted,
    Testing,
    Ready,
    Failed,
}

impl DraftState {
    pub const ALL: [DraftState; 5] = [
        DraftState::Queued,
        DraftState::Drafted,
        DraftState::Testing,
        DraftState::Ready,
        DraftState::Failed,
    ];
}

#[component]
pub fn DraftRow(kind: Kind, #[prop(into)] name: String, state: DraftState) -> impl IntoView {
    let queued = state == DraftState::Queued;
    view! {
        <div class="ds-draft-row" class:queued=queued>
            <TypeIcon kind size=15 tone=if queued { Tone::Faint } else { Tone::Ink } />
            <b class="ds-name" title=name.clone()>{name.clone()}</b>
            {match state {
                DraftState::Queued => view! { <Tag text="queued" /> }.into_any(),
                DraftState::Drafted => view! { <Tag text="draft" /> }.into_any(),
                DraftState::Testing => view! { <StatusLabel status=Status::Testing /> }.into_any(),
                DraftState::Ready => view! { <StatusLabel status=Status::Ready /> }.into_any(),
                DraftState::Failed => view! {
                    <StatusLabel status=Status::Failed text="test failed · revising" />
                }
                .into_any(),
            }}
        </div>
    }
}
