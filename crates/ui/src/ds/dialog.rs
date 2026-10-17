use super::button::{Button, Variant};
use leptos::prelude::*;

#[component]
pub fn ConfirmDialog(
    open: RwSignal<bool>,
    #[prop(into)] title: Signal<String>,
    #[prop(into)] detail: Signal<String>,
    #[prop(into)] confirm: String,
    on_confirm: Callback<()>,
) -> impl IntoView {
    let close = move || open.set(false);
    let confirm = StoredValue::new(confirm);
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
                    <div class="ds-dialog-actions">
                        <Button variant=Variant::Ghost on_click=Callback::new(move |_| close())>"Cancel"</Button>
                        <Button
                            variant=Variant::Danger
                            on_click=Callback::new(move |_| {
                                close();
                                on_confirm.run(());
                            })
                        >
                            {confirm.get_value()}
                        </Button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
