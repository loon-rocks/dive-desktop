use super::icons::PackName;
use super::identity::TypeTile;
use super::source::Source;
use super::tag::Tag;
use super::Kind;
use leptos::prelude::*;

#[component]
pub fn DetailHeader(kind: Kind, #[prop(into)] name: String, source: Source) -> impl IntoView {
    let draft = source.is_draft();
    view! {
        <div class=format!("ds-header {}", kind.class())>
            <TypeTile kind size=40 dashed=draft />
            <span class="ds-header-text">
                <span class="ds-header-title">
                    <b class="ds-name" title=name.clone()>{name.clone()}</b>
                    {draft.then(|| view! { <Tag text="draft" /> })}
                </span>
                <span class="ds-source">
                    <span>{format!("{} ·", kind.label())}</span>
                    {match &source {
                        Source::Pack { name, official } => view! {
                            <span class="ds-source-label"><PackName name=name.clone() official=*official />" pack"</span>
                        }.into_any(),
                        _ => view! { <span class="ds-source-label">{source.label()}</span> }.into_any(),
                    }}
                    {source.read_only().then(|| view! { <span>"· read-only"</span> })}
                </span>
            </span>
        </div>
    }
}
