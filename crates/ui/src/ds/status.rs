use super::icons::GlyphIcon;
use super::state::Status;
use leptos::prelude::*;

#[component]
pub fn StatusLabel(status: Status, #[prop(optional, into)] text: Option<String>) -> impl IntoView {
    let text = text.unwrap_or_else(|| status.label().to_string());
    view! {
        <span class=format!("ds-status {}", status.family())>
            {status.glyph().map(|glyph| view! { <GlyphIcon glyph /> })}
            {text}
        </span>
    }
}
