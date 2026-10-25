use super::follow::Follow;
use super::thread::ThreadEntries;
use crate::ds::button::{Button, Variant};
use crate::ds::chip::Chip;
use crate::ds::Kind;
use crate::shell::transcript::Transcript;
use leptos::prelude::*;
use loon_dive_ipc::ThreadView;

#[component]
pub fn ChatHead(
    #[prop(into)] title: Signal<String>,
    #[prop(into)] route: Signal<Option<(String, String)>>,
    #[prop(into)] deletable: Signal<bool>,
    on_delete: Callback<()>,
    #[prop(optional, into)] source: Option<Signal<Option<(String, String)>>>,
    #[prop(optional)] open_source: Option<Callback<String>>,
) -> impl IntoView {
    let source = move || source.and_then(|source| source.get());
    view! {
        <header class="chat-head">
            <div class="chat-head-title">
                <h1 title=move || title.get()>{move || title.get()}</h1>
                {move || route.get().map(|(owner, active)| view! {
                    <span class="chat-route">
                        {(!owner.is_empty() && owner != active).then(|| view! {
                            <Chip kind=Kind::Agent name=owner />
                            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-label="handed off to"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                        })}
                        <Chip kind=Kind::Agent name=active />
                    </span>
                })}
                {move || source().map(|(id, title)| view! {
                    <button
                        type="button"
                        class="chat-source"
                        title=format!("Open \u{201c}{title}\u{201d}")
                        on:click=move |_| if let Some(open) = open_source { open.run(id.clone()) }
                    >
                        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"></path><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"></path></svg>
                        <span class="chat-source-text">{format!("From \u{201c}{title}\u{201d}")}</span>
                    </button>
                })}
            </div>
            <Show when=move || deletable.get()>
                <Button variant=Variant::Ghost on_click=on_delete>"Delete"</Button>
            </Show>
        </header>
    }
}

#[component]
pub fn Conversation(
    follow: Follow,
    #[prop(into)] view: Signal<Option<ThreadView>>,
    #[prop(into)] pending: Signal<Option<String>>,
    #[prop(optional, into)] pending_images: Option<Signal<Vec<String>>>,
    #[prop(into)] live: Signal<Option<Transcript>>,
    #[prop(into)] author: Signal<String>,
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="chat-scroll" node_ref=follow.node on:scroll=move |_| follow.scrolled()>
            <div class="chat-entries">
                {match pending_images {
                    Some(pending_images) => view! { <ThreadEntries view pending live author pending_images /> }.into_any(),
                    None => view! { <ThreadEntries view pending live author /> }.into_any(),
                }}
                {children.map(|children| children())}
                {move || error.get().map(|problem| view! { <p class="run-error">{problem}</p> })}
            </div>
        </div>
    }
}

#[component]
pub fn MessageInput(
    draft: RwSignal<String>,
    #[prop(into)] placeholder: Signal<String>,
    send: Callback<()>,
    #[prop(default = 2)] rows: u32,
    #[prop(default = None)] id: Option<&'static str>,
) -> impl IntoView {
    view! {
        <textarea
            id=id
            rows=rows
            aria-label="Message"
            placeholder=move || placeholder.get()
            prop:value=move || draft.get()
            on:input=move |event| draft.set(event_target_value(&event))
            on:keydown=move |event| {
                if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                    event.prevent_default();
                    send.run(());
                }
            }
        ></textarea>
    }
}

#[component]
pub fn SendButton() -> impl IntoView {
    view! {
        <button type="submit" class="composer-send" aria-label="Send" title="Send (Enter)">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
        </button>
    }
}

const IMAGE_TYPES: &str = "image/png,image/jpeg,image/gif,image/webp";

fn files_of(list: Option<web_sys::FileList>) -> Vec<web_sys::File> {
    list.map(|list| {
        (0..list.length())
            .filter_map(|index| list.item(index))
            .collect()
    })
    .unwrap_or_default()
}

fn fit(textarea: &web_sys::HtmlTextAreaElement) {
    let style = web_sys::HtmlElement::style(textarea);
    let _ = style.set_property("height", "auto");
    let _ = style.set_property("height", &format!("{}px", textarea.scroll_height()));
}

#[component]
pub fn ComposerField(
    state: super::ChatState,
    #[prop(into)] placeholder: Signal<String>,
    #[prop(optional)] input_id: Option<&'static str>,
    #[prop(optional)] stoppable: bool,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let input = NodeRef::<leptos::html::Textarea>::new();
    let picker = NodeRef::<leptos::html::Input>::new();
    let menu = RwSignal::new(false);
    let dragging = RwSignal::new(false);
    Effect::new(move |_| {
        state.draft.track();
        if let Some(textarea) = input.get() {
            fit(&textarea);
        }
    });
    let send = Callback::new(move |_: ()| state.send());
    let running = move || stoppable && state.sending.get();
    let busy = move || state.attaching.get() > 0;
    let empty = move || {
        state.draft.with(|draft| draft.trim().is_empty()) && state.attached.with(Vec::is_empty)
    };
    view! {
        <form
            class=format!("composer {class}")
            on:submit=move |event| { event.prevent_default(); send.run(()); }
        >
            <div class="composer-inner">
                {move || state.attach_error.get().map(|problem| view! { <p class="composer-error" role="alert">{problem}</p> })}
                <Show when=move || !state.attached.with(Vec::is_empty) || busy()>
                    <div class="composer-files">
                        {move || state.attached.get().into_iter().map(|image| {
                            let blob = image.blob.clone();
                            let label = format!("Remove {}", image.name);
                            view! {
                                <div class="composer-file">
                                    <crate::ds::file::FileImage blob=image.blob.clone() alt=image.name.clone() class="composer-file-thumb" />
                                    <span class="composer-file-text">
                                        <span class="composer-file-name" title=image.name.clone()>{image.name.clone()}</span>
                                        <span class="composer-file-size">{format!("{}\u{d7}{}", image.width, image.height)}</span>
                                    </span>
                                    <button
                                        type="button"
                                        class="composer-file-remove"
                                        aria-label=label.clone()
                                        title=label
                                        on:click=move |_| state.detach(&blob)
                                    >
                                        <svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m2 2 6 6M8 2 2 8"></path></svg>
                                    </button>
                                </div>
                            }
                        }).collect_view()}
                        {move || (0..state.attaching.get()).map(|_| view! {
                            <div class="composer-file loading" aria-label="Adding image">
                                <span class="composer-file-thumb file-loading"></span>
                                <span class="composer-file-text"><span class="composer-file-size">"Adding\u{2026}"</span></span>
                            </div>
                        }).collect_view()}
                    </div>
                </Show>
                <div
                    class="composer-field"
                    class:dragging=move || dragging.get()
                    on:dragover=move |event: web_sys::DragEvent| { event.prevent_default(); dragging.set(true); }
                    on:dragleave=move |_| dragging.set(false)
                    on:drop=move |event: web_sys::DragEvent| {
                        event.prevent_default();
                        dragging.set(false);
                        state.attach(files_of(event.data_transfer().and_then(|transfer| transfer.files())));
                    }
                >
                    <div class="composer-plus">
                        <button
                            type="button"
                            class="composer-icon"
                            class:open=move || menu.get()
                            aria-label="Add"
                            title="Add"
                            aria-haspopup="menu"
                            aria-expanded=move || menu.get().to_string()
                            on:click=move |_| menu.update(|open| *open = !*open)
                        >
                            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14"></path></svg>
                        </button>
                        <Show when=move || menu.get()>
                            <button type="button" class="composer-scrim" aria-hidden="true" tabindex="-1" on:click=move |_| menu.set(false)></button>
                            <div class="composer-menu" role="menu" on:keydown=move |event: web_sys::KeyboardEvent| if event.key() == "Escape" { menu.set(false) }>
                                <button
                                    type="button"
                                    role="menuitem"
                                    class="composer-menu-item"
                                    autofocus=true
                                    on:click=move |_| {
                                        menu.set(false);
                                        if let Some(picker) = picker.get() {
                                            picker.click();
                                        }
                                    }
                                >
                                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2"></rect><circle cx="9" cy="10" r="2"></circle><path d="m21 16-5-5-9 9"></path></svg>
                                    "Add image"
                                </button>
                            </div>
                        </Show>
                    </div>
                    <textarea
                        id=input_id
                        node_ref=input
                        rows=1
                        aria-label="Message"
                        placeholder=move || placeholder.get()
                        prop:value=move || state.draft.get()
                        on:input=move |event| state.draft.set(event_target_value(&event))
                        on:paste=move |event: web_sys::ClipboardEvent| {
                            let files = files_of(event.clipboard_data().and_then(|data| data.files()));
                            if !files.is_empty() {
                                event.prevent_default();
                                state.attach(files);
                            }
                        }
                        on:keydown=move |event| {
                            if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
                                event.prevent_default();
                                send.run(());
                            }
                        }
                    ></textarea>
                    <Show
                        when=running
                        fallback=move || view! {
                            <button
                                type="submit"
                                class="composer-send"
                                aria-label="Send"
                                title="Send (Enter)"
                                disabled=move || empty() || busy()
                            >
                                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"></path></svg>
                            </button>
                        }
                    >
                        <button
                            type="button"
                            class="composer-send"
                            aria-label="Stop"
                            title="Stop"
                            on:click=move |_| state.stop()
                        >
                            <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="5" width="14" height="14" rx="2" fill="currentColor"></rect></svg>
                        </button>
                    </Show>
                </div>
                <input
                    type="file"
                    node_ref=picker
                    class="visually-hidden"
                    tabindex="-1"
                    aria-hidden="true"
                    accept=IMAGE_TYPES
                    multiple=true
                    on:change=move |event| {
                        let target = event_target::<web_sys::HtmlInputElement>(&event);
                        state.attach(files_of(target.files()));
                        target.set_value("");
                    }
                />
            </div>
        </form>
    }
}
