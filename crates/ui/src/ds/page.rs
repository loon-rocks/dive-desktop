use super::identity::TypeTile;
use super::Kind;
use leptos::prelude::*;

#[derive(Clone)]
pub struct Tab {
    pub label: &'static str,
    pub selected: Signal<bool>,
    pub select: Option<Callback<()>>,
    pub later: bool,
}

impl Tab {
    pub fn new(label: &'static str, selected: Signal<bool>, select: Callback<()>) -> Self {
        Self {
            label,
            selected,
            select: Some(select),
            later: false,
        }
    }

    pub fn later(label: &'static str) -> Self {
        Self {
            label,
            selected: Signal::derive(|| false),
            select: None,
            later: true,
        }
    }
}

#[component]
pub fn ItemHead(
    kind: Kind,
    #[prop(into)] name: String,
    #[prop(into)] tabs_label: String,
    tabs: Vec<Tab>,
    #[prop(optional, into)] description: Option<Signal<Option<String>>>,
    #[prop(optional, into)] warning: Option<Signal<Option<String>>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <header class=format!("item-head {}", kind.class())>
            <div class="item-title">
                <TypeTile kind size=32 />
                <h1 title=name.clone()>{name.clone()}</h1>
                {move || warning.and_then(|warning| warning.get()).map(|text| view! { <span class="item-warning"><span class="item-warning-dot" aria-hidden="true"></span>{text}</span> })}
                <span class="ds-spacer"></span>
                {children.map(|children| children())}
            </div>
            {description.map(|description| move || description.get().map(|text| view! {
                <p class="item-description" title=text.clone()>{text.clone()}</p>
            }))}
            <div class="item-tabs" role="tablist" aria-label=tabs_label>
                {tabs.into_iter().map(|tab| {
                    let selected = tab.selected;
                    if tab.later {
                        view! {
                            <button type="button" role="tab" aria-selected="false" aria-disabled="true" disabled>
                                {format!("{} ", tab.label)}<span>"\u{b7} later"</span>
                            </button>
                        }
                        .into_any()
                    } else {
                        let select = tab.select;
                        view! {
                            <button
                                type="button"
                                role="tab"
                                aria-selected=move || selected.get().to_string()
                                on:click=move |_| {
                                    if let Some(select) = select {
                                        select.run(());
                                    }
                                }
                            >
                                {tab.label}
                            </button>
                        }
                        .into_any()
                    }
                }).collect_view()}
            </div>
        </header>
    }
}
