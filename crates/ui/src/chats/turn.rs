use super::markdown;
use crate::ds::chip::Chip;
use crate::ds::icons::{GlyphIcon, TypeIcon};
use crate::ds::identity::Avatar;
use crate::ds::state::Glyph;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

#[component]
pub fn TurnHead(author: String) -> impl IntoView {
    view! {
        <span class="turn-head">
            <Avatar kind=Kind::Agent />
            <b class="msg-author">{author}</b>
        </span>
    }
}

fn open_links(event: leptos::ev::MouseEvent) {
    let Some(target) = event.target() else {
        return;
    };
    let Ok(element) = target.dyn_into::<web_sys::Element>() else {
        return;
    };
    let Ok(Some(anchor)) = element.closest("a[href]") else {
        return;
    };
    event.prevent_default();
    if let Some(href) = anchor.get_attribute("href") {
        spawn_local(async move {
            let _ = ipc::open_link(&href).await;
        });
    }
}

pub fn handoff_view(from: Option<String>, to: String, message: String, back: bool) -> AnyView {
    view! {
        <div class="msg-handoff">
            <span class="rule"></span>
            <span class="msg-handoff-text">
                {from.map(|from| view! { <Chip kind=Kind::Agent name=from /> })}
                <span>{if back { "handed back to" } else { "handed off to" }}</span>
                <Chip kind=Kind::Agent name=to />
                {(!message.is_empty()).then(|| view! { <span>{format!("\u{201c}{message}\u{201d}")}</span> })}
            </span>
            <span class="rule"></span>
        </div>
    }
    .into_any()
}

pub fn markdown_view(text: &str) -> impl IntoView {
    view! { <div class="markdown" inner_html=markdown::to_html(text) on:click=open_links></div> }
}

pub fn tool_row(
    name: String,
    glyph: Option<Glyph>,
    class: &'static str,
    label: &'static str,
    summary: String,
    took: Option<String>,
) -> AnyView {
    let hover = summary.clone();
    view! {
        <div class="call-row">
            <span class=class title=label aria-label=label>{glyph.map(|glyph| view! { <GlyphIcon glyph /> })}</span>
            <span class="call-name">
                <TypeIcon kind=Kind::Tool size=12 />
                {name}
                {(!summary.is_empty()).then(|| view! { <span class="call-meta" title=hover>{summary}</span> })}
            </span>
            {took.map(|took| view! { <span class="call-took">{took}</span> })}
        </div>
    }
    .into_any()
}
