use crate::agents::AgentsState;
use crate::chats::start::BUILDER;
use crate::chats::{ChatState, DEFAULT_AGENT};
use crate::ds::toast::Toasts;
use crate::ds::Kind;
use crate::ipc;
use crate::packs::PacksState;
use crate::plans::PlansState;
use crate::remove::Removing;
use crate::section::Section;
use crate::settings::secrets::SecretsState;
use crate::settings::Tab;
use crate::shell::keys::{self, Command};
use crate::shell::palette::{Act, Glyph, Group, Icon, Page, Palette, PaletteEntry};
use crate::shell::panes::Pane;
use crate::shell::switcher;
use crate::tools::{Selection, ToolsState};
use leptos::prelude::*;
use leptos::task::spawn_local;
use loon_dive_ipc::{
    AgentInfo, DraftKind, DraftStart, EditItem, Origin, ToolGroup, WorkspaceState,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    pub kind: Kind,
    pub name: String,
    pub edit: Option<String>,
    pub remove: Option<String>,
    pub overrides: bool,
}

#[derive(Clone, Copy)]
pub struct Commands {
    pub current: RwSignal<Section>,
    pub settings_tab: RwSignal<Tab>,
    pub workspace: RwSignal<Option<WorkspaceState>>,
    pub chats: ChatState,
    pub agents: AgentsState,
    pub plans: PlansState,
    pub tools: ToolsState,
    pub packs: PacksState,
    pub secrets: SecretsState,
    pub removing: Removing,
    pub palette: Palette,
    pub sheet: RwSignal<bool>,
    pub toasts: Toasts,
    pub toggle: Callback<Pane>,
    pub reveal: Callback<()>,
    pub screenshot: Callback<()>,
    pub snapshot: Callback<()>,
    pub onboarding: Callback<()>,
}

fn draft_kind(kind: Kind) -> DraftKind {
    match kind {
        Kind::Agent => DraftKind::Agent,
        Kind::Plan => DraftKind::Plan,
        Kind::Tool => DraftKind::Tool,
    }
}

pub fn chat_order(agents: &[AgentInfo]) -> Vec<AgentInfo> {
    let rank = |agent: &AgentInfo| match (agent.name.as_str(), agent.origin) {
        (DEFAULT_AGENT, _) => 0,
        (BUILDER, _) => 3,
        (_, Origin::Builtin) => 2,
        _ => 1,
    };
    let mut ordered = agents.to_vec();
    ordered.sort_by_key(|agent| rank(agent));
    ordered
}

impl Commands {
    pub fn overlaid(self) -> bool {
        self.palette.open.get_untracked()
            || self.sheet.get_untracked()
            || self.removing.open.get_untracked()
            || self.secrets.ask.with_untracked(Option::is_some)
    }

    pub fn run(self, command: Command) -> bool {
        match command {
            Command::Palette => {
                if self.palette.open.get_untracked() {
                    self.palette.close();
                } else {
                    self.sheet.set(false);
                    self.palette.show(None);
                }
            }
            Command::NewChat => self.new_chat(),
            Command::NewNetwork => self.new_network(),
            Command::Settings | Command::Go(Section::Settings) => {
                self.current.set(Section::Settings)
            }
            Command::SwitchProject => self.palette.show(Some(self.projects_page())),
            Command::Shortcuts => {
                self.palette.close();
                self.sheet.update(|open| *open = !*open);
            }
            Command::Go(section) => self.current.set(section),
            Command::SettingsTab(tab) => {
                self.settings_tab.set(tab);
                self.current.set(Section::Settings);
            }
            Command::Toggle(pane) => self.toggle.run(pane),
            Command::Stop => {
                if self.chats.sending.get_untracked() {
                    self.chats.stop();
                }
            }
            Command::AddImage => {
                keys::click_last(".composer-picker");
            }
            Command::Improve => self.improve(),
            Command::Remove => {
                if let Some(selected) = self.selected() {
                    if let Some(name) = selected.remove {
                        self.removing.ask(draft_kind(selected.kind), name);
                    }
                }
            }
            Command::CopyName => {
                if let Some(selected) = self.selected() {
                    self.copy_name(selected.name);
                }
            }
            Command::Secondary => {
                let Some(selected) = self.selected() else {
                    return false;
                };
                self.second(selected.kind, selected.name);
            }
            Command::ListNext => return keys::step_list(true),
            Command::ListPrevious => return keys::step_list(false),
            Command::FocusFilter => {
                return keys::focus(".pane-slot.left:not(.collapsed) input[type='search']")
            }
        }
        true
    }

    pub fn selected(self) -> Option<Selected> {
        match self.current.get_untracked() {
            Section::Agents => {
                let name = self.agents.selected.get_untracked()?;
                let agent = self.agents.agents.with_untracked(|agents| {
                    agents.iter().find(|agent| agent.name == name).cloned()
                })?;
                Some(Selected {
                    kind: Kind::Agent,
                    edit: Some(name.clone()),
                    remove: (agent.origin == Origin::User).then(|| name.clone()),
                    overrides: agent.overrides,
                    name,
                })
            }
            Section::Plans => {
                let id = self.plans.selected.get_untracked()?;
                let plan = self.plans.browse.with_untracked(|browse| {
                    browse
                        .plans
                        .iter()
                        .find(|plan| plan.identifier == id)
                        .cloned()
                })?;
                Some(Selected {
                    kind: Kind::Plan,
                    edit: Some(id.clone()),
                    remove: (plan.origin == Origin::User).then(|| id.clone()),
                    overrides: plan.overrides,
                    name: id,
                })
            }
            Section::Tools => {
                let Some(Selection::Tool(name)) = self.tools.selected.get_untracked() else {
                    return None;
                };
                let tool = self.tools.find(&name)?;
                let editable = tool.group != ToolGroup::Mcp;
                let removable = tool.group == ToolGroup::User
                    || (tool.group == ToolGroup::Builtin && tool.path.is_some());
                let short = match tool.group {
                    ToolGroup::User => tool.short.clone(),
                    _ => tool.name.clone(),
                };
                Some(Selected {
                    kind: Kind::Tool,
                    edit: editable.then_some(short),
                    remove: removable.then(|| tool.name.clone()),
                    overrides: tool.group == ToolGroup::Builtin,
                    name: tool.name,
                })
            }
            _ => None,
        }
    }

    fn start_draft(self, start: DraftStart) {
        self.chats.start_draft(start);
        self.current.set(Section::Chats);
    }

    fn new_chat(self) {
        self.chats.new_chat();
        self.current.set(Section::Chats);
    }

    fn new_network(self) {
        self.chats.new_chat();
        self.chats.agent.set(BUILDER.to_string());
        self.current.set(Section::Chats);
        request_animation_frame(|| {
            keys::focus("#start-composer");
        });
    }

    fn improve(self) {
        if self.current.get_untracked() == Section::Chats {
            keys::click_last(".turn-improve");
            return;
        }
        if let Some(Selected {
            kind,
            edit: Some(name),
            ..
        }) = self.selected()
        {
            self.start_draft(DraftStart::edit(
                vec![EditItem {
                    kind: draft_kind(kind),
                    name,
                }],
                None,
            ));
        }
    }

    fn copy_name(self, name: String) {
        let toasts = self.toasts;
        spawn_local(async move {
            match ipc::copy_text(&name).await {
                Ok(()) => toasts.success(format!("Copied \u{201c}{name}\u{201d}"), None),
                Err(error) => toasts.error("Couldn't copy the name", error),
            }
        });
    }

    pub fn chat_with(self, name: String) {
        self.chats.new_chat();
        self.chats.agent.set(name);
        self.current.set(Section::Chats);
    }

    pub fn run_plan(self, id: String) {
        self.plans.open(id);
        self.plans.run.open.set(true);
        self.current.set(Section::Plans);
    }

    pub fn try_tool(self, name: String) {
        self.tools.select(Selection::Tool(name));
        self.current.set(Section::Tools);
        self.reveal.run(());
    }

    fn second(self, kind: Kind, name: String) {
        match kind {
            Kind::Agent => self.chat_with(name),
            Kind::Plan => self.run_plan(name),
            Kind::Tool => self.try_tool(name),
        }
    }

    fn open_agent(self, name: String) {
        self.agents.selected.set(Some(name));
        self.current.set(Section::Agents);
    }

    fn open_plan(self, id: String) {
        self.plans.open(id);
        self.current.set(Section::Plans);
    }

    fn open_chat(self, id: String, owner: &str) {
        if crate::chats::list::is_draft(owner) {
            self.chats.selected.set(Some(id.clone()));
            self.start_draft(DraftStart {
                session: Some(id),
                ..Default::default()
            });
        } else {
            self.chats.open(id);
            self.current.set(Section::Chats);
        }
    }

    fn agents_page(self) -> Page {
        let entries = chat_order(&self.agents.agents.get_untracked())
            .into_iter()
            .map(|agent| {
                let name = agent.name.clone();
                PaletteEntry::item(
                    Group::Agents,
                    Icon::Item(Kind::Agent),
                    agent.name.clone(),
                    Callback::new(move |_| self.chat_with(name.clone())),
                )
                .named(agent.official)
                .detail(agent.description)
            })
            .collect();
        Page {
            title: "Start a chat with".to_string(),
            entries,
        }
    }

    fn plans_page(self) -> Page {
        let entries = self
            .plans
            .browse
            .get_untracked()
            .plans
            .into_iter()
            .map(|plan| {
                let id = plan.identifier.clone();
                PaletteEntry::item(
                    Group::Plans,
                    Icon::Item(Kind::Plan),
                    plan.identifier.clone(),
                    Callback::new(move |_| self.run_plan(id.clone())),
                )
                .named(plan.official)
                .detail(plan.description)
            })
            .collect();
        Page {
            title: "Run a plan".to_string(),
            entries,
        }
    }

    fn tools_page(self) -> Page {
        let entries = self
            .tools
            .catalog
            .get_untracked()
            .tools
            .into_iter()
            .map(|tool| {
                let name = tool.name.clone();
                PaletteEntry::item(
                    Group::Tools,
                    Icon::Item(Kind::Tool),
                    tool.name.clone(),
                    Callback::new(move |_| self.try_tool(name.clone())),
                )
                .named(tool.official)
                .detail(tool.description)
            })
            .collect();
        Page {
            title: "Try a tool".to_string(),
            entries,
        }
    }

    fn projects_page(self) -> Page {
        let workspace = self.workspace;
        let entries = workspace
            .get_untracked()
            .map(|state| switcher::entries(&state))
            .unwrap_or_default()
            .into_iter()
            .map(|entry| {
                let (title, detail) = switcher::describe(&entry);
                let icon = match entry {
                    switcher::Entry::NewProject | switcher::Entry::OpenFolder => {
                        Icon::Glyph(Glyph::Folder)
                    }
                    _ => Icon::Project,
                };
                PaletteEntry::item(
                    Group::Commands,
                    icon,
                    title,
                    Callback::new(move |_| switcher::switch(workspace, entry.clone())),
                )
                .detail(detail.unwrap_or_default())
            })
            .collect();
        Page {
            title: "Switch project".to_string(),
            entries,
        }
    }

    fn contextual(self) -> Vec<PaletteEntry> {
        let mut found = Vec::new();
        if let Some(selected) = self.selected() {
            let (verb, glyph) = match selected.kind {
                Kind::Agent => ("Start a chat with", Glyph::Chat),
                Kind::Plan => ("Run", Glyph::Play),
                Kind::Tool => ("Try", Glyph::Wrench),
            };
            let name = selected.name.clone();
            found.push(
                PaletteEntry::command(
                    format!("{verb} {}", selected.name),
                    glyph,
                    Act::Run(Callback::new(move |_| {
                        self.second(selected.kind, name.clone())
                    })),
                )
                .keys(Command::Secondary),
            );
            if selected.edit.is_some() {
                found.push(
                    PaletteEntry::command(
                        format!("Improve {}", selected.name),
                        Glyph::Pencil,
                        Act::Run(Callback::new(move |_| self.improve())),
                    )
                    .keys(Command::Improve),
                );
            }
            let name = selected.name.clone();
            found.push(
                PaletteEntry::command(
                    "Copy name",
                    Glyph::Copy,
                    Act::Run(Callback::new(move |_| self.copy_name(name.clone()))),
                )
                .keys(Command::CopyName),
            );
            if let Some(name) = selected.remove.clone() {
                found.push(
                    PaletteEntry::command(
                        if selected.overrides {
                            format!("Delete override of {}\u{2026}", selected.name)
                        } else {
                            format!("Delete {}\u{2026}", selected.name)
                        },
                        Glyph::Trash,
                        Act::Run(Callback::new(move |_| {
                            self.removing.ask(draft_kind(selected.kind), name.clone())
                        })),
                    )
                    .keys(Command::Remove),
                );
            }
        }
        if self.current.get_untracked() == Section::Chats
            && self.chats.selected.with_untracked(Option::is_some)
        {
            if self.chats.sending.get_untracked() {
                found.push(
                    PaletteEntry::command(
                        "Stop turn",
                        Glyph::Stop,
                        Act::Run(Callback::new(move |_| self.chats.stop())),
                    )
                    .keys(Command::Stop),
                );
            }
            if keys::exists(".turn-improve") {
                found.push(
                    PaletteEntry::command(
                        "Improve this turn",
                        Glyph::Pencil,
                        Act::Run(Callback::new(move |_| self.improve())),
                    )
                    .keys(Command::Improve),
                );
            }
            if keys::exists(".composer-picker") {
                found.push(
                    PaletteEntry::command(
                        "Add image",
                        Glyph::Image,
                        Act::Run(Callback::new(move |_| {
                            keys::click_last(".composer-picker");
                        })),
                    )
                    .keys(Command::AddImage),
                );
            }
        }
        found
            .into_iter()
            .enumerate()
            .map(|(order, entry)| entry.suggest(order as u8))
            .collect()
    }

    fn run_command(self, command: Command) -> Act {
        Act::Run(Callback::new(move |_| {
            self.run(command);
        }))
    }

    fn commands(self) -> Vec<PaletteEntry> {
        let suggested = |entry: PaletteEntry, order: u8| entry.suggest(order);
        let mut list = vec![
            PaletteEntry::command("New chat", Glyph::Chat, self.run_command(Command::NewChat))
                .keys(Command::NewChat),
            suggested(
                PaletteEntry::command(
                    "Start a chat with\u{2026}",
                    Glyph::Chat,
                    Act::Open(self.agents_page()),
                ),
                0,
            ),
            suggested(
                PaletteEntry::command(
                    "Create a network",
                    Glyph::Network,
                    self.run_command(Command::NewNetwork),
                )
                .keys(Command::NewNetwork),
                1,
            ),
            suggested(
                PaletteEntry::command(
                    "Run a plan\u{2026}",
                    Glyph::Play,
                    Act::Open(self.plans_page()),
                ),
                2,
            ),
            PaletteEntry::command(
                "Try a tool\u{2026}",
                Glyph::Wrench,
                Act::Open(self.tools_page()),
            ),
            PaletteEntry::command(
                "Add a secret\u{2026}",
                Glyph::Lock,
                Act::Run(Callback::new(move |_| self.secrets.add())),
            ),
            PaletteEntry::command(
                "Add an MCP server\u{2026}",
                Glyph::Server,
                Act::Run(Callback::new(move |_| {
                    self.tools.select(Selection::AddServer);
                    self.current.set(Section::Tools);
                })),
            ),
            PaletteEntry::command(
                "Install a pack\u{2026}",
                Glyph::Package,
                Act::Run(Callback::new(move |_| {
                    self.packs.tab.set(crate::packs::PackTab::All);
                    self.current.set(Section::Packs);
                })),
            ),
        ];
        list.extend(
            self.tools
                .connections
                .get_untracked()
                .into_values()
                .filter(|connection| connection.needs_sign_in.is_some())
                .map(|connection| {
                    let server = connection.server;
                    PaletteEntry::command(
                        format!("Sign in to {server}"),
                        Glyph::Server,
                        Act::Run(Callback::new(move |_| {
                            self.tools.select(Selection::Server(server.clone()));
                            self.current.set(Section::Tools);
                            self.tools.sign_in(server.clone(), None);
                        })),
                    )
                }),
        );
        list.extend(Section::PRIMARY.into_iter().map(|section| {
            PaletteEntry::command(
                format!("Go to {}", section.label()),
                Glyph::Arrow,
                self.run_command(Command::Go(section)),
            )
            .keys(Command::Go(section))
        }));
        list.push(
            PaletteEntry::command(
                "Open settings",
                Glyph::Gear,
                self.run_command(Command::Settings),
            )
            .keys(Command::Settings),
        );
        list.extend(Tab::ALL.into_iter().map(|tab| {
            PaletteEntry::command(
                format!("Settings: {}", tab.label()),
                Glyph::Gear,
                self.run_command(Command::SettingsTab(tab)),
            )
            .keys(Command::SettingsTab(tab))
        }));
        list.push(suggested(
            PaletteEntry::command(
                "Switch project\u{2026}",
                Glyph::Folder,
                Act::Open(self.projects_page()),
            )
            .keys(Command::SwitchProject),
            3,
        ));
        list.extend([
            PaletteEntry::command(
                "Toggle sidebar",
                Glyph::Panel,
                self.run_command(Command::Toggle(Pane::Left)),
            )
            .keys(Command::Toggle(Pane::Left)),
            PaletteEntry::command(
                "Toggle detail panel",
                Glyph::Panel,
                self.run_command(Command::Toggle(Pane::Right)),
            )
            .keys(Command::Toggle(Pane::Right)),
            PaletteEntry::command(
                "Keyboard shortcuts",
                Glyph::Keyboard,
                self.run_command(Command::Shortcuts),
            )
            .keys(Command::Shortcuts),
            PaletteEntry::command("Show onboarding", Glyph::Sparkle, Act::Run(self.onboarding)),
            PaletteEntry::command("Take screenshot", Glyph::Camera, Act::Run(self.screenshot)),
            PaletteEntry::command("Capture snapshot", Glyph::Eye, Act::Run(self.snapshot)),
        ]);
        if cfg!(debug_assertions) {
            list.push(PaletteEntry::command(
                Section::DesignSystem.label(),
                Glyph::Panel,
                Act::Run(Callback::new(move |_| {
                    self.current.set(Section::DesignSystem)
                })),
            ));
        }
        list
    }

    fn items(self) -> Vec<PaletteEntry> {
        let mut list: Vec<PaletteEntry> = self
            .agents
            .agents
            .get_untracked()
            .into_iter()
            .map(|agent| {
                let open = agent.name.clone();
                let chat = agent.name.clone();
                PaletteEntry::item(
                    Group::Agents,
                    Icon::Item(Kind::Agent),
                    agent.name.clone(),
                    Callback::new(move |_| self.open_agent(open.clone())),
                )
                .named(agent.official)
                .detail(agent.source)
                .alt(
                    "Start a chat",
                    Callback::new(move |_| self.chat_with(chat.clone())),
                )
            })
            .collect();
        list.extend(
            self.plans
                .browse
                .get_untracked()
                .plans
                .into_iter()
                .map(|plan| {
                    let open = plan.identifier.clone();
                    let run = plan.identifier.clone();
                    PaletteEntry::item(
                        Group::Plans,
                        Icon::Item(Kind::Plan),
                        plan.identifier.clone(),
                        Callback::new(move |_| self.open_plan(open.clone())),
                    )
                    .named(plan.official)
                    .detail(plan.source)
                    .alt("Run", Callback::new(move |_| self.run_plan(run.clone())))
                }),
        );
        list.extend(
            self.tools
                .catalog
                .get_untracked()
                .tools
                .into_iter()
                .map(|tool| {
                    let open = tool.name.clone();
                    let trial = tool.name.clone();
                    PaletteEntry::item(
                        Group::Tools,
                        Icon::Item(Kind::Tool),
                        tool.name.clone(),
                        Callback::new(move |_| {
                            self.tools.select(Selection::Tool(open.clone()));
                            self.current.set(Section::Tools);
                        }),
                    )
                    .named(tool.official)
                    .detail(tool.owner)
                    .alt(
                        "Try it",
                        Callback::new(move |_| self.try_tool(trial.clone())),
                    )
                }),
        );
        let now = js_sys::Date::now();
        let mut sessions = self.chats.sessions.get_untracked();
        sessions.sort_by_key(|session| std::cmp::Reverse(session.updated_at));
        list.extend(sessions.into_iter().enumerate().map(|(at, session)| {
            let id = session.id.clone();
            let owner = session.owner.clone();
            let entry = PaletteEntry::item(
                Group::Chats,
                Icon::Chat,
                session.title.clone(),
                Callback::new(move |_| self.open_chat(id.clone(), &owner)),
            )
            .detail(format!(
                "{} \u{b7} {}",
                session.active,
                crate::chats::ago(now, session.updated_at)
            ));
            if at < 3 {
                entry.recent(at as u8)
            } else {
                entry
            }
        }));
        list.extend(
            self.packs
                .installed
                .get_untracked()
                .into_iter()
                .map(|pack| {
                    let name = pack.name.clone();
                    PaletteEntry::item(
                        Group::Packs,
                        Icon::Pack,
                        pack.name.clone(),
                        Callback::new(move |_| {
                            self.packs.select_installed(name.clone());
                            self.current.set(Section::Packs);
                        }),
                    )
                    .named(pack.official)
                    .detail(pack.description)
                }),
        );
        list
    }

    pub fn entries(self) -> Vec<PaletteEntry> {
        let contextual = self.contextual();
        let mut list = self.commands();
        if !contextual.is_empty() {
            for entry in &mut list {
                entry.suggest = None;
            }
        }
        list.extend(contextual);
        list.extend(self.items());
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str, origin: Origin) -> AgentInfo {
        AgentInfo {
            scope: Default::default(),
            missing: Vec::new(),
            name: name.to_string(),
            description: String::new(),
            model: String::new(),
            tools: Vec::new(),
            subagents: Vec::new(),
            handoffs: Vec::new(),
            origin,
            source: String::new(),
            official: false,
            overrides: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        }
    }

    #[test]
    fn chat_comes_first_your_agents_next_and_the_builder_last() {
        let agents = vec![
            agent(BUILDER, Origin::Builtin),
            agent("helper", Origin::Builtin),
            agent("triage", Origin::User),
            agent(DEFAULT_AGENT, Origin::Builtin),
        ];
        let names: Vec<String> = chat_order(&agents)
            .into_iter()
            .map(|agent| agent.name)
            .collect();
        assert_eq!(names, vec![DEFAULT_AGENT, "triage", "helper", BUILDER]);
    }
}
