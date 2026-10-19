use super::button::{Button, Variant};
use leptos::prelude::*;

#[component]
pub fn ConfirmDialog(
    open: RwSignal<bool>,
    #[prop(into)] title: Signal<String>,
    #[prop(into)] detail: Signal<String>,
    #[prop(into)] confirm: Signal<String>,
    on_confirm: Callback<()>,
    #[prop(optional, into)] list_label: Signal<String>,
    #[prop(optional, into)] list: Signal<Vec<String>>,
) -> impl IntoView {
    let close = move || open.set(false);
    view! {
        <Show when=move || open.get()>
            <div class="ds-scrim" on:click=move |_| close()>
                <div
                    class="ds-dialog"
                    role="alertdialog"
                    aria-modal="true"
                    aria-labelledby="ds-dialog-title"
                    aria-describedby="ds-dialog-detail"
                    on:click=|event| event.stop_propagation()
                    on:keydown=move |event| if event.key() == "Escape" { close() }
                >
                    <h2 id="ds-dialog-title">{move || title.get()}</h2>
                    <p id="ds-dialog-detail">{move || detail.get()}</p>
                    <Show when=move || !list.get().is_empty()>
                        <div class="ds-dialog-list">
                            <span>{move || list_label.get()}</span>
                            <ul>
                                {move || list.get().into_iter().map(|entry| view! { <li>{entry}</li> }).collect_view()}
                            </ul>
                        </div>
                    </Show>
                    <div class="ds-dialog-actions">
                        <Button variant=Variant::Ghost on_click=Callback::new(move |_| close())>"Cancel"</Button>
                        <Button
                            variant=Variant::Danger
                            on_click=Callback::new(move |_| {
                                close();
                                on_confirm.run(());
                            })
                        >
                            {move || confirm.get()}
                        </Button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
