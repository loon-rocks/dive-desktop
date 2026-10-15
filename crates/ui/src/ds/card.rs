use super::icons::{LockIcon, OfficialBadge};
use super::identity::{TypeLabel, TypeTile};
use super::source::Source;
use super::state::{classes, ItemState};
use super::trail::Trail;
use super::Kind;
use leptos::prelude::*;

#[component]
pub fn Card(
    kind: Kind,
    #[prop(into)] name: String,
    #[prop(into)] description: String,
    source: Source,
    #[prop(optional)] state: ItemState,
) -> impl IntoView {
    view! {
        <div class=classes("ds-card", Some(kind), state)>
            <div class="ds-card-head">
                <TypeTile kind size=32 />
                <TypeLabel kind />
                <span class="ds-spacer"></span>
                <Trail state />
            </div>
            <b class="ds-name" title=name.clone()>{name.clone()}</b>
            <span class="ds-description">{description}</span>
            <span class="ds-source">
                {source.label()}
                {source.official().then(|| view! { <OfficialBadge /> })}
                {source.read_only().then(|| view! { <span>"· read-only"</span><LockIcon /> })}
            </span>
        </div>
    }
}
