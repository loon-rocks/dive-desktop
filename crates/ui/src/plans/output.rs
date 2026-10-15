use super::shapes::{Field, OutRow, OutValue, Reader, Shape, Source, Use};
use leptos::prelude::*;
use std::collections::HashMap;

pub fn ref_count(n: usize) -> String {
    match n {
        1 => "1 ref".to_string(),
        n => format!("{n} refs"),
    }
}

#[derive(Clone, Copy)]
pub struct StepNotes(pub StoredValue<HashMap<String, String>>);

const PLAN_ICON: &str = "M6.5 9v3.5a2 2 0 0 0 2 2h9V15";

fn note(reader: &Reader) -> String {
    match reader {
        Reader::Step(id) => use_context::<StepNotes>()
            .and_then(|StepNotes(notes)| notes.with_value(|n| n.get(id).cloned()))
            .unwrap_or_default(),
        Reader::Output(_) => "plan output".to_string(),
        Reader::Plan { plan, .. } => plan.clone(),
    }
}

type Placed = (Reader, String);

fn reader_chip(
    reader: Reader,
    title: String,
    compact: bool,
    on_reader: Callback<Reader>,
) -> AnyView {
    let body = match &reader {
        Reader::Output(_) if compact => view! {
            <svg width="11" height="11" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <rect x="2.5" y="2.5" width="8" height="6.5" rx="1.5"></rect>
                <rect x="13.5" y="15" width="8" height="6.5" rx="1.5"></rect>
                <path d=PLAN_ICON fill="none" stroke="currentColor" stroke-width="2.2"></path>
            </svg>
        }
        .into_any(),
        Reader::Output(key) => view! { <span>{format!("output.{key}")}</span> }.into_any(),
        Reader::Step(id) => view! { <span>{id.clone()}</span> }.into_any(),
        Reader::Plan { step, .. } => view! { <span>{step.clone()}</span> }.into_any(),
    };
    let class = match (&reader, compact) {
        (Reader::Output(_), true) => "shape-ref plan-output icon",
        (Reader::Output(_), false) => "shape-ref plan-output",
        _ => "shape-ref",
    };
    view! {
        <button type="button" class=class title=title.clone() aria-label=title on:click=move |event| {
            event.stop_propagation();
            on_reader.run(reader.clone());
        }>
            {body}
        </button>
    }
    .into_any()
}

fn everywhere(field: &Field) -> Vec<Placed> {
    field
        .readers()
        .into_iter()
        .map(|r| {
            let at = field.places(&r).join(", ");
            (r, at)
        })
        .collect()
}

fn here(field: &Field, readers: Vec<Reader>) -> Vec<Placed> {
    readers
        .into_iter()
        .map(|r| {
            let at = field.own_places(&r).join(", ");
            (r, at)
        })
        .collect()
}

fn merged(entries: &[Placed]) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::new();
    for (reader, at) in entries {
        match out.iter_mut().find(|(r, _)| r == reader) {
            Some((_, places)) => {
                places.push_str(", ");
                places.push_str(at);
            }
            None => out.push((reader.clone(), at.clone())),
        }
    }
    out
}

fn chips(readers: Vec<Placed>, on_reader: Callback<Reader>) -> AnyView {
    if readers.len() <= 2 {
        return view! {
            <span class="shape-refs">
                {readers.into_iter().map(|(r, at)| reader_chip(r, at, true, on_reader)).collect_view()}
            </span>
        }
        .into_any();
    }
    let open = RwSignal::new(false);
    let (first, first_at) = readers[0].clone();
    let more = readers.len() - 1;
    let all = readers.clone();
    view! {
        <span class="shape-refs">
            {reader_chip(first, first_at, true, on_reader)}
            <button
                type="button"
                class="shape-more"
                aria-expanded=move || open.get().to_string()
                aria-label=format!("Show all {} references", readers.len())
                on:click=move |event| {
                    event.stop_propagation();
                    open.update(|o| *o = !*o);
                }
            >
                {format!("+{more}")}
            </button>
            <Show when=move || open.get()>
                <div class="shape-pop-backdrop" on:click=move |event| {
                    event.stop_propagation();
                    open.set(false);
                }></div>
                <div class="shape-pop" role="dialog" aria-label="References" on:click=|event| event.stop_propagation()>
                    <span class="shape-pop-title">{format!("Read by {}", all.len())}</span>
                    <ul>
                        {all.iter().cloned().map(|(reader, at)| {
                            let text = note(&reader);
                            view! {
                                <li>{reader_chip(reader, at, false, on_reader)}<span class="shape-reader-note">{text}</span></li>
                            }
                        }).collect_view()}
                    </ul>
                </div>
            </Show>
        </span>
    }
    .into_any()
}

fn own_refs(field: &Field, on_reader: Callback<Reader>) -> AnyView {
    if field.children.is_empty() {
        return chips(everywhere(field), on_reader);
    }
    let each = field.own(Use::Each);
    let whole = field.own(Use::Whole);
    view! {
        <span class="shape-refs">
            {(!each.is_empty()).then(|| view! { <span class="shape-use">{if field.array { "each item" } else { "each" }}</span>{chips(here(field, each), on_reader)} })}
            {(!whole.is_empty()).then(|| view! { <span class="shape-use">"whole value"</span>{chips(here(field, whole), on_reader)} })}
        </span>
    }
    .into_any()
}

fn name_and_type(field: &Field) -> AnyView {
    let used = !field.readers().is_empty();
    view! {
        <span class="shape-name-type">
            <span class="shape-name" class:used=used>{field.name.clone()}</span>
            <span class="shape-type" class:guessed=field.guessed>{field.typ.clone()}</span>
        </span>
    }
    .into_any()
}

fn leaf(field: Field, depth: usize, on_reader: Callback<Reader>) -> AnyView {
    view! {
        <div class="shape-row leaf" style=format!("--depth: {depth}") title=field.description.clone()>
            <span class="shape-chevron" aria-hidden="true"></span>
            {name_and_type(&field)}
            {chips(everywhere(&field), on_reader)}
        </div>
    }
    .into_any()
}

fn row(
    field: Field,
    depth: usize,
    path: String,
    expand: &[String],
    on_reader: Callback<Reader>,
) -> AnyView {
    if field.children.is_empty() {
        return leaf(field, depth, on_reader);
    }
    let open = RwSignal::new(expand.contains(&path));
    let expand = expand.to_vec();
    let readers = field.readers().len();
    let head = field.clone();
    let body = field.clone();
    view! {
        <div class="shape-field" class:open=move || open.get()>
            <button
                type="button"
                class="shape-row"
                style=format!("--depth: {depth}")
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <span class="shape-chevron" aria-hidden="true">
                    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d=move || if open.get() { "M6 9l6 6 6-6" } else { "M9 6l6 6-6 6" }></path>
                    </svg>
                </span>
                {name_and_type(&head)}
                {move || if open.get() {
                    own_refs(&head, on_reader)
                } else if readers > 0 {
                    view! { <span class="shape-count">{ref_count(readers)}</span> }.into_any()
                } else {
                    ().into_any()
                }}
            </button>
            {move || open.get().then(|| {
                let body = body.clone();
                view! {
                    <div class="shape-open" style=format!("--depth: {depth}")>
                        {(!body.description.is_empty()).then(|| view! {
                            <p class="shape-description" style=format!("--depth: {depth}")>{body.description.clone()}</p>
                        })}
                        {body.children.into_iter().map(|child| {
                            let child_path = format!("{path}.{}", child.name);
                            row(child, depth + 1, child_path, &expand, on_reader)
                        }).collect_view()}
                    </div>
                }
            })}
        </div>
    }
    .into_any()
}

pub fn plans_reading(shape: &Shape) -> Vec<String> {
    let mut readers: Vec<Reader> = shape.whole.iter().map(|(r, _)| r.clone()).collect();
    for field in &shape.fields {
        readers.extend(field.readers());
    }
    let mut plans = Vec::new();
    for reader in readers {
        if let Reader::Plan { plan, .. } = reader {
            if !plans.contains(&plan) {
                plans.push(plan);
            }
        }
    }
    plans
}

#[component]
pub fn OutputSection(
    shape: Shape,
    on_reader: Callback<Reader>,
    #[prop(optional)] expand: Vec<String>,
    #[prop(optional)] steps: HashMap<String, String>,
) -> impl IntoView {
    provide_context(StepNotes(StoredValue::new(steps)));
    let example_open = RwSignal::new(false);
    let tag = shape.source.label();
    let meta = match shape.source {
        Source::Recorded(seen) => Some(format!(
            "seen in {seen} run{}",
            if seen == 1 { "" } else { "s" }
        )),
        _ => None,
    };
    let tag_class = match shape.source {
        Source::Declared => "shape-tag declared",
        Source::Recorded(_) => "shape-tag recorded",
        Source::Builtin => "shape-tag builtin",
        _ => "shape-tag unverified",
    };
    let plans = plans_reading(&shape);
    let example = shape
        .example
        .as_ref()
        .and_then(|value| serde_json::to_string_pretty(value).ok());
    let body = match shape.source {
        Source::Ends => view! {
            <p class="shape-note">"Ends the plan when it fires, so nothing reads its output."</p>
        }
        .into_any(),
        Source::Unknown => view! {
            <p class="shape-empty">"No shape yet. Run the plan once to record one."</p>
        }
        .into_any(),
        _ => view! {
            {(!plans.is_empty()).then(|| view! {
                <p class="shape-note">"Read in "{plans.join(", ")}</p>
            })}
            {(!shape.whole.is_empty()).then(|| view! {
                <div class="shape-whole"><span class="shape-use">"whole output"</span>{chips(merged(&shape.whole), on_reader)}</div>
            })}
            {(!shape.fields.is_empty()).then(|| view! {
                <div class="shape-tree">
                    {shape.fields.clone().into_iter().map(|field| {
                            let path = field.name.clone();
                            row(field, 0, path, &expand, on_reader)
                        }).collect_view()}
                </div>
            })}
            {(shape.source == Source::Unverified).then(|| view! {
                <p class="shape-note">"Guessed from the templates that read this step. Run the plan once to record the real shape."</p>
            })}
            {example.map(|text| view! {
                <button type="button" class="shape-example-toggle" aria-expanded=move || example_open.get().to_string() on:click=move |_| example_open.update(|o| *o = !*o)>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d=move || if example_open.get() { "M6 9l6 6 6-6" } else { "M9 6l6 6-6 6" }></path>
                    </svg>
                    {move || if example_open.get() { "Hide example output" } else { "Show example output" }}
                </button>
                <Show when=move || example_open.get()>
                    <pre class="yaml">{text.clone()}</pre>
                </Show>
            })}
        }
        .into_any(),
    };
    view! {
        <section class="shape-section">
            <div class="shape-head">
                <h3>"Output"</h3>
                {(!tag.is_empty()).then(|| view! { <span class=tag_class>{tag}</span> })}
                {meta.map(|m| view! { <span class="shape-meta">{m}</span> })}
            </div>
            {body}
        </section>
    }
}

#[component]
pub fn InputList(shape: Shape, on_reader: Callback<Reader>) -> impl IntoView {
    if shape.fields.is_empty() {
        return view! { <p class="shape-note">"This plan takes no inputs."</p> }.into_any();
    }
    view! {
        <div class="shape-tree">
            {shape.fields.into_iter().map(|field| {
                let used = !field.readers().is_empty();
                view! {
                    <div class="input-field">
                        <div class="shape-row leaf">
                            <span class="shape-chevron" aria-hidden="true"></span>
                            <span class="shape-name-type">
                                <span class="shape-name" class:used=used>{field.name.clone()}</span>
                                <span class="shape-type">{field.typ.clone()}</span>
                                {field.required.then(|| view! { <span class="input-badge required">"required"</span> })}
                                {field.default.clone().map(|d| view! { <span class="input-badge">{format!("default {d}")}</span> })}
                            </span>
                            {chips(everywhere(&field), on_reader)}
                        </div>
                        {(!field.description.is_empty()).then(|| view! {
                            <p class="input-description">{field.description.clone()}</p>
                        })}
                    </div>
                }
            }).collect_view()}
        </div>
    }
    .into_any()
}

pub fn finish_note(mode: &str) -> &'static str {
    match mode {
        "output" => "Returns these fields as JSON.",
        "solver" => "A model writes the answer from this data.",
        _ => "Returns nothing; the plan runs for what its steps do.",
    }
}

#[component]
pub fn OutputMap(rows: Vec<OutRow>, mode: String, on_ref: Callback<String>) -> impl IntoView {
    view! {
        <p class="shape-note">{finish_note(&mode)}</p>
        {(!rows.is_empty()).then(|| view! {
            <div class="shape-tree">
                {rows.into_iter().map(|row| {
                    let value = match row.value {
                        OutValue::Ref(reference) => {
                            let target = reference.clone();
                            let class = if reference.starts_with("input.") { "shape-ref input-ref" } else { "shape-ref" };
                            view! {
                                <button type="button" class=class title=reference.clone() on:click=move |_| on_ref.run(target.clone())>{reference.clone()}</button>
                            }
                            .into_any()
                        }
                        OutValue::Literal(text) => view! { <code class="output-literal">{text}</code> }.into_any(),
                        OutValue::Template(refs) => view! {
                            <span class="shape-refs">
                                <span class="shape-use">"text with"</span>
                                {refs.into_iter().map(|reference| {
                                    let target = reference.clone();
                                    view! { <button type="button" class="shape-ref" title=reference.clone() on:click=move |_| on_ref.run(target.clone())>{reference.clone()}</button> }
                                }).collect_view()}
                            </span>
                        }
                        .into_any(),
                    };
                    view! {
                        <div class="shape-row leaf">
                            <span class="shape-chevron" aria-hidden="true"></span>
                            <span class="shape-name-type">
                                <span class="shape-name used">{row.name.clone()}</span>
                                <span class="shape-type">{row.typ.clone()}</span>
                            </span>
                            <span class="shape-refs">{value}</span>
                        </div>
                    }
                }).collect_view()}
            </div>
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ref_counts_read_naturally() {
        assert_eq!(ref_count(1), "1 ref");
        assert_eq!(ref_count(3), "3 refs");
    }
}
