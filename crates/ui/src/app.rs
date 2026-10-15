use crate::section::Section;
use crate::shell::nav::Nav;
use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    let current = RwSignal::new(Section::default());
    view! {
        <div class="shell">
            <Nav current />
            <main class="main">
                <div class="placeholder">
                    <h1>{move || current.get().label()}</h1>
                    <span>{move || current.get().summary()}</span>
                </div>
            </main>
        </div>
    }
}
