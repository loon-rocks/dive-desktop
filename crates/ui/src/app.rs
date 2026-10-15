use crate::ipc;
use crate::section::Section;
use crate::shell::nav::Nav;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{WorkspaceState, WorkspaceStatus};

#[component]
pub fn App() -> impl IntoView {
    let current = RwSignal::new(Section::default());
    let workspace = RwSignal::new(None::<WorkspaceState>);
    spawn_local(async move {
        if let Ok(state) = ipc::workspace_state().await {
            workspace.set(Some(state));
        }
    });
    let problems = move || match workspace.get().map(|state| state.status) {
        Some(WorkspaceStatus::Failed { problems }) => Some(problems),
        _ => None,
    };
    view! {
        <div class="shell">
            <Nav current workspace />
            <main class="main">
                {move || match problems() {
                    Some(problems) => view! { <ConfigProblems problems /> }.into_any(),
                    None => view! {
                        <div class="placeholder">
                            <h1>{move || current.get().label()}</h1>
                            <span>{move || current.get().summary()}</span>
                        </div>
                    }
                    .into_any(),
                }}
            </main>
        </div>
    }
}

#[component]
fn ConfigProblems(problems: Vec<String>) -> impl IntoView {
    view! {
        <section class="problems" aria-labelledby="problems-title">
            <h1 id="problems-title">"This workspace's config doesn't load"</h1>
            <p>"Fix the problem below, then reopen the workspace. "<code>"graph config check"</code>" in this folder reports the same thing."</p>
            <ul>
                {problems.into_iter().map(|problem| view! { <li><code>{problem}</code></li> }).collect_view()}
            </ul>
        </section>
    }
}
