use crate::chats::start::STARTERS;
use crate::ipc;
use crate::settings::models::ModelsState;
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    KeyState, ModelsView, Onboarding, ProviderEdit, ProviderProbe, ProviderType, RoleEdit, Settings,
};

pub const STEPS: u8 = 9;
const SETUP: u8 = 6;
const OLD_GUARD: u8 = 7;

pub fn showing(settings: &Settings) -> bool {
    !settings.onboarding.finished
}

pub fn at(step: u8) -> Onboarding {
    Onboarding {
        step: step.min(STEPS - 1),
        finished: false,
    }
}

pub fn finished() -> Onboarding {
    Onboarding {
        step: 0,
        finished: true,
    }
}

pub fn configured(view: &ModelsView) -> bool {
    ["default", "chat"].iter().any(|name| {
        view.role(name).is_some_and(|role| {
            view.provider(&role.provider).is_some_and(|provider| {
                matches!(
                    provider.key,
                    KeyState::Set | KeyState::InEnv | KeyState::None | KeyState::InFile
                )
            })
        })
    })
}

pub fn suggested_model(kind: ProviderType, listed: &[String]) -> String {
    let preferred = match kind {
        ProviderType::Anthropic => Some("sonnet"),
        ProviderType::Openai => Some("gpt"),
        _ => None,
    };
    preferred
        .and_then(|needle| listed.iter().find(|model| model.contains(needle)))
        .or_else(|| listed.first())
        .cloned()
        .unwrap_or_else(|| match kind {
            ProviderType::Anthropic => "claude-sonnet-5-5".to_string(),
            _ => String::new(),
        })
}

pub fn prompt_for(custom: &str, starter: Option<usize>) -> Option<String> {
    let custom = custom.trim();
    if !custom.is_empty() {
        return Some(custom.to_string());
    }
    starter
        .and_then(|index| STARTERS.get(index))
        .map(|starter| starter.prompt.to_string())
}

#[component]
pub fn OnboardingModal(
    settings: RwSignal<Settings>,
    ready: RwSignal<bool>,
    models: ModelsState,
    save: Callback<Settings>,
    start_draft: Callback<String>,
) -> impl IntoView {
    let step = move || settings.get().onboarding.step.min(STEPS - 1);
    let go = move |next: Onboarding| {
        let mut changed = settings.get_untracked();
        changed.onboarding = next;
        save.run(changed);
    };
    let skip = Callback::new(move |_: ()| go(finished()));
    let back = Callback::new(move |_: ()| go(at(step().saturating_sub(1))));
    let next = Callback::new(move |_: ()| go(at(step() + 1)));
    Effect::new(move |_| {
        if ready.get() && showing(&settings.get()) && step() == SETUP {
            models.reload();
        }
    });
    let closing = move || step() == SETUP || step() == STEPS - 1;
    let finish = Callback::new(move |prompt: String| {
        go(finished());
        start_draft.run(prompt);
    });

    view! {
        <Show when=move || ready.get() && showing(&settings.get())>
            <div class="onboarding-scrim"></div>
            <div class="onboarding" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
                <div class="onboarding-body" class:closing=closing>
                    {move || match step() {
                        0 => view! {
                            <h2 id="onboarding-title">"Welcome to Dive!"</h2>
                            <p>"Dive is a new way to bring your best AI-deas to life. Get it? AI ide… Forget it."</p>
                            <p>"Get started building incredibly powerful, cost-effective agent networks in literal seconds. Dive has some pretty cool tricks up its sleeve, so let's get into it!"</p>
                        }.into_any(),
                        1 => view! {
                            <h2 id="onboarding-title">"Dive helps you build, test and deploy agent networks"</h2>
                            <p><b>"What's an agent network?"</b>" A network is a graph of agents and plans that enable you to build the AI experiences of your dreams."</p>
                            <Term kind="agent" name="Agents" text="are experts at one job. They talk with you, call tools and plans, and hand work to other agents." />
                            <Term kind="plan" name="Plans" text="are repeatable skills: fixed steps that run the same way every time, fast and cheap." />
                            <Term kind="tool" name="Tools" text="are how agents reach the outside world: APIs, MCP servers, scripts and more." />
                        }.into_any(),
                        2 => view! {
                            <h2 id="onboarding-title">"What's an agent?"</h2>
                            <p>"An agent is a model with a job: instructions, the tools it's allowed to call, and the model role it runs on. It decides what to do next, one step at a time."</p>
                            <p>"Agents hand the conversation to each other, or call one another as subagents for a focused task. Give each one a narrow job and the right-sized model, and your network stays fast and cheap."</p>
                        }.into_any(),
                        3 => view! {
                            <h2 id="onboarding-title">"What's a plan?"</h2>
                            <p>"It's kind of like code. If/else, map/reduce, filter and route steps string together tool calls and inference."</p>
                            <p>"Plans are like skills, but optimized for repeatability, speed and efficiency."</p>
                            <p>"With Dive, you can start with a simple agent that has a bundle of tools. Over time, Dive surfaces common patterns and cost sinks that can be turned into plans, driving down cost and improving speed and efficiency."</p>
                        }.into_any(),
                        4 => view! {
                            <h2 id="onboarding-title">"What's a tool?"</h2>
                            <p>"Anything an agent or a plan step can call: a shell command wrapped in a small YAML file, a tool from an MCP server, a prompt to a model, or another plan or agent."</p>
                            <p>"If you've used an MCP, you'll be right at home."</p>
                        }.into_any(),
                        5 => view! {
                            <h2 id="onboarding-title">"What's a pack?"</h2>
                            <p>"A shareable bundle of agents, plans and tools. Dive's official pack registry includes "<code>"github"</code>" and "<code>"slack"</code>" to give you a sample, and you can install them right in Dive to get going now."</p>
                            <p>"Once you start building more elaborate networks, packs are great for packaging common behavior to share with friends or teammates."</p>
                        }.into_any(),
                        SETUP => view! { <SetupStep models next skip back /> }.into_any(),
                        OLD_GUARD => view! {
                            <h2 id="onboarding-title">"For the old guard"</h2>
                            <p>"The ones who remember the days when humans wrote code. When "<em>"you"</em>" wrote code…"</p>
                            <p>"Dive is built around files. Everything you create in Dive is a YAML file you can commit to version control. There's no database, Redis or other external dependency, unless you want one. In which case, you can build tools and create the storage system of your dreams."</p>
                            <p>"The point is, it's simple, and it should fit into your workflows without much fuss."</p>
                            <p>"I'm just getting started with Dive, and I hope you like it."</p>
                            <p class="onboarding-signature">"— The Loon"</p>
                        }.into_any(),
                        _ => view! { <DraftStep finish skip back /> }.into_any(),
                    }}
                </div>
                <Show when=move || !closing()>
                    <div class="onboarding-foot">
                        <Foot skip back=(step() != 0).then_some(back)>
                            <button type="button" class="onboarding-next" on:click=move |_| next.run(())>
                                {move || if step() == 0 { "Take the tour" } else { "Next" }}
                            </button>
                        </Foot>
                    </div>
                </Show>
            </div>
        </Show>
    }
}

#[component]
fn Foot(skip: Callback<()>, back: Option<Callback<()>>, children: Children) -> impl IntoView {
    view! {
        <div class="onboarding-actions">
            <button type="button" class="onboarding-skip" on:click=move |_| skip.run(())>"Skip tour"</button>
            <span class="onboarding-gap"></span>
            {back.map(|back| view! {
                <button type="button" class="onboarding-back" on:click=move |_| back.run(())>"Back"</button>
            })}
            {children()}
        </div>
    }
}

#[component]
fn Term(kind: &'static str, name: &'static str, text: &'static str) -> impl IntoView {
    view! {
        <p class=format!("onboarding-term {kind}")>
            <span class="onboarding-dot" aria-hidden="true"></span>
            <span><b>{name}</b>" "{text}</span>
        </p>
    }
}

#[component]
fn SetupStep(
    models: ModelsState,
    next: Callback<()>,
    skip: Callback<()>,
    back: Callback<()>,
) -> impl IntoView {
    let kind = RwSignal::new(ProviderType::Anthropic);
    let key = RwSignal::new(String::new());
    let base_url = RwSignal::new("http://localhost:11434/v1".to_string());
    let model = RwSignal::new(suggested_model(ProviderType::Anthropic, &[]));
    let probe = RwSignal::new(None::<Result<ProviderProbe, String>>);
    let testing = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let listed = move || match probe.get() {
        Some(Ok(found)) if found.ok => found.models,
        _ => Vec::new(),
    };
    let provider_name = move || kind.get_untracked().id().to_string();
    let edit = move || {
        let chosen = kind.get_untracked();
        let typed = key.get_untracked().trim().to_string();
        ProviderEdit {
            name: provider_name(),
            kind: chosen,
            base_url: (chosen == ProviderType::OpenaiCompat)
                .then(|| base_url.get_untracked().trim().to_string()),
            key_name: chosen.key_name().map(str::to_string),
            key_value: (!typed.is_empty()).then_some(typed),
        }
    };
    let existing = move || {
        let name = provider_name();
        models
            .view
            .with_untracked(|view| view.provider(&name).map(|_| name.clone()))
    };
    let pick = move |next: ProviderType| {
        kind.set(next);
        probe.set(None);
        error.set(None);
        model.set(suggested_model(next, &[]));
    };
    let test = move |_| {
        testing.set(true);
        probe.set(None);
        let edit = edit();
        let original = existing();
        spawn_local(async move {
            let result = ipc::probe_provider(original.as_deref(), &edit).await;
            if let Ok(found) = &result {
                if found.ok && !found.models.is_empty() {
                    model.set(suggested_model(edit.kind, &found.models));
                }
            }
            probe.set(Some(result));
            testing.set(false);
        });
    };
    let needs_key = move || {
        let chosen = kind.get();
        chosen.key_name().is_some()
            && key.get().trim().is_empty()
            && models.view.with(|view| {
                view.provider(chosen.id())
                    .is_none_or(|provider| !provider.key.available())
            })
    };
    let can_save = move || !saving.get() && !needs_key() && !model.get().trim().is_empty();
    let save = move |_| {
        saving.set(true);
        error.set(None);
        let edit = edit();
        let original = existing();
        let role = RoleEdit {
            kind: None,
            role: "default".to_string(),
            provider: edit.name.clone(),
            model: model.get_untracked().trim().to_string(),
            temperature: None,
            description: models.view.with_untracked(|view| {
                view.role("default")
                    .and_then(|role| role.description.clone())
            }),
            fallbacks: Vec::new(),
            images: models
                .view
                .with_untracked(|view| view.role("default").and_then(|role| role.images)),
        };
        let had_default = models
            .view
            .with_untracked(|view| view.role("default").is_some());
        spawn_local(async move {
            let saved = match ipc::save_provider(original.as_deref(), &edit).await {
                Ok(_) => ipc::save_role(had_default.then_some("default"), &role).await,
                Err(problem) => Err(problem),
            };
            match saved {
                Ok(view) => {
                    models.apply(view);
                    next.run(());
                }
                Err(problem) => error.set(Some(problem)),
            }
            saving.set(false);
        });
    };

    view! {
        {move || {
            let view = models.view.get();
            if let Some(blocked) = view.blocked.clone() {
                view! {
                    <h2 id="onboarding-title">"Pick a model to run on"</h2>
                    <p>"This workspace's config can't be edited here: "{blocked}</p>
                    <Foot skip back=Some(back)>
                        <button type="button" class="onboarding-next" on:click=move |_| next.run(())>"Continue"</button>
                    </Foot>
                }.into_any()
            } else if configured(&view) {
                let roles = view.roles.clone();
                view! {
                    <h2 id="onboarding-title">"You're already set up"</h2>
                    <p>"Dive reads the same config as the graph CLI, and found these models."</p>
                    <ul class="onboarding-roles">
                        {roles.into_iter().map(|role| view! {
                            <li>
                                <code>{role.role}</code>
                                <span>{format!("{} · {}", role.provider, role.model)}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                    <Foot skip back=Some(back)>
                        <button type="button" class="onboarding-next" on:click=move |_| next.run(())>"Looks good"</button>
                    </Foot>
                }.into_any()
            } else {
                view! {
                    <h2 id="onboarding-title">"Pick a model to run on"</h2>
                    <p>"One model is enough to start. Everything runs on the "<code>"default"</code>" role until you give a job its own model."</p>
                    <div class="onboarding-seg" role="group" aria-label="Provider">
                        {[ProviderType::Anthropic, ProviderType::Openai, ProviderType::OpenaiCompat].into_iter().map(|choice| view! {
                            <button
                                type="button"
                                aria-pressed=move || (kind.get() == choice).to_string()
                                on:click=move |_| pick(choice)
                            >{choice.label()}</button>
                        }).collect_view()}
                    </div>
                    <Show when=move || kind.get().key_name().is_some()>
                        <label class="onboarding-field">
                            <span>"API key"</span>
                            <input
                                type="password"
                                autocomplete="off"
                                spellcheck="false"
                                placeholder=move || if needs_key() { "Paste your key" } else { "Already saved; paste to replace" }
                                prop:value=move || key.get()
                                on:input=move |event| key.set(event_target_value(&event))
                            />
                            <small>{move || format!("Saved to your Keychain as {}, never written to a file.", kind.get().key_name().unwrap_or_default())}</small>
                        </label>
                    </Show>
                    <Show when=move || kind.get() == ProviderType::OpenaiCompat>
                        <label class="onboarding-field">
                            <span>"Base URL"</span>
                            <input
                                type="text"
                                spellcheck="false"
                                prop:value=move || base_url.get()
                                on:input=move |event| base_url.set(event_target_value(&event))
                            />
                        </label>
                    </Show>
                    <label class="onboarding-field">
                        <span>"Model"</span>
                        {move || {
                            let options = listed();
                            if options.is_empty() {
                                view! {
                                    <input
                                        type="text"
                                        spellcheck="false"
                                        placeholder="Test the connection to list models"
                                        prop:value=move || model.get()
                                        on:input=move |event| model.set(event_target_value(&event))
                                    />
                                }.into_any()
                            } else {
                                view! {
                                    <select on:change=move |event| model.set(event_target_value(&event))>
                                        {options.into_iter().map(|name| {
                                            let selected = name == model.get_untracked();
                                            view! { <option value=name.clone() selected=selected>{name.clone()}</option> }
                                        }).collect_view()}
                                    </select>
                                }.into_any()
                            }
                        }}
                        <small>"Add roles for cheaper or faster models later, in Settings."</small>
                    </label>
                    <div class="onboarding-test">
                        <button type="button" class="onboarding-back" disabled=move || testing.get() on:click=test>
                            {move || if testing.get() { "Testing…" } else { "Test connection" }}
                        </button>
                        <span class="onboarding-status">
                            {move || match probe.get() {
                                Some(Ok(found)) if found.ok => format!("Connected · {}ms", found.millis),
                                Some(Ok(found)) => found.error.unwrap_or_else(|| "Couldn't connect".to_string()),
                                Some(Err(problem)) => problem,
                                None => String::new(),
                            }}
                        </span>
                    </div>
                    <Show when=move || error.get().is_some()>
                        <p class="onboarding-error" role="alert">{move || error.get()}</p>
                    </Show>
                    <Foot skip back=Some(back)>
                        <button type="button" class="onboarding-next" disabled=move || !can_save() on:click=save>
                            {move || if saving.get() { "Saving…" } else { "Save and continue" }}
                        </button>
                    </Foot>
                }.into_any()
            }
        }}
    }
}

#[component]
fn DraftStep(finish: Callback<String>, skip: Callback<()>, back: Callback<()>) -> impl IntoView {
    let starter = RwSignal::new(Some(0usize));
    let custom = RwSignal::new(String::new());
    let start = move |_| {
        if let Some(prompt) = prompt_for(&custom.get_untracked(), starter.get_untracked()) {
            finish.run(prompt);
        }
    };
    view! {
        <h2 id="onboarding-title">"Build your first agent"</h2>
        <p>"The drafter interviews you, sketches the agents, plans and tools, builds them, and tests the whole thing before anything is saved. Pick a starting point or describe your own."</p>
        <div class="onboarding-starters">
            {STARTERS.iter().take(3).enumerate().map(|(index, item)| view! {
                <button
                    type="button"
                    class="onboarding-starter"
                    aria-pressed=move || (starter.get() == Some(index) && custom.get().trim().is_empty()).to_string()
                    on:click=move |_| {
                        starter.set(Some(index));
                        custom.set(String::new());
                    }
                >
                    <span class="onboarding-starter-title">{item.title}</span>
                    <span class="onboarding-starter-detail">{item.detail}</span>
                </button>
            }).collect_view()}
        </div>
        <label class="onboarding-field">
            <span>"Or describe it"</span>
            <textarea
                rows="2"
                placeholder="Something I'd use every week…"
                prop:value=move || custom.get()
                on:input=move |event| custom.set(event_target_value(&event))
            ></textarea>
        </label>
        <Foot skip back=Some(back)>
            <button type="button" class="onboarding-next" on:click=start>"Start drafting"</button>
        </Foot>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loon_dive_ipc::{EntryOrigin, ProviderItem, RoleItem};

    fn provider(name: &str, key: KeyState) -> ProviderItem {
        ProviderItem {
            name: name.to_string(),
            kind: ProviderType::Anthropic,
            api_key: None,
            key_names: Vec::new(),
            key,
            base_url: None,
            origin: EntryOrigin::Global,
            used_by: Vec::new(),
        }
    }

    fn role(name: &str, provider: &str) -> RoleItem {
        RoleItem {
            role: name.to_string(),
            standard: true,
            provider: provider.to_string(),
            model: "claude-sonnet-5-5".to_string(),
            temperature: None,
            fallbacks: Vec::new(),
            kind: None,
            description: None,
            images: None,
            origin: EntryOrigin::Global,
        }
    }

    #[test]
    fn a_default_or_chat_role_with_a_usable_key_counts_as_set_up() {
        let mut view = ModelsView::default();
        assert!(!configured(&view));
        view.providers
            .push(provider("anthropic", KeyState::Missing));
        view.roles.push(role("chat", "anthropic"));
        assert!(!configured(&view));
        view.providers[0].key = KeyState::Set;
        assert!(configured(&view));
        view.roles[0].role = "judge".to_string();
        assert!(!configured(&view));
    }

    #[test]
    fn the_suggested_model_prefers_the_family_that_fits_the_default_role() {
        let listed = vec![
            "claude-haiku-5-5".to_string(),
            "claude-sonnet-5-5".to_string(),
        ];
        assert_eq!(
            suggested_model(ProviderType::Anthropic, &listed),
            "claude-sonnet-5-5"
        );
        assert_eq!(
            suggested_model(ProviderType::OpenaiCompat, &listed),
            "claude-haiku-5-5"
        );
        assert_eq!(suggested_model(ProviderType::OpenaiCompat, &[]), "");
    }

    #[test]
    fn typed_goals_win_over_the_picked_starter() {
        assert_eq!(
            prompt_for("  ", Some(1)).as_deref(),
            Some(STARTERS[1].prompt)
        );
        assert_eq!(
            prompt_for(" watch prices ", Some(1)).as_deref(),
            Some("watch prices")
        );
        assert_eq!(prompt_for("", None), None);
    }

    #[test]
    fn steps_clamp_and_finishing_hides_the_tour() {
        assert_eq!(at(40).step, STEPS - 1);
        let mut settings = Settings::default();
        assert!(showing(&settings));
        settings.onboarding = finished();
        assert!(!showing(&settings));
    }
}
