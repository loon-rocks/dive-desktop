use crate::ipc;
use crate::theme::{self, ThemesState, DERIVED, FIXED};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{is_hex, Settings, Theme, ThemeColors, ThemeMode};

fn pick(settings: RwSignal<Settings>, save: Callback<Settings>, mode: ThemeMode, id: String) {
    let mut next = settings.get_untracked();
    if next.theme_for(mode) != id {
        next.set_theme_for(mode, id);
        save.run(next);
    }
}

fn remember(themes: ThemesState, saved: Theme) {
    themes
        .list
        .update(|list| match list.iter_mut().find(|t| t.id == saved.id) {
            Some(slot) => *slot = saved.clone(),
            None => list.push(saved.clone()),
        });
}

fn persist(themes: ThemesState) {
    let Some(theme) = themes.draft.get_untracked() else {
        return;
    };
    spawn_local(async move {
        match ipc::save_theme(&theme).await {
            Ok(saved) => {
                themes.error.set(None);
                remember(themes, saved);
            }
            Err(problem) => themes.error.set(Some(problem)),
        }
    });
}

fn edit(themes: ThemesState, change: impl FnOnce(&mut Theme)) {
    themes.draft.update(|draft| {
        if let Some(theme) = draft {
            change(theme);
        }
    });
}

fn normal_hex(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let text = if text.starts_with('#') {
        text
    } else {
        format!("#{text}")
    };
    is_hex(&text).then_some(text)
}

#[component]
pub fn ThemePicker(
    mode: ThemeMode,
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
    themes: ThemesState,
) -> impl IntoView {
    let label = match mode {
        ThemeMode::Light => "Light theme",
        ThemeMode::Dark => "Dark theme",
    };
    let current = move || theme::active(&themes.list.get(), &settings.get(), mode).id;
    let new_theme = move |_| {
        let mut copy = theme::active(
            &themes.list.get_untracked(),
            &settings.get_untracked(),
            mode,
        );
        copy.id = String::new();
        copy.name = format!("{} copy", copy.name);
        copy.builtin = false;
        copy.path = None;
        spawn_local(async move {
            match ipc::save_theme(&copy).await {
                Ok(saved) => {
                    themes.error.set(None);
                    remember(themes, saved.clone());
                    pick(settings, save, mode, saved.id.clone());
                    themes.draft.set(Some(saved));
                }
                Err(problem) => themes.error.set(Some(problem)),
            }
        });
    };
    view! {
        <fieldset class="theme-picker">
            <legend>{label}</legend>
            <div class="theme-grid" role="radiogroup" aria-label=label>
                {move || themes.of(mode).into_iter().map(|theme| {
                    let id = theme.id.clone();
                    let checked = {
                        let id = id.clone();
                        move || current() == id
                    };
                    let editing = {
                        let id = id.clone();
                        move || themes.draft.with(|d| d.as_ref().is_some_and(|d| d.id == id))
                    };
                    let builtin = theme.builtin;
                    let chosen = theme.clone();
                    view! {
                        <button
                            type="button"
                            role="radio"
                            class="theme-card"
                            class:editing=editing
                            aria-checked=move || checked().to_string()
                            title=if builtin { "Built-in theme" } else { "Custom theme · click to edit" }
                            on:click=move |_| {
                                pick(settings, save, mode, chosen.id.clone());
                                themes.draft.set((!builtin).then(|| chosen.clone()));
                            }
                        >
                            <Swatch colors=theme.colors.clone() />
                            <span class="theme-card-name">
                                <span>{theme.name.clone()}</span>
                                {(!builtin).then(|| view! { <span class="theme-card-tag">"Custom"</span> })}
                            </span>
                        </button>
                    }
                }).collect_view()}
                <button type="button" class="theme-card new" on:click=new_theme>
                    <span class="theme-new-mark" aria-hidden="true">"+"</span>
                    <span class="theme-card-name">"New theme…"</span>
                </button>
            </div>
        </fieldset>
    }
}

#[component]
fn Swatch(colors: ThemeColors) -> impl IntoView {
    view! {
        <span class="theme-swatch" aria-hidden="true" style=format!("background: {}; border-color: {};", colors.ground, colors.border)>
            <span class="theme-swatch-surface" style=format!("background: {}; border-color: {};", colors.surface, colors.border)>
                <span class="theme-swatch-ink" style=format!("background: {};", colors.ink)></span>
                <span class="theme-swatch-muted" style=format!("background: {};", colors.muted)></span>
                <span class="theme-swatch-accent" style=format!("background: {};", colors.accent)></span>
            </span>
        </span>
    }
}

#[component]
pub fn ThemeEditor(
    themes: ThemesState,
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
) -> impl IntoView {
    let id = Memo::new(move |_| themes.draft.with(|d| d.as_ref().map(|t| t.id.clone())));
    move || {
        id.get()
            .map(|_| view! { <EditorBody themes settings save /> })
    }
}

#[component]
fn EditorBody(
    themes: ThemesState,
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
) -> impl IntoView {
    let read = move |f: fn(&Theme) -> String| {
        move || themes.draft.with(|d| d.as_ref().map(f).unwrap_or_default())
    };
    let mode = themes
        .draft
        .with_untracked(|d| d.as_ref().map(|t| t.mode).unwrap_or_default());
    let confirming = RwSignal::new(false);
    let overrides = move || {
        themes
            .draft
            .with(|d| d.as_ref().map_or(0, |t| t.overrides.len()))
    };
    let remove = move |_| {
        let Some(theme) = themes.draft.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match ipc::delete_theme(&theme.id).await {
                Ok(()) => {
                    themes.list.update(|list| list.retain(|t| t.id != theme.id));
                    if settings.get_untracked().theme_for(theme.mode) == theme.id {
                        pick(
                            settings,
                            save,
                            theme.mode,
                            theme.mode.default_theme().to_string(),
                        );
                    }
                    themes.error.set(None);
                    themes.draft.set(None);
                }
                Err(problem) => themes.error.set(Some(problem)),
            }
        });
    };
    let reveal = move |_| {
        let Some(id) = themes
            .draft
            .with_untracked(|d| d.as_ref().map(|t| t.id.clone()))
        else {
            return;
        };
        spawn_local(async move {
            if let Err(problem) = ipc::reveal_theme(&id).await {
                themes.error.set(Some(problem));
            }
        });
    };
    view! {
        <div class="pm-detail-pane theme-editor">
            <div class="pm-pane-head">
                <span class="pm-pane-title"><h2 class="plain">{read(|t| t.name.clone())}</h2></span>
                <span class="pm-pane-sub">{format!("Custom {} theme · changes save as you go", mode.label())}</span>
            </div>
            <section class="pm-pane-section">
                <label class="pm-field">
                    <span class="pm-field-label">"Name"</span>
                    <input
                        class="pm-input"
                        id="theme-name"
                        prop:value=read(|t| t.name.clone())
                        on:change=move |ev| {
                            let name = event_target_value(&ev);
                            if name.trim().is_empty() {
                                themes.error.set(Some("A theme needs a name.".to_string()));
                                return;
                            }
                            edit(themes, |t| t.name = name.trim().to_string());
                            persist(themes);
                        }
                    />
                </label>
            </section>
            <section class="pm-pane-section">
                <h3>"Colours"</h3>
                <p class="pm-field-note">"Everything else, chips, status labels, dividers and the rest, is derived from these seven."</p>
                <div class="theme-rows">
                    {ThemeColors::NAMES.into_iter().map(|name| view! { <BaseRow themes name /> }).collect_view()}
                </div>
            </section>
            <details class="theme-advanced">
                <summary>
                    "Advanced"
                    {move || (overrides() > 0).then(|| view! { <span class="muted">{format!(" · {} overridden", overrides())}</span> })}
                </summary>
                <p class="pm-field-note">"Override any single token. Cleared tokens go back to their fixed or derived value."</p>
                <h3>"Fixed hues"</h3>
                <div class="theme-rows">
                    {FIXED.into_iter().map(|name| view! { <OverrideRow themes name /> }).collect_view()}
                </div>
                <h3>"Derived"</h3>
                <div class="theme-rows">
                    {DERIVED.into_iter().map(|name| view! { <OverrideRow themes name /> }).collect_view()}
                </div>
            </details>
            {move || themes.error.get().map(|problem| view! { <p class="theme-error" role="alert">{problem}</p> })}
            <div class="theme-actions">
                <button type="button" class="ds-button secondary" on:click=reveal>"Show in Finder"</button>
                <Show
                    when=move || confirming.get()
                    fallback=move || view! {
                        <button type="button" class="ds-button ghost" on:click=move |_| confirming.set(true)>"Delete theme"</button>
                    }
                >
                    <span class="theme-confirm">
                        "Delete this theme?"
                        <button type="button" class="ds-button danger" on:click=remove>"Delete"</button>
                        <button type="button" class="ds-button ghost" on:click=move |_| confirming.set(false)>"Cancel"</button>
                    </span>
                </Show>
                <button type="button" class="ds-button primary theme-done" on:click=move |_| themes.draft.set(None)>"Done"</button>
            </div>
        </div>
    }
}

#[component]
fn BaseRow(themes: ThemesState, name: &'static str) -> impl IntoView {
    let value = move || {
        themes.draft.with(|d| {
            d.as_ref()
                .and_then(|t| t.colors.get(name))
                .unwrap_or_default()
                .to_string()
        })
    };
    let set = move |hex: String| edit(themes, |t| t.colors.set(name, hex));
    let label = {
        let mut chars = name.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect::<String>())
            .unwrap_or_default()
    };
    view! {
        <div class="theme-row">
            <input
                type="color"
                class="theme-color"
                id=format!("theme-color-{name}")
                aria-label=label.clone()
                prop:value=value
                on:input=move |ev| set(event_target_value(&ev))
                on:change=move |_| persist(themes)
            />
            <span class="theme-row-name">{label}</span>
            <input
                class="pm-input mono theme-hex"
                id=format!("theme-hex-{name}")
                aria-label=format!("{name} hex")
                prop:value=value
                on:change=move |ev| match normal_hex(&event_target_value(&ev)) {
                    Some(hex) => {
                        set(hex);
                        persist(themes);
                    }
                    None => {
                        themes.error.set(Some(format!("{name} needs a six-digit hex colour.")));
                        themes.draft.update(|_| ());
                    }
                }
            />
        </div>
    }
}

#[component]
fn OverrideRow(themes: ThemesState, name: &'static str) -> impl IntoView {
    let value = move || {
        themes
            .draft
            .with(|d| d.as_ref().and_then(|t| t.overrides.get(name).cloned()))
    };
    let set = move |hex: String| {
        edit(themes, |t| {
            t.overrides.insert(name.to_string(), hex);
        })
    };
    let clear = move |_| {
        edit(themes, |t| {
            t.overrides.remove(name);
        });
        persist(themes);
    };
    let picker = NodeRef::<leptos::html::Input>::new();
    let prime = move || {
        if value().is_none() {
            if let (Some(input), Some(hex)) = (picker.get_untracked(), theme::computed_hex(name)) {
                input.set_value(&hex);
            }
        }
    };
    view! {
        <div class="theme-row" class:overridden=move || value().is_some()>
            <input
                type="color"
                class="theme-color"
                id=format!("theme-override-{name}")
                aria-label=format!("Override {name}")
                node_ref=picker
                prop:value=move || value().unwrap_or_default()
                on:pointerdown=move |_| prime()
                on:focus=move |_| prime()
                on:input=move |ev| set(event_target_value(&ev))
                on:change=move |_| persist(themes)
            />
            <span class="theme-row-swatch" style=format!("background: var(--{name});")></span>
            <code class="theme-row-name">{name}</code>
            {move || value().map(|hex| view! {
                <span class="theme-row-value">{hex}</span>
                <button type="button" class="ds-button ghost theme-clear" on:click=clear>"Clear"</button>
            })}
        </div>
    }
}
