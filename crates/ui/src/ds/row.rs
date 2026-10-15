use super::chip::icon_tone;
use super::icons::{LockIcon, OfficialBadge, TypeIcon};
use super::source::Source;
use super::state::{classes, ItemState};
use super::trail::Trail;
use super::Kind;
use leptos::prelude::*;

#[component]
pub fn Row(
    kind: Kind,
    #[prop(into)] name: String,
    source: Source,
    #[prop(optional)] state: ItemState,
) -> impl IntoView {
    view! {
        <div class=classes("ds-row", Some(kind), state)>
            <TypeIcon kind size=15 tone=icon_tone(state) />
            <span class="ds-row-text">
                <span class="ds-name" title=name.clone()>{name.clone()}</span>
                <span class="ds-source">
                    {source.label()}
                    {source.official().then(|| view! { <OfficialBadge /> })}
                </span>
            </span>
            <Trail state />
            {source.read_only().then(|| view! { <LockIcon /> })}
        </div>
    }
}
