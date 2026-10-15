use super::icons::{LockIcon, OfficialBadge, Tone, TypeIcon};
use super::identity::{Avatar, TypeLabel, TypeTile};
use super::state::Status;
use super::status::StatusLabel;
use super::tag::Tag;
use super::Kind;
use leptos::prelude::*;

#[component]
pub fn Gallery() -> impl IntoView {
    view! {
        <div class="gallery">
            <h1>"Design system"</h1>
            <p class="gallery-intro">"Every component in every state, light and Dimmed. Compare against the canvas \"every treatment\" boards."</p>
            <div class="gallery-themes">
                <ThemeColumn theme="light" />
                <ThemeColumn theme="dark" />
            </div>
        </div>
    }
}

#[component]
fn ThemeColumn(theme: &'static str) -> impl IntoView {
    view! {
        <section class="gallery-theme" data-theme=theme aria-label=format!("{theme} theme")>
            <h2>{if theme == "dark" { "Dimmed" } else { "Light" }}</h2>
            {Kind::ALL.into_iter().map(|kind| view! { <Identity kind /> }).collect_view()}
            <Board title="Status labels">
                <div class="gallery-row">
                    {Status::ALL.into_iter().map(|status| view! { <StatusLabel status /> }).collect_view()}
                    <StatusLabel status=Status::Failed text="test failed · revising" />
                </div>
            </Board>
            <Board title="Tags and badges">
                <div class="gallery-row">
                    <Tag text="draft" />
                    <Tag text="queued" />
                    <Tag text="stub" />
                    <OfficialBadge />
                    <LockIcon />
                </div>
            </Board>
        </section>
    }
}

#[component]
fn Identity(kind: Kind) -> impl IntoView {
    view! {
        <Board title=kind.label()>
            <Spec caption="icon 12 · 14 · 16 · 20 · 24">
                {[12, 14, 16, 20, 24].into_iter().map(|size| view! { <TypeIcon kind size /> }).collect_view()}
            </Spec>
            <Spec caption="tile 24 · 28 · 32 · 40 · 56">
                {[24, 28, 32, 40, 56].into_iter().map(|size| view! { <TypeTile kind size /> }).collect_view()}
            </Spec>
            <Spec caption="faint icon (queued, disabled)">
                <TypeIcon kind size=15 tone=Tone::Faint />
            </Spec>
            <Spec caption="solid tile · draft tile · label · avatar">
                <TypeTile kind solid=true />
                <TypeTile kind size=40 dashed=true />
                <TypeLabel kind />
                <Avatar kind />
            </Spec>
        </Board>
    }
}

#[component]
fn Board(#[prop(into)] title: String, children: Children) -> impl IntoView {
    view! {
        <div class="gallery-board">
            <h3>{title}</h3>
            {children()}
        </div>
    }
}

#[component]
fn Spec(caption: &'static str, children: Children) -> impl IntoView {
    view! {
        <div class="gallery-spec">
            <div class="gallery-row">{children()}</div>
            <span class="gallery-caption">{caption}</span>
        </div>
    }
}
