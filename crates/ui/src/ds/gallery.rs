use super::button::{Button, Variant};
use super::card::Card;
use super::chip::Chip;
use super::diff::Diff;
use super::draft_row::{DraftRow, DraftState};
use super::edges::{Edge, EdgeLegend};
use super::header::DetailHeader;
use super::icons::{LockIcon, OfficialBadge, Tone, TypeIcon};
use super::identity::{Avatar, TypeLabel, TypeTile};
use super::node::Node;
use super::row::Row;
use super::source::Source;
use super::state::ItemState;
use super::state::Status;
use super::status::StatusLabel;
use super::tag::Tag;
use super::toast::{preview, ToastCards};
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
            {Kind::ALL.into_iter().map(|kind| view! { <Identity kind /><Items kind /><Network kind /> }).collect_view()}
            <Board title="Buttons">
                <div class="gallery-row">
                    <Button variant=Variant::Primary>"Save network"</Button>
                    <Button>"Discard"</Button>
                    <Button variant=Variant::Ghost>"Cancel"</Button>
                    <Button variant=Variant::Primary disabled=true>"Saving…"</Button>
                </div>
            </Board>
            <Board title="Status labels">
                <div class="gallery-row">
                    {Status::ALL.into_iter().map(|status| view! { <StatusLabel status /> }).collect_view()}
                    <StatusLabel status=Status::Failed text="test failed · revising" />
                </div>
            </Board>
            <Board title="Diff">
                <Diff
                    before="steps:\n  - id: search\n    input:\n      time_range: \"{{input.time_range}}\"\n"
                    after="steps:\n  - id: search\n    input:\n      time_range: \"{{input.time_range | default: null}}\"\n"
                    label="scored_search.yaml"
                />
            </Board>
            <Board title="Toasts">
                <div class="gallery-toasts">
                    <ToastCards toasts=preview() />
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

struct Sample {
    short: &'static str,
    full: &'static str,
    description: &'static str,
    folder: &'static str,
}

fn sample(kind: Kind) -> Sample {
    match kind {
        Kind::Agent => Sample {
            short: "release_notes",
            full: "release_notes",
            description: "Writes release notes from merged PRs.",
            folder: "./.dive/agents/",
        },
        Kind::Plan => Sample {
            short: "unreleased_changes",
            full: "plan__unreleased_changes",
            description: "Latest release and the commits since it.",
            folder: "./.dive/plans/",
        },
        Kind::Tool => Sample {
            short: "gh_pr_meta",
            full: "github__tool__gh_pr_meta",
            description: "Title, labels and author of a pull request.",
            folder: "./.dive/tools/",
        },
    }
}

const LONG_NAME: &str = "summarize_every_merged_pull_request_since_the_last_tag";

fn github() -> Source {
    Source::Pack {
        name: "github".to_string(),
        official: true,
    }
}

#[component]
fn Items(kind: Kind) -> impl IntoView {
    let s = sample(kind);
    let folder = s.folder;
    let user = move || Source::User {
        location: folder.to_string(),
    };
    let chip_states = [
        (ItemState::Default, "default"),
        (ItemState::Hover, "hover"),
        (ItemState::Selected, "selected"),
        (ItemState::Focus, "focus"),
        (ItemState::Draft, "draft"),
        (ItemState::Queued, "queued"),
        (ItemState::Missing, "missing"),
        (ItemState::Disabled, "disabled"),
    ];
    let row_states = [
        ItemState::Default,
        ItemState::Hover,
        ItemState::Selected,
        ItemState::Focus,
        ItemState::Draft,
        ItemState::Testing,
        ItemState::Running,
        ItemState::Ready,
        ItemState::Done,
        ItemState::Failed,
        ItemState::Disabled,
    ];
    view! {
        <Board title=format!("{} · items", kind.label())>
            <Spec caption="chip · default hover selected focus draft queued missing disabled · long name">
                {chip_states
                    .into_iter()
                    .map(|(state, _)| view! { <Chip kind name=s.short state /> })
                    .collect_view()}
                <Chip kind name=LONG_NAME />
            </Spec>
            <Spec caption="row · default hover selected focus draft testing running ready done failed disabled · pack · long name">
                <div class="gallery-stack">
                    {row_states
                        .into_iter()
                        .map(|state| view! { <Row kind name=s.full source=user() state /> })
                        .collect_view()}
                    <Row kind name=s.full source=github() />
                    <Row kind name=LONG_NAME source=user() />
                </div>
            </Spec>
            <Spec caption="card · default selected draft testing · official pack">
                <Card kind name=s.short description=s.description source=user() />
                <Card kind name=s.short description=s.description source=user() state=ItemState::Selected />
                <Card kind name=s.short description=s.description source=Source::NotSaved state=ItemState::Draft />
                <Card kind name=s.short description=s.description source=user() state=ItemState::Testing />
                <Card kind name=s.short description=s.description source=github() />
            </Spec>
            <Spec caption="detail header · user pack draft">
                <div class="gallery-stack gallery-wide">
                    <DetailHeader kind name=s.short source=Source::User { location: format!("{}{}.yaml", s.folder, s.short) } />
                    <DetailHeader kind name=s.full source=github() />
                    <DetailHeader kind name=s.short source=Source::NotSaved />
                </div>
            </Spec>
            <Spec caption="draft pane row · queued drafted testing ready failed">
                <div class="gallery-stack">
                    {DraftState::ALL
                        .into_iter()
                        .map(|state| view! { <DraftRow kind name=s.short state /> })
                        .collect_view()}
                </div>
            </Spec>
        </Board>
    }
}

#[component]
fn Network(kind: Kind) -> impl IntoView {
    let s = sample(kind);
    let sub = match kind {
        Kind::Agent => "agent",
        Kind::Plan => "plan · 3 steps",
        Kind::Tool => "tool · github",
    };
    let states = [
        ItemState::Default,
        ItemState::Hover,
        ItemState::Selected,
        ItemState::Focus,
        ItemState::Draft,
        ItemState::Queued,
        ItemState::Stub,
        ItemState::Testing,
        ItemState::Ready,
        ItemState::Failed,
        ItemState::Missing,
        ItemState::Disabled,
    ];
    let edges = match kind {
        Kind::Agent => vec![
            Edge::Handoff,
            Edge::Subagent,
            Edge::TransferBack,
            Edge::Uses,
        ],
        Kind::Plan => vec![Edge::Uses, Edge::StepOrder],
        Kind::Tool => vec![Edge::Uses],
    };
    view! {
        <Board title=format!("{} · network", kind.label())>
            <Spec caption="node · default hover selected focus draft queued stub testing ready failed missing disabled · long name">
                <div class="gallery-canvas">
                    {states.into_iter().map(|state| view! { <Node kind name=s.short sub state /> }).collect_view()}
                    <Node kind name=LONG_NAME sub />
                </div>
            </Spec>
            <Spec caption="edges">
                <EdgeLegend edges />
            </Spec>
        </Board>
    }
}
