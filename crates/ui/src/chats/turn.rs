use super::markdown;
use crate::ds::chip::Chip;
use crate::ds::icons::{GlyphIcon, TypeIcon};
use crate::ds::identity::Avatar;
use crate::ds::state::Glyph;
use crate::ds::Kind;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::ModelType;
use std::collections::HashSet;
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
    if let Ok(Some(image)) = element.closest(markdown::BLOB_IMAGE) {
        if let Some(blob) = image.get_attribute("data-blob") {
            spawn_local(async move {
                let _ = ipc::open_file(&blob).await;
            });
        }
        return;
    }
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

#[derive(Clone, Copy)]
pub struct OpenGroups(pub RwSignal<HashSet<String>>);

pub struct GroupRow {
    pub view: AnyView,
    pub running: bool,
    pub failed: bool,
    pub ms: Option<u64>,
}

pub struct GroupSummary {
    pub label: String,
    pub took: String,
}

pub struct Folded {
    pub completed: usize,
    pub failed: usize,
    pub ms: Option<u64>,
}

pub fn fold(rows: &[(bool, bool, Option<u64>)]) -> (Vec<usize>, Vec<usize>, Folded) {
    let running = rows.iter().any(|(running, _, _)| *running);
    let (folded, shown): (Vec<usize>, Vec<usize>) = if running {
        (0..rows.len()).partition(|&i| !rows[i].0)
    } else if rows.len() > 1 {
        ((0..rows.len()).collect(), Vec::new())
    } else {
        (Vec::new(), (0..rows.len()).collect())
    };
    let done: Vec<usize> = (0..rows.len()).filter(|&i| !rows[i].0).collect();
    let timed: Vec<u64> = done.iter().filter_map(|&i| rows[i].2).collect();
    let summary = Folded {
        completed: done.len(),
        failed: done.iter().filter(|&&i| rows[i].1).count(),
        ms: (!timed.is_empty()).then(|| timed.iter().sum()),
    };
    if folded.is_empty() {
        (Vec::new(), (0..rows.len()).collect(), summary)
    } else {
        (folded, shown, summary)
    }
}

#[derive(Clone, Copy)]
pub struct Disclosure {
    pub open: Signal<bool>,
    pub toggle: Callback<()>,
}

pub fn disclosure(key: String) -> Disclosure {
    let groups = use_context::<OpenGroups>();
    let local = RwSignal::new(false);
    let watched = key.clone();
    let open = Signal::derive(move || match groups {
        Some(groups) => groups.0.with(|set| set.contains(&watched)),
        None => local.get(),
    });
    let toggle = Callback::new(move |_: ()| match groups {
        Some(groups) => groups.0.update(|set| {
            if !set.remove(&key) {
                set.insert(key.clone());
            }
        }),
        None => local.update(|open| *open = !*open),
    });
    Disclosure { open, toggle }
}

pub fn call_group(key: String, rows: Vec<GroupRow>) -> AnyView {
    call_group_with(key, rows, None)
}

pub fn call_group_with(key: String, rows: Vec<GroupRow>, custom: Option<GroupSummary>) -> AnyView {
    let facts: Vec<(bool, bool, Option<u64>)> = rows
        .iter()
        .map(|row| (row.running, row.failed, row.ms))
        .collect();
    let (folded, _, summary) = fold(&facts);
    let mut folded_views = Vec::new();
    let mut shown_views = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        if folded.contains(&i) {
            folded_views.push(row.view);
        } else {
            shown_views.push(row.view);
        }
    }
    if folded_views.is_empty() {
        return view! { <div class="call-card">{shown_views}</div> }.into_any();
    }
    let Disclosure { open, toggle } = disclosure(key);
    let plain = custom.is_none();
    let (label, took) = match custom {
        Some(custom) => (custom.label, Some(custom.took)),
        None => (
            format!(
                "{} completed call{}",
                summary.completed,
                if summary.completed == 1 { "" } else { "s" }
            ),
            summary.ms.map(super::blocks::duration),
        ),
    };
    let known: Vec<u64> = facts.iter().filter_map(|(_, _, ms)| *ms).collect();
    let typical = if known.is_empty() {
        1
    } else {
        (known.iter().sum::<u64>() / known.len() as u64).max(1)
    };
    let strip = facts
        .iter()
        .map(|(running, failed, ms)| {
            let class = if *running {
                "call-strip-seg running"
            } else if *failed {
                "call-strip-seg failed"
            } else {
                "call-strip-seg done"
            };
            let grow = ms.unwrap_or(typical).max(1);
            view! { <span class=class style=format!("flex-grow: {grow}")></span> }
        })
        .collect_view();
    view! {
        <div class="call-card">
            <button type="button" class="call-group" aria-expanded=move || open.get().to_string() on:click=move |_| toggle.run(())>
                <svg class="call-group-chev" class:open=open width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M9 6l6 6-6 6" />
                </svg>
                <span class="call-group-label">{label}</span>
                {plain.then(|| view! { <span class="call-strip" aria-hidden="true">{strip}</span> })}
                {(!plain).then(|| view! { <span class="ds-spacer"></span> })}
                {(summary.failed > 0).then(|| view! { <span class="call-group-failed">{format!("\u{b7} {} failed", summary.failed)}</span> })}
                {took.map(|took| view! { <span class="call-took">{took}</span> })}
            </button>
            <div class="call-group-rows" class:open=open>{folded_views}</div>
            {shown_views}
        </div>
    }
    .into_any()
}

fn fill_images(root: &web_sys::Element) {
    let Ok(found) = root.query_selector_all(markdown::BLOB_IMAGE) else {
        return;
    };
    for index in 0..found.length() {
        let Some(image) = found
            .item(index)
            .and_then(|node| node.dyn_into::<web_sys::Element>().ok())
        else {
            continue;
        };
        if image.has_attribute("src") {
            continue;
        }
        let Some(blob) = image.get_attribute("data-blob") else {
            continue;
        };
        spawn_local(async move {
            match ipc::file_data(&blob).await {
                Ok(url) => {
                    let _ = image.set_attribute("src", &url);
                }
                Err(error) => {
                    let _ = image.set_attribute("title", &error);
                    let _ = image.class_list().add_1("missing");
                }
            }
        });
    }
}

pub fn markdown_view(text: &str) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(root) = node.get() {
            fill_images(&root);
        }
    });
    view! { <div class="markdown" node_ref=node inner_html=markdown::to_html(text) on:click=open_links></div> }
}

pub fn model_row(
    role: String,
    model: String,
    model_type: ModelType,
    detail: String,
    open: Option<AnyView>,
    took: Option<String>,
) -> AnyView {
    let hover = format!("{role} role \u{b7} {model}");
    view! {
        <div class="call-row model">
            <span class="call-status done" title="done" aria-label="done"><GlyphIcon glyph=Glyph::Check /></span>
            <span class="call-name" title=hover>
                <span class=format!("model-mark {}", model_type.class())><crate::ds::icons::ModelIcon kind=model_type /></span>
                {role}
                <span class="call-meta">{detail}</span>
            </span>
            {open}
            {took.map(|took| view! { <span class="call-took">{took}</span> })}
        </div>
    }
    .into_any()
}

pub fn clock(at: i64) -> (String, String) {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at as f64));
    let locale = web_sys::window()
        .and_then(|window| window.navigator().language())
        .unwrap_or_else(|| "en-US".to_string());
    (
        date.to_locale_time_string(&locale).into(),
        date.to_locale_string(&locale, &wasm_bindgen::JsValue::UNDEFINED)
            .into(),
    )
}

pub fn labelled(name: String) -> (Kind, String) {
    crate::ds::link::target(Kind::Tool, &name).unwrap_or((Kind::Tool, name))
}

pub fn calls_label(names: &[String], models: usize) -> String {
    let count = |kind: Kind| {
        names
            .iter()
            .filter(|name| crate::agents::detail::kind_of(name) == kind)
            .count()
    };
    [
        (count(Kind::Plan), "plan", "plans"),
        (count(Kind::Agent), "agent", "agents"),
        (count(Kind::Tool), "tool", "tools"),
        (models, "model call", "model calls"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

pub fn open_call_button(detail: super::CallDetail) -> Option<AnyView> {
    let opener = use_context::<super::CallOpener>()?;
    if !detail.shows_anything() {
        return None;
    }
    let failed = detail.failed;
    let label = if failed {
        "Show error and input"
    } else if detail.input.is_empty() {
        "Show details"
    } else {
        "Show input"
    };
    let id = detail.id.clone();
    let pressed = move || opener.current.get().as_deref() == Some(id.as_str());
    Some(
        view! {
            <button
                type="button"
                class="call-open"
                class:failed=failed
                aria-label=label
                title=label
                aria-pressed=move || pressed().to_string()
                on:click=move |event| {
                    event.stop_propagation();
                    opener.open.run(detail.clone());
                }
                on:keydown=|event| event.stop_propagation()
            >
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="3" y="4" width="18" height="16" rx="2"></rect>
                    <path d="M15 4v16"></path>
                    <path d="M15.9 5h4.2v14h-4.2z" fill="currentColor" stroke="none"></path>
                </svg>
            </button>
        }
        .into_any(),
    )
}

pub fn tool_row(
    name: String,
    glyph: Option<Glyph>,
    class: &'static str,
    label: &'static str,
    open: Option<AnyView>,
    took: Option<String>,
) -> AnyView {
    let (kind, name) = labelled(name);
    view! {
        <div class="call-row">
            <span class=class title=label aria-label=label>{glyph.map(|glyph| view! { <GlyphIcon glyph /> })}</span>
            <span class="call-name">
                <TypeIcon kind size=12 />
                {name}
            </span>
            {open}
            {took.map(|took| view! { <span class="call-took">{took}</span> })}
        </div>
    }
    .into_any()
}

pub fn nested_tool_row(
    key: String,
    name: String,
    failed: bool,
    calls: usize,
    took: Option<String>,
    open_call: Option<AnyView>,
    children: Vec<AnyView>,
) -> AnyView {
    let Disclosure { open, toggle } = disclosure(key);
    let (kind, name) = labelled(name);
    let (glyph, class, label) = if failed {
        (Glyph::Cross, "call-status failed", "failed")
    } else {
        (Glyph::Check, "call-status done", "done")
    };
    view! {
        <div class="call-nest">
            <div class="call-row call-nest-head" on:click=move |_| toggle.run(())>
                <span class=class title=label aria-label=label><GlyphIcon glyph /></span>
                <button
                    type="button"
                    class="call-name call-nest-toggle"
                    aria-expanded=move || open.get().to_string()
                    on:click=move |event| {
                        event.stop_propagation();
                        toggle.run(());
                    }
                >
                    <svg class="call-group-chev" class:open=open width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M9 6l6 6-6 6" />
                    </svg>
                    <TypeIcon kind size=12 />
                    {name}
                    <span class="call-meta">{format!("{calls} call{}", if calls == 1 { "" } else { "s" })}</span>
                </button>
                {open_call}
                {took.map(|took| view! { <span class="call-took">{took}</span> })}
            </div>
            <div class="call-nest-rows" class:open=open>{children}</div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_agents_are_counted_as_themselves() {
        let names = [
            "plan__search",
            "agent__reviewer",
            "github__tool__git_log",
            "user__x",
        ]
        .map(String::from);
        assert_eq!(
            calls_label(&names, 2),
            "1 plan \u{b7} 1 agent \u{b7} 2 tools \u{b7} 2 model calls"
        );
        assert_eq!(calls_label(&names[2..3], 0), "1 tool");
        assert_eq!(
            labelled("plan__search".into()),
            (Kind::Plan, "search".into())
        );
    }

    #[test]
    fn a_finished_group_folds_every_call() {
        let rows = [
            (false, false, Some(1900)),
            (false, true, Some(200)),
            (false, false, Some(500)),
        ];
        let (folded, shown, summary) = fold(&rows);
        assert_eq!(folded, vec![0, 1, 2]);
        assert!(shown.is_empty());
        assert_eq!(summary.completed, 3);
        assert_eq!(summary.failed, 1);
        assert_eq!(summary.ms, Some(2600));
    }

    #[test]
    fn running_calls_keep_their_rows_and_completed_ones_fold() {
        let rows = [
            (false, false, None),
            (true, false, None),
            (false, false, None),
            (true, false, None),
        ];
        let (folded, shown, summary) = fold(&rows);
        assert_eq!(folded, vec![0, 2]);
        assert_eq!(shown, vec![1, 3]);
        assert_eq!(summary.completed, 2);
        assert_eq!(summary.ms, None);
    }

    #[test]
    fn a_lone_call_or_lone_running_calls_show_without_a_group() {
        assert_eq!(fold(&[(false, false, None)]).0, Vec::<usize>::new());
        let (folded, shown, _) = fold(&[(true, false, None), (true, false, None)]);
        assert!(folded.is_empty());
        assert_eq!(shown, vec![0, 1]);
    }
}
