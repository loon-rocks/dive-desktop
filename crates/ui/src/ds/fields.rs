use leptos::prelude::*;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldItem {
    pub name: String,
    pub typ: String,
    pub required: bool,
    pub default: Option<String>,
    pub description: String,
    pub muted: bool,
}

#[component]
pub fn FieldList(children: Children) -> impl IntoView {
    view! { <div class="field-list">{children()}</div> }
}

#[component]
pub fn FieldRow(
    field: FieldItem,
    #[prop(optional)] lead: Option<AnyView>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="field-row">
            <div class="field-line">
                {lead}
                <span class="field-name" class:muted=field.muted title=field.name.clone()>{field.name.clone()}</span>
                {(!field.typ.is_empty()).then(|| view! { <span class="field-type">{field.typ.clone()}</span> })}
                {field.required.then(|| view! { <span class="input-badge required">"required"</span> })}
                {field.default.clone().map(|d| view! { <span class="input-badge">{format!("default {d}")}</span> })}
                <span class="ds-spacer"></span>
                {children.map(|children| view! { <span class="field-trailing">{children()}</span> })}
            </div>
            {(!field.description.is_empty()).then(|| view! {
                <p class="field-description">{field.description.clone()}</p>
            })}
        </div>
    }
}
