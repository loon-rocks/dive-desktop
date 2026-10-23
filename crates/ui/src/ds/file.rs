use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::FileView;

#[component]
pub fn FileImage(
    blob: String,
    #[prop(into)] alt: String,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let src = RwSignal::new(None::<String>);
    let failed = RwSignal::new(None::<String>);
    let wanted = blob.clone();
    spawn_local(async move {
        match ipc::file_data(&wanted).await {
            Ok(url) => src.set(Some(url)),
            Err(error) => failed.set(Some(error)),
        }
    });
    move || match (src.get(), failed.get()) {
        (Some(url), _) => view! { <img class=class src=url alt=alt.clone() /> }.into_any(),
        (None, Some(error)) => view! {
            <span class=format!("{class} file-missing") title=error>"Image unavailable"</span>
        }
        .into_any(),
        (None, None) => {
            view! { <span class=format!("{class} file-loading") aria-hidden="true"></span> }
                .into_any()
        }
    }
}

#[derive(Clone, Copy)]
enum Act {
    Open,
    Reveal,
    Copy,
}

fn action(blob: &str, act: Act) -> impl Fn(leptos::ev::MouseEvent) + 'static {
    let blob = blob.to_string();
    move |event: leptos::ev::MouseEvent| {
        event.stop_propagation();
        let blob = blob.clone();
        spawn_local(async move {
            let _ = match act {
                Act::Open => ipc::open_file(&blob).await,
                Act::Reveal => ipc::reveal_file(&blob).await,
                Act::Copy => ipc::copy_file(&blob).await,
            };
        });
    }
}

#[component]
pub fn FileActions(blob: String, image: bool) -> impl IntoView {
    let copy_label = if image { "Copy image" } else { "Copy file" };
    view! {
        <div class="file-actions">
            <button type="button" class="file-action" aria-label="Open in Preview" title="Open in Preview" on:click=action(&blob, Act::Open)>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 4h6v6"></path><path d="M20 4l-9 9"></path><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"></path></svg>
            </button>
            <button type="button" class="file-action" aria-label="Show in Finder" title="Show in Finder" on:click=action(&blob, Act::Reveal)>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"></path></svg>
            </button>
            <button type="button" class="file-action" aria-label=copy_label title=copy_label on:click=action(&blob, Act::Copy)>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2"></rect><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"></path></svg>
            </button>
        </div>
    }
}

#[component]
pub fn CopyText(text: String, #[prop(into)] label: String) -> impl IntoView {
    view! {
        <button
            type="button"
            class="file-action small"
            aria-label=label.clone()
            title=label
            on:click=move |event| {
                event.stop_propagation();
                let text = text.clone();
                spawn_local(async move {
                    let _ = ipc::copy_text(&text).await;
                });
            }
        >
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2"></rect><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"></path></svg>
        </button>
    }
}

#[component]
pub fn FileFigure(file: FileView, #[prop(into)] label: String) -> impl IntoView {
    let image = file.is_image();
    let blob = file.blob.clone();
    let open = {
        let blob = blob.clone();
        move |_| {
            let blob = blob.clone();
            spawn_local(async move {
                let _ = ipc::open_file(&blob).await;
            });
        }
    };
    view! {
        <figure class="file-figure">
            {if image {
                view! {
                    <button type="button" class="file-open" aria-label=format!("Open {label} full size") on:click=open>
                        <FileImage blob=blob.clone() alt=label.clone() class="file-image" />
                    </button>
                }
                .into_any()
            } else {
                view! { <span class="file-kind">{file.mime.clone()}</span> }.into_any()
            }}
            <figcaption class="file-caption">
                <span class="file-summary">{file.summary.clone()}</span>
                <FileActions blob image />
            </figcaption>
        </figure>
    }
}
