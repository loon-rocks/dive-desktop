use super::chip::Chip;
use super::icons::TypeIcon;
use super::link::opener;
use super::Kind;
use leptos::prelude::*;
use loon_dive_ipc::{UsedBy, User, Via};

fn users(used: UsedBy) -> impl Iterator<Item = (Kind, User)> {
    used.agents
        .into_iter()
        .map(|user| (Kind::Agent, user))
        .chain(used.plans.into_iter().map(|user| (Kind::Plan, user)))
}

fn via_tag(via: Via) -> impl IntoView {
    match via.pattern {
        Some(pattern) => view! {
            <span class="ds-via pattern" title=format!("matched by {pattern}")>{format!("{} \u{b7} {pattern}", via.label)}</span>
        }
        .into_any(),
        None => view! { <span class="ds-via">{via.label}</span> }.into_any(),
    }
}

#[component]
pub fn UsedByRow(kind: Kind, user: User, #[prop(optional)] cant_run: bool) -> impl IntoView {
    let name = user.name.clone();
    let inner = view! {
        <TypeIcon kind size=12 />
        <span class="ds-name" title=name.clone()>{name.clone()}</span>
        <span class="ds-vias">
            {cant_run.then(|| view! { <super::missing::CantRunTag /> })}
            {user.via.into_iter().map(via_tag).collect_view()}
        </span>
    };
    let class = format!("ds-used-by-row {}", kind.class());
    match opener() {
        Some(open) => view! {
            <button
                type="button"
                class=class
                title=format!("Open {} {}", kind.label().to_lowercase(), name)
                on:click=move |_| open.0.run((kind, name.clone()))
            >
                {inner}
            </button>
        }
        .into_any(),
        None => view! { <div class=class>{inner}</div> }.into_any(),
    }
}

#[component]
pub fn UsedBySection(
    used: UsedBy,
    #[prop(optional)] cant_run: Vec<(Kind, String)>,
) -> impl IntoView {
    let heading = match used.len() {
        0 => "Used by".to_string(),
        n => format!("Used by \u{b7} {n}"),
    };
    view! {
        <section class="overview-section">
            <h2 class="page-section">{heading}</h2>
            {if used.is_empty() {
                view! { <p class="tool-none">"No agent or plan uses it yet."</p> }.into_any()
            } else {
                view! {
                    <div class="ds-used-by">
                        {users(used).map(|(kind, user)| {
                            let cant_run = cant_run.iter().any(|(k, name)| *k == kind && *name == user.name);
                            view! { <UsedByRow kind user cant_run /> }
                        }).collect_view()}
                    </div>
                }
                .into_any()
            }}
        </section>
    }
}

#[component]
pub fn UsedByChips(used: UsedBy) -> impl IntoView {
    if used.is_empty() {
        return view! { <span class="tool-none">"\u{2014}"</span> }.into_any();
    }
    view! {
        <span class="chips">
            {users(used).map(|(kind, user)| view! { <Chip kind name=user.name /> }).collect_view()}
        </span>
    }
    .into_any()
}
