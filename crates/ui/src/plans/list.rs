use super::PlansState;
use crate::ds::group::{origin_key, GroupHead};
use crate::ds::icons::{GlyphIcon, OfficialBadge, TypeIcon};
use crate::ds::state::Glyph;
use crate::ds::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{DraftKind, DraftStart, Origin, PlanItem};

pub fn matches(plan: &PlanItem, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || plan.identifier.to_lowercase().contains(&filter)
        || plan.name.to_lowercase().contains(&filter)
        || plan.description.to_lowercase().contains(&filter)
}

pub fn group_label(origin: Origin, plans: &[PlanItem]) -> String {
    match origin {
        Origin::User => {
            let folder = plans
                .iter()
                .find(|plan| plan.origin == Origin::User)
                .and_then(|plan| plan.source.rsplit_once('/').map(|(dir, _)| dir.to_string()));
            match folder {
                Some(folder) => format!("User \u{b7} {folder}"),
                None => "User".to_string(),
            }
        }
        Origin::Pack => "Packs".to_string(),
        Origin::Builtin => "Built-in".to_string(),
    }
}

#[component]
pub fn PlanList(state: PlansState, start_draft: Callback<DraftStart>) -> impl IntoView {
    let filter = RwSignal::new(String::new());
    view! {
        <div class="side-section">
            <div class="side-head">
                <label for="plan-filter">"Plans"</label>
                <span class="ds-spacer"></span>
                <button
                    type="button"
                    class="icon-button"
                    aria-label="Draft a new plan"
                    title="Draft a new plan"
                    on:click=move |_| start_draft.run(DraftStart { kind: Some(DraftKind::Plan), name: None, thread: None })
                >
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true">
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </button>
            </div>
            <input
                id="plan-filter"
                class="side-filter"
                type="search"
                placeholder="Filter plans"
                prop:value=move || filter.get()
                on:input=move |event| filter.set(event_target_value(&event))
            />
            <div class="side-list">
                {[Origin::User, Origin::Pack, Origin::Builtin]
                    .into_iter()
                    .map(|origin| {
                        let key = origin_key(origin);
                        let open = move || !filter.get().trim().is_empty() || !state.groups.collapsed(key);
                        let members = move || {
                            let text = filter.get();
                            let open = open();
                            let selected = state.selected.get();
                            state
                                .browse
                                .get()
                                .plans
                                .into_iter()
                                .filter(|plan| plan.origin == origin && matches(plan, &text))
                                .filter(|plan| open || selected.as_deref() == Some(plan.identifier.as_str()))
                                .collect::<Vec<_>>()
                        };
                        view! {
                            <Show when=move || {
                                let text = filter.get();
                                state.browse.get().plans.iter().any(|plan| plan.origin == origin && matches(plan, &text))
                            }>
                                <GroupHead
                                    groups=state.groups
                                    key
                                    label=Signal::derive(move || group_label(origin, &state.browse.get().plans))
                                    open=Signal::derive(open)
                                />
                                {move || members()
                                    .into_iter()
                                    .map(|plan| {
                                        let id = plan.identifier.clone();
                                        let selected = {
                                            let id = id.clone();
                                            move || state.selected.get().as_deref() == Some(id.as_str())
                                        };
                                        let current = selected.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class="side-row kind-plan"
                                                class:builtin=origin == Origin::Builtin
                                                class:selected=selected
                                                aria-current=move || current().then_some("true")
                                                title=format!("{} \u{2014} {}", plan.name, plan.description)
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
                <Show when=move || {
                    let text = filter.get();
                    !text.trim().is_empty() && !state.browse.get().plans.iter().any(|plan| matches(plan, &text))
                }>
                    <p class="threads-empty">"No plans match."</p>
                </Show>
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
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(identifier: &str, origin: Origin, source: &str) -> PlanItem {
        PlanItem {
            identifier: identifier.into(),
            name: "Format drift gate".into(),
            description: "Checks schema changes".into(),
            steps: 4,
            origin,
            source: source.into(),
            official: false,
            mode: "output".into(),
            agent_steps: Vec::new(),
            output_schema: None,
            step_items: Vec::new(),
            output: serde_json::Value::Null,
        }
    }

    #[test]
    fn the_filter_matches_identifiers_names_and_descriptions() {
        let drift = plan(
            "format_drift",
            Origin::User,
            "./.graph/plans/format_drift.yaml",
        );
        assert!(matches(&drift, "DRIFT"));
        assert!(matches(&drift, "gate"));
        assert!(matches(&drift, "schema"));
        assert!(!matches(&drift, "review"));
    }

    #[test]
    fn the_user_group_names_the_folder_its_plans_live_in() {
        let plans = vec![plan(
            "format_drift",
            Origin::User,
            "./.graph/plans/format_drift.yaml",
        )];
        assert_eq!(
            group_label(Origin::User, &plans),
            "User \u{b7} ./.graph/plans"
        );
        assert_eq!(group_label(Origin::Builtin, &plans), "Built-in");
    }
}
