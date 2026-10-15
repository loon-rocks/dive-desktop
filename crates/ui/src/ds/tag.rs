use leptos::prelude::*;

#[component]
pub fn Tag(#[prop(into)] text: String) -> impl IntoView {
    view! { <span class="ds-tag">{text}</span> }
}
