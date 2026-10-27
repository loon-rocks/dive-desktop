use super::button::{Button, Variant};
use super::icons::{Tone, TypeIcon};
use super::Kind;
use leptos::prelude::*;

pub fn intro_copy(kind: Kind) -> (&'static str, &'static str, &'static str) {
    match kind {
        Kind::Agent => (
            "Agents",
            "An agent is a model with instructions and tools that you talk to in a chat. It decides what to do at each turn.",
            "Create an agent",
        ),
        Kind::Plan => (
            "Plans",
            "A plan is a fixed set of steps that runs the same way every time. Steps call models, tools and agents and pass their results along.",
            "Create a plan",
        ),
        Kind::Tool => (
            "Tools",
            "A tool is an action agents and plans can take, like fetching a page or running a command. Build your own or connect a server.",
            "Create a tool",
        ),
    }
}

pub fn browse_label(kind: Kind, builtin: usize) -> Option<String> {
    let noun = match (kind, builtin) {
        (_, 0) => return None,
        (Kind::Agent, 1) => "agent",
        (Kind::Plan, 1) => "plan",
        (Kind::Tool, 1) => "tool",
        (Kind::Agent, _) => "agents",
        (Kind::Plan, _) => "plans",
        (Kind::Tool, _) => "tools",
    };
    Some(format!("browse the {builtin} built-in {noun}"))
}

#[component]
pub fn SectionIntro(
    kind: Kind,
    #[prop(into)] builtin: Signal<usize>,
    create: Callback<()>,
    browse: Callback<()>,
) -> impl IntoView {
    let (title, intro, action) = intro_copy(kind);
    view! {
        <div class="ds-intro">
            <span class=format!("ds-intro-badge {}", kind.class())>
                <TypeIcon kind size=18 tone=Tone::OnFill />
            </span>
            <h1>{title}</h1>
            <p>{intro}</p>
            <Button variant=Variant::Primary on_click=create>{action}</Button>
            {move || browse_label(kind, builtin.get()).map(|label| view! {
                <span class="ds-intro-browse">
                    "or "
                    <button type="button" on:click=move |_| browse.run(())>{label}</button>
                </span>
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browse_link_counts_the_built_ins_and_hides_when_there_are_none() {
        assert_eq!(browse_label(Kind::Agent, 0), None);
        assert_eq!(
            browse_label(Kind::Plan, 1).as_deref(),
            Some("browse the 1 built-in plan")
        );
        assert_eq!(
            browse_label(Kind::Tool, 12).as_deref(),
            Some("browse the 12 built-in tools")
        );
    }

    #[test]
    fn every_kind_has_a_title_an_intro_and_a_create_action() {
        for kind in Kind::ALL {
            let (title, intro, action) = intro_copy(kind);
            assert!(!title.is_empty() && !intro.is_empty());
            assert!(action.starts_with("Create a"));
        }
    }
}
