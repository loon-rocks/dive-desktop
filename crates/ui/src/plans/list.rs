use super::PlansState;
use crate::ds::icons::{GlyphIcon, OfficialBadge, TypeIcon};
use crate::ds::state::Glyph;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::Origin;

#[component]
pub fn PlanList(state: PlansState) -> impl IntoView {
    let groups = [
        (Origin::User, "User"),
        (Origin::Pack, "Packs"),
        (Origin::Builtin, "Built-in"),
    ];
    view! {
        <div class="side-list">
            {groups
                .into_iter()
                .map(|(origin, label)| {
                    let members = move || {
                        state.browse.get().plans.into_iter().filter(|p| p.origin == origin).collect::<Vec<_>>()
                    };
                    view! {
                        <Show when=move || !members().is_empty()>
                            <div class="side-group">{label}</div>
                            {move || members()
                                .into_iter()
                                .map(|plan| {
                                    let id = plan.identifier.clone();
                                    let selected = {
                                        let id = id.clone();
                                        move || state.selected.get().as_deref() == Some(id.as_str())
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            class="side-row"
                                            class:selected=selected
                                            title=format!("{} — {}", plan.name, plan.description)
                                            on:click=move |_| state.open(id.clone())
                                        >
                                            <TypeIcon kind=Kind::Plan size=15 />
                                            <span class="side-name">{plan.identifier.clone()}</span>
                                            {plan.official.then(|| view! { <OfficialBadge /> })}
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </Show>
                    }
                })
                .collect_view()}
            <Show when=move || !state.browse.get().broken.is_empty()>
                <div class="side-group">"Not loaded"</div>
                {move || state.browse.get().broken.into_iter().map(|broken| view! {
                    <div class="side-row broken" title=broken.reason.clone()>
                        <GlyphIcon glyph=Glyph::Warn />
                        <span class="side-name">{broken.label.clone()}</span>
                    </div>
                }).collect_view()}
            </Show>
        </div>
    }
}
