use super::{requirement_lines, PacksState};
use crate::ds::chip::Chip;
use crate::ds::icons::{GlyphIcon, OfficialBadge};
use crate::ds::state::{Glyph, Status};
use crate::ds::status::StatusLabel;
use crate::ds::Kind;
use leptos::prelude::*;

#[component]
pub fn PackList(state: PacksState) -> impl IntoView {
    view! {
        <div class="side-list">
            <div class="side-group">"Installed"</div>
            {move || {
                let installed = state.installed.get();
                if installed.is_empty() {
                    return view! { <p class="threads-empty">"No packs installed."</p> }.into_any();
                }
                installed.into_iter().map(|pack| {
                    let name = pack.name.clone();
                    let selected = {
                        let name = name.clone();
                        move || state.selected.get().as_deref() == Some(name.as_str())
                    };
                    view! {
                        <button
                            type="button"
                            class="side-row"
                            class:selected=selected
                            title=pack.description.clone()
                            on:click=move |_| state.selected.set(Some(name.clone()))
                        >
                            <svg class="server-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M21 8l-9-5-9 5 9 5 9-5z" /><path d="M3 8v8l9 5 9-5V8" /><path d="M12 13v8" />
                            </svg>
                            <span class="side-name">{pack.name.clone()}</span>
                            {pack.official.then(|| view! { <OfficialBadge /> })}
                            {(!pack.unmet.is_empty()).then(|| view! { <GlyphIcon glyph=Glyph::Warn /> })}
                        </button>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}

#[component]
pub fn PackPage(state: PacksState) -> impl IntoView {
    view! {
        <section class="page" aria-label="Packs">
            {move || match state.current() {
                None => view! {
                    <div class="placeholder">
                        <h1>"Packs"</h1>
                        <span>"No packs installed. In a terminal: "<code>"graph pack add github"</code></span>
                    </div>
                }
                .into_any(),
                Some(pack) => view! {
                    <header class="page-head">
                        <div class="server-head">
                            <h1 class="pack-title">
                                {pack.name.clone()}
                                {pack.official.then(|| view! { <OfficialBadge /> })}
                            </h1>
                            <span class="muted">
                                {format!(
                                    "{} · installed · {}{}",
                                    if pack.official { "Official pack, from the graph-packs registry" } else { "Pack" },
                                    pack.layer,
                                    pack.tag.as_ref().map(|t| format!(" · {}", t.rsplit('/').next().unwrap_or(t))).unwrap_or_default()
                                )}
                            </span>
                        </div>
                        {if pack.modified {
                            view! { <StatusLabel status=Status::Missing text="local edits" /> }.into_any()
                        } else {
                            view! { <StatusLabel status=Status::Ready text="matches packs.lock" /> }.into_any()
                        }}
                    </header>
                    <p class="page-description">{pack.description.clone()}</p>
                    <h2 class="page-section">"Requirements"</h2>
                    <ul class="requirements">
                        {requirement_lines(&pack).into_iter().map(|(met, line)| view! {
                            <li class:unmet=!met>
                                <GlyphIcon glyph=if met { Glyph::Check } else { Glyph::Warn } />
                                {line}
                            </li>
                        }).collect_view()}
                    </ul>
                    {(!pack.unmet.is_empty()).then(|| view! {
                        <ul class="problem-list">{pack.unmet.iter().map(|p| view! { <li>{p.clone()}</li> }).collect_view()}</ul>
                    })}
                    <h2 class="page-section">"Adds"</h2>
                    <div class="chips">
                        {pack.agents.iter().map(|a| view! { <Chip kind=Kind::Agent name=a.clone() /> }).collect_view()}
                        {pack.plans.iter().map(|p| view! { <Chip kind=Kind::Plan name=p.clone() /> }).collect_view()}
                        {pack.tools.iter().map(|t| view! { <Chip kind=Kind::Tool name=t.clone() /> }).collect_view()}
                    </div>
                }
                .into_any(),
            }}
        </section>
    }
}

#[component]
pub fn PackDetail(state: PacksState) -> impl IntoView {
    view! {
        {move || state.current().map(|pack| view! {
            <section class="detail-panel" aria-label="Pack details">
                <h2>"Details"</h2>
                <dl class="facts">
                    <dt>"source"</dt>
                    <dd><code>{pack.git.clone()}</code></dd>
                    <dt>"folder"</dt>
                    <dd><code>{pack.dir.clone()}</code></dd>
                    <dt>"license"</dt>
                    <dd>{pack.license.clone().unwrap_or_else(|| "—".to_string())}</dd>
                    {pack.homepage.clone().map(|h| view! { <dt>"homepage"</dt><dd>{h}</dd> })}
                </dl>
                <p class="hint">"Pack tools are read-only here. Change one by editing its copy in the pack folder."</p>
            </section>
        })}
    }
}
