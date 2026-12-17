use crate::ipc;
use crate::theme::{self, ThemesState, DERIVED, FIXED};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    ansi_name, is_hex, Settings, Theme, ThemeChoice, ThemeGroup, ThemeMode, ThemePalette,
    ANSI_NAMES,
};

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

fn starting_slot(settings: &Settings) -> ThemeMode {
    match settings.theme {
        ThemeChoice::Dark => ThemeMode::Dark,
        _ => ThemeMode::Light,
    }
}

fn matches(theme: &Theme, query: &str, filter: Option<ThemeGroup>) -> bool {
    filter.is_none_or(|group| theme.group == group)
        && (query.is_empty() || theme.name.to_lowercase().contains(query))
}

#[component]
pub fn ThemePicker(
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
    themes: ThemesState,
) -> impl IntoView {
    let target = RwSignal::new(starting_slot(&settings.get_untracked()));
    let query = RwSignal::new(String::new());
    let filter = RwSignal::new(None::<ThemeGroup>);
    let current = move |mode: ThemeMode| theme::active(&themes.list.get(), &settings.get(), mode);
    let in_slot = move || themes.of(target.get());
    let shown = move || {
        let wanted = query.get().trim().to_lowercase();
        let group = filter.get();
        in_slot()
            .into_iter()
            .filter(|theme| matches(theme, &wanted, group))
            .collect::<Vec<_>>()
    };
    let count = move |group: Option<ThemeGroup>| {
        in_slot()
            .iter()
            .filter(|theme| group.is_none_or(|g| theme.group == g))
            .count()
    };
    let new_theme = move |_| {
        let mode = target.get_untracked();
        let mut copy = theme::active(
            &themes.list.get_untracked(),
            &settings.get_untracked(),
            mode,
        );
        copy.id = String::new();
        copy.name = format!("{} copy", copy.name);
        copy.group = ThemeGroup::Custom;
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
    let filters = std::iter::once(None)
        .chain(ThemeGroup::ALL.into_iter().map(Some))
        .map(|group| {
            let label = group.map_or("All", ThemeGroup::label);
            view! {
                <button
                    type="button"
                    class="theme-filter"
                    aria-pressed=move || (filter.get() == group).to_string()
                    on:click=move |_| filter.set(group)
                >
                    {label}
                    <span class="theme-filter-count">{move || count(group)}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <fieldset class="theme-picker">
            <legend>"Themes"</legend>
            <div class="theme-toolbar">
                <div class="segmented" role="radiogroup" aria-label="Theme to set">
                    {[ThemeMode::Light, ThemeMode::Dark].into_iter().map(|mode| view! {
                        <button
                            type="button"
                            role="radio"
                            aria-checked=move || (target.get() == mode).to_string()
                            on:click=move |_| target.set(mode)
                        >
                            {match mode { ThemeMode::Light => "Light", ThemeMode::Dark => "Dark" }}
                        </button>
                    }).collect_view()}
                </div>
                <span class="theme-current">
                    "Light uses "<b>{move || current(ThemeMode::Light).name}</b>
                    " · Dark uses "<b>{move || current(ThemeMode::Dark).name}</b>
                </span>
                <label class="theme-search">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"></circle><path d="M20 20l-3.5-3.5"></path></svg>
                    <input
                        id="theme-search"
                        type="search"
                        aria-label="Search themes"
                        placeholder="Search themes"
                        prop:value=move || query.get()
                        on:input=move |ev| query.set(event_target_value(&ev))
                    />
                </label>
            </div>
            <div class="theme-filters" role="group" aria-label="Filter themes">{filters}</div>
            <div
                class="theme-grid"
                role="radiogroup"
                aria-label=move || match target.get() { ThemeMode::Light => "Light theme", ThemeMode::Dark => "Dark theme" }
            >
                <For
                    each=shown
                    key=|item| (item.id.clone(), item.palette.clone(), item.name.clone())
                    children=move |item| view! { <ThemeCard item settings save themes target /> }
                />
                <button type="button" class="theme-card new" on:click=new_theme>
                    <span class="theme-new-mark" aria-hidden="true">"+"</span>
                    <span class="theme-card-name">"New theme…"</span>
                </button>
            </div>
            {move || shown().is_empty().then(|| view! { <p class="hint">"No themes match."</p> })}
        </fieldset>
    }
}

#[component]
fn ThemeCard(
    item: Theme,
    settings: RwSignal<Settings>,
    save: Callback<Settings>,
    themes: ThemesState,
    target: RwSignal<ThemeMode>,
) -> impl IntoView {
    let id = item.id.clone();
    let checked = {
        let id = id.clone();
        move || theme::active(&themes.list.get(), &settings.get(), target.get()).id == id
    };
    let editing = {
        let id = id.clone();
        move || {
            themes
                .draft
                .with(|d| d.as_ref().is_some_and(|d| d.id == id))
        }
    };
    let builtin = item.builtin;
    let tag = if builtin {
        format!("{:.0}:1", item.palette.text_contrast())
    } else {
        "Custom".to_string()
    };
    let name = item.name.clone();
    let chosen = item.clone();
    view! {
        <button
            type="button"
            role="radio"
            class="theme-card"
            class:editing=editing
            aria-checked=move || checked().to_string()
            title=if builtin { format!("{name} · text contrast {:.1}:1", item.palette.text_contrast()) } else { format!("{name} · custom theme, click to edit") }
            on:click=move |_| {
                pick(settings, save, chosen.mode, chosen.id.clone());
                themes.draft.set((!builtin).then(|| chosen.clone()));
            }
        >
            <ThemePreview theme=item.clone() />
            <span class="theme-card-name">
                <span>{item.name.clone()}</span>
                <span class="theme-card-tag">{tag}</span>
            </span>
        </button>
    }
}

#[component]
fn ThemePreview(theme: Theme) -> impl IntoView {
    let tokens = theme.tokens();
    let chip = |key: &str, label: &'static str| {
        let role = tokens.role(key).cloned();
        let style = role
            .map(|r| format!("background: {}; color: {};", r.tint, r.ink))
            .unwrap_or_default();
        view! { <span class="theme-preview-chip" style=style>{label}</span> }
    };
    let bars = theme.palette.palette[1..7]
        .iter()
        .map(|colour| view! { <span style=format!("background: {colour};")></span> })
        .collect_view();
    view! {
        <span
            class="theme-preview"
            aria-hidden="true"
            style=format!("background: {}; border-color: {};", tokens.ground, tokens.border)
        >
            <span class="theme-preview-text" style=format!("color: {};", tokens.ink)>
                "Aa "<span style=format!("color: {};", tokens.muted)>"text"</span>
            </span>
            <span class="theme-preview-chips">
                {chip("agent", "Agent")}
                {chip("plan", "Plan")}
                {chip("tool", "Tool")}
            </span>
            <span class="theme-preview-bars">{bars}</span>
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
                <h3>"Terminal"</h3>
                <p class="pm-field-note">"Every colour in the app comes from these and the 16 below, the same set terminals like Ghostty and kitty use."</p>
                <div class="theme-rows">
                    {ThemePalette::TERMINAL.into_iter().map(|(name, label)| view! { <BaseRow themes name=name.to_string() label=label.to_string() /> }).collect_view()}
                </div>
            </section>
            <section class="pm-pane-section">
                <h3>"ANSI"</h3>
                <div class="theme-rows">
                    {(0..16usize).map(|i| {
                        let label = match i { 0..8 => ANSI_NAMES[i].to_string(), _ => format!("Bright {}", ANSI_NAMES[i - 8].to_lowercase()) };
                        view! { <BaseRow themes name=ansi_name(i) label /> }
                    }).collect_view()}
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
fn BaseRow(themes: ThemesState, name: String, label: String) -> impl IntoView {
    let value = {
        let name = name.clone();
        move || {
            themes.draft.with(|d| {
                d.as_ref()
                    .and_then(|t| t.palette.get(&name))
                    .unwrap_or_default()
                    .to_string()
            })
        }
    };
    let set = {
        let name = name.clone();
        move |hex: String| {
            edit(themes, |t| {
                t.palette.set(&name, hex);
                t.mode = t.palette.mode();
            })
        }
    };
    let error_name = label.clone();
    let (value_hex, set_hex) = (value.clone(), set.clone());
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
            <span class="theme-row-name">{label.clone()}</span>
            <input
                class="pm-input mono theme-hex"
                id=format!("theme-hex-{name}")
                aria-label=format!("{label} hex")
                prop:value=value_hex
                on:change=move |ev| match normal_hex(&event_target_value(&ev)) {
                    Some(hex) => {
                        set_hex(hex);
                        persist(themes);
                    }
                    None => {
                        themes.error.set(Some(format!("{error_name} needs a six-digit hex colour.")));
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
        <div class="theme-row override" class:overridden=move || value().is_some()>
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
