use loon_dive_ipc::ModelType;
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftFact, DraftInterview, DraftKind, DraftNetwork,
    DraftNode, DraftRestate, DraftTest, EntryView, FactState, NodeStatus, SessionSummary,
    SessionView, SpanKind, SpanModel, SpanView, ToolCallState, ToolCard,
};

fn fact(label: &str, text: &str, state: FactState) -> DraftFact {
    DraftFact {
        label: label.into(),
        text: text.into(),
        state,
        previous: None,
    }
}

fn restate() -> DraftRestate {
    DraftRestate {
        outcome: "Ask in chat what changed since the last release and get a short briefing".into(),
        problem: String::new(),
        change: String::new(),
        success: "Every merged PR gets one line; the upgrade-breaking ones are flagged with why"
            .into(),
        constraint: "Small models; nothing reads more than one PR at a time".into(),
        out_of_scope: vec![
            "Posting to Slack".into(),
            "Writing the CHANGELOG".into(),
            "Judging code quality".into(),
        ],
    }
}

fn node(name: &str, kind: DraftKind, status: NodeStatus) -> DraftNode {
    let (job, model, principles, yaml): (&str, Option<&str>, &[&str], Option<&str>) = match name {
        "release_desk" => (
            "Answers release questions in chat by calling the digest. Never reads a diff itself.",
            Some("fast"),
            &["Plans before agents", "Smallest model"],
            Some("name: release_desk\ndescription: Answers release questions by calling the digest.\nmodel: fast\ntools: [plan__release_digest, user__changelog_section]\nsystem_prompt: |\n  You answer what changed since the last release by calling plan__release_digest.\n"),
        ),
        "release_digest" => (
            "gh_release → git_log since it → summarize_prs → filter risky on judge → reduce into a briefing",
            Some("judge"),
            &["Compose", "Route", "Decide"],
            Some("version: 2\nidentifier: release_digest\nname: Release digest\ndescription: Briefing since the last release.\nsteps:\n  - id: release\n    tool_name: github__tool__gh_release\n    input: {tag: ''}\n"),
        ),
        "summarize_prs" => (
            "One line per PR from its title, body and file list, 8 PRs at a time",
            Some("fast"),
            &["Map/reduce", "Concurrency", "Prune context"],
            Some("version: 2\nidentifier: summarize_prs\nname: Summarize PRs\ndescription: One line per PR.\nsteps: []\n"),
        ),
        "post_message" => (
            "slack__tool__post_message from the slack pack, called by release_desk",
            None,
            &["No model needed"],
            None,
        ),
        _ => (
            "Reads one version's section of CHANGELOG.md",
            None,
            &["No model needed"],
            Some("name: changelog_section\ndescription: Reads one version's section of CHANGELOG.md.\nkind: exec\ncommand: awk\n"),
        ),
    };
    let drafted = !matches!(
        status,
        NodeStatus::Sketched | NodeStatus::Proposed | NodeStatus::Changed | NodeStatus::Drafting
    );
    DraftNode {
        name: name.into(),
        kind,
        job: job.into(),
        model: model.map(str::to_string),
        principles: principles.iter().map(|p| p.to_string()).collect(),
        takes: String::new(),
        returns: String::new(),
        change: String::new(),
        role: loon_dive_ipc::EditRole::New,
        sketched: true,
        status,
        yaml: drafted.then(|| yaml.unwrap_or_default().to_string()),
        problems: Vec::new(),
        last_run: None,
        builder: None,
        note: None,
        secrets: Vec::new(),
        origin: String::new(),
        pack: None,
        path: None,
        base: None,
        changed: false,
    }
}

fn needs_token(mut nodes: Vec<DraftNode>) -> Vec<DraftNode> {
    nodes[1].secrets.push(loon_dive_ipc::NodeSecret {
        name: "GITHUB_TOKEN".into(),
        set: false,
        description: Some("A GitHub token that can read loon-rocks/dive. Create one under [Settings › Developer settings › Tokens](https://github.com/settings/tokens).".into()),
    });
    nodes
}

fn edges() -> Vec<DraftEdge> {
    let edge = |from: &str, to: &str| DraftEdge {
        from: from.into(),
        to: to.into(),
        kind: "calls".into(),
    };
    vec![
        edge("release_desk", "release_digest"),
        edge("release_digest", "summarize_prs"),
        edge("release_digest", "changelog_section"),
    ]
}

fn sketched(statuses: [NodeStatus; 4]) -> Vec<DraftNode> {
    vec![
        node("changelog_section", DraftKind::Tool, statuses[0]),
        node("summarize_prs", DraftKind::Plan, statuses[1]),
        node("release_digest", DraftKind::Plan, statuses[2]),
        node("release_desk", DraftKind::Agent, statuses[3]),
    ]
}

const DRAFTER: &str = "network_drafter";
const START: i64 = 1_792_159_699_000;

enum Line {
    User(&'static str),
    Agent(&'static str),
    Tool(&'static str, Option<bool>),
    Card(&'static str, ToolCard),
    Subagent(Box<EntryView>),
}

fn agent(text: &'static str) -> Line {
    Line::Agent(text)
}

fn interview_card(intro: &str, confidence: u8, missing: &str, question: &str, guess: &str) -> Line {
    Line::Card(
        "workbench__set_interview",
        ToolCard::Interview {
            intro: intro.into(),
            confidence,
            missing: missing.into(),
            question: question.into(),
            guess: guess.into(),
        },
    )
}

pub struct Trace {
    spans: Vec<SpanView>,
    root: Option<usize>,
    next: usize,
}

impl Trace {
    pub fn new() -> Self {
        Self {
            spans: Vec::new(),
            root: None,
            next: 0,
        }
    }

    fn id(&mut self) -> String {
        self.next += 1;
        format!("{:016x}", self.next)
    }

    pub fn turn(&mut self, agent: &str, at: i64) {
        self.close(at);
        let id = self.id();
        self.spans.push(SpanView {
            id,
            trace: format!("trace{}", self.next),
            parent: None,
            name: agent.into(),
            kind: SpanKind::Turn,
            start_us: (at as u64) * 1000,
            end_us: None,
            failed: false,
            error: None,
            input: Vec::new(),
            output: Vec::new(),
            model: None,
            call_id: None,
            facts: Vec::new(),
        });
        self.root = Some(self.spans.len() - 1);
    }

    pub fn close(&mut self, at: i64) {
        if let Some(root) = self.root.take() {
            self.spans[root].end_us = Some((at as u64) * 1000);
        }
    }

    pub fn parent(&self) -> Option<String> {
        self.root.map(|root| self.spans[root].id.clone())
    }

    pub fn call(
        &mut self,
        parent: Option<String>,
        name: &str,
        kind: SpanKind,
        from: i64,
        to: Option<i64>,
        failed: bool,
    ) -> String {
        let id = self.id();
        let trace = self
            .root
            .map(|root| self.spans[root].trace.clone())
            .unwrap_or_default();
        self.spans.push(SpanView {
            id: id.clone(),
            trace,
            parent,
            name: name.into(),
            kind,
            start_us: (from as u64) * 1000,
            end_us: to.map(|to| (to as u64) * 1000),
            failed,
            error: failed.then(|| format!("{name} failed")),
            input: Vec::new(),
            output: Vec::new(),
            model: None,
            call_id: None,
            facts: Vec::new(),
        });
        id
    }

    #[allow(clippy::too_many_arguments)]
    pub fn model(
        &mut self,
        parent: Option<String>,
        role: &str,
        model: &str,
        model_type: ModelType,
        from: i64,
        to: i64,
        tokens: (u64, u64),
        cost_micros: Option<u64>,
    ) -> String {
        let id = self.call(
            parent,
            &format!("chat {model}"),
            SpanKind::Model,
            from,
            Some(to),
            false,
        );
        if let Some(span) = self.spans.last_mut() {
            span.model = Some(SpanModel {
                role: role.into(),
                model: model.into(),
                model_type,
                site: String::new(),
                input_tokens: tokens.0,
                output_tokens: tokens.1,
                image_tokens: 0,
                cost_micros,
                withheld: Vec::new(),
            });
        }
        id
    }

    pub fn tool_call(&mut self, id: &str, call: &str) {
        if let Some(span) = self.spans.iter_mut().find(|span| span.id == id) {
            span.call_id = Some(call.into());
        }
    }

    pub fn finish(mut self, at: i64) -> Vec<SpanView> {
        self.close(at);
        self.spans
    }
}

fn session(lines: Vec<Line>) -> SessionView {
    let mut entries = Vec::new();
    let mut at = START;
    let mut ids = 0;
    let mut trace = Trace::new();
    let model = |entries: &mut Vec<EntryView>, trace: &mut Trace, at: &mut i64| {
        *at += 2400;
        let parent = trace.parent();
        let span = trace.model(
            parent,
            "drafter",
            "claude-sonnet-5-5",
            ModelType::Chat,
            *at - 2400,
            *at,
            (6400, 320),
            Some(24_000),
        );
        entries.push(EntryView::Model {
            author: DRAFTER.into(),
            role: Some("drafter".into()),
            model_type: ModelType::Chat,
            model: "claude-sonnet-5-5".into(),
            input_tokens: 6400,
            output_tokens: 320,
            image_tokens: 0,
            ms: Some(2400),
            cost_micros: Some(24_000),
            at: Some(*at),
            span: Some(span),
        });
    };
    let mut turn_open = false;
    for line in lines {
        match line {
            Line::User(text) => {
                at += 20_000;
                turn_open = false;
                trace.turn(DRAFTER, at);
                entries.push(EntryView::User {
                    text: text.into(),
                    at: Some(at),
                    images: Vec::new(),
                });
            }
            Line::Agent(text) => {
                model(&mut entries, &mut trace, &mut at);
                turn_open = true;
                entries.push(EntryView::Agent {
                    author: DRAFTER.into(),
                    text: text.into(),
                });
            }
            Line::Tool(name, state) => {
                if !turn_open {
                    model(&mut entries, &mut trace, &mut at);
                    turn_open = true;
                }
                ids += 1;
                at += 300;
                let parent = trace.parent();
                let span = trace.call(
                    parent,
                    name,
                    SpanKind::Tool,
                    at - 300,
                    state.map(|_| at),
                    state == Some(false),
                );
                trace.tool_call(&span, &format!("c{ids}"));
                entries.push(EntryView::Tool {
                    id: format!("c{ids}"),
                    author: DRAFTER.into(),
                    name: name.into(),
                    state: match state {
                        Some(true) => ToolCallState::Done,
                        Some(false) => ToolCallState::Failed,
                        None => ToolCallState::Pending,
                    },
                    summary: String::new(),
                    ms: state.map(|_| 300),
                    card: None,
                    span: Some(span),
                    input: Vec::new(),
                    error: None,
                    needs_sign_in: None,
                    output: Vec::new(),
                });
            }
            Line::Card(name, card) => {
                model(&mut entries, &mut trace, &mut at);
                turn_open = true;
                ids += 1;
                let parent = trace.parent();
                let span = trace.call(parent, name, SpanKind::Tool, at, Some(at + 4), false);
                trace.tool_call(&span, &format!("c{ids}"));
                entries.push(EntryView::Tool {
                    id: format!("c{ids}"),
                    author: DRAFTER.into(),
                    name: name.into(),
                    state: ToolCallState::Done,
                    summary: String::new(),
                    ms: Some(4),
                    card: Some(card),
                    span: Some(span),
                    input: Vec::new(),
                    error: None,
                    needs_sign_in: None,
                    output: Vec::new(),
                });
            }
            Line::Subagent(run) => {
                turn_open = true;
                if let EntryView::Subagent { agent, seconds, .. } = run.as_ref() {
                    ids += 1;
                    let ms = (seconds.unwrap_or(0.0) * 1000.0) as i64;
                    let parent = trace.parent();
                    let span = trace.call(
                        parent,
                        &format!("agent__{agent}"),
                        SpanKind::Agent,
                        at,
                        Some(at + ms),
                        false,
                    );
                    trace.tool_call(&span, &format!("c{ids}"));
                    let half = ms / 2;
                    trace.model(
                        Some(span.clone()),
                        "drafter",
                        "claude-sonnet-5-5",
                        ModelType::Chat,
                        at,
                        at + half / 2,
                        (8200, 640),
                        Some(34_000),
                    );
                    let check = trace.call(
                        Some(span.clone()),
                        "builtin__try_tool",
                        SpanKind::Tool,
                        at + half / 2,
                        Some(at + half),
                        false,
                    );
                    trace.model(
                        Some(check),
                        "judge",
                        "claude-haiku-4-5",
                        ModelType::Decision,
                        at + half / 2,
                        at + half,
                        (900, 1),
                        Some(400),
                    );
                    trace.model(
                        Some(span.clone()),
                        "drafter",
                        "claude-sonnet-5-5",
                        ModelType::Chat,
                        at + half,
                        at + ms,
                        (8200, 640),
                        Some(34_000),
                    );
                    at += ms;
                    entries.push(EntryView::Tool {
                        id: format!("c{ids}"),
                        author: DRAFTER.into(),
                        name: format!("agent__{agent}"),
                        state: ToolCallState::Done,
                        summary: String::new(),
                        ms: Some(ms as u64),
                        card: None,
                        span: Some(span),
                        input: Vec::new(),
                        error: None,
                        needs_sign_in: None,
                        output: Vec::new(),
                    });
                }
                entries.push(*run);
            }
        }
    }
    SessionView {
        summary: SessionSummary {
            id: "draft-fixture".into(),
            title: "Release briefing".into(),
            message_count: entries.len() as i64,
            updated_at: at,
            owner: "front_desk".into(),
            active: DRAFTER.into(),
            ..SessionSummary::default()
        },
        entries,
        usage: Vec::new(),
        attachments: Vec::new(),
        editable: Default::default(),
        spans: trace.finish(at),
        live: None,
    }
}

pub const REQUEST: &str = "I want something that tells the team what changed since the last release, and flags anything risky.";

pub const SAVED: &str = "saved .dive/tools/changelog_section.yaml, .dive/plans/summarize_prs.yaml, .dive/plans/release_digest.yaml, .dive/agents/release_desk.yaml";

pub fn stage(name: &str) -> Option<(DraftNetwork, SessionView)> {
    let request = Line::User(REQUEST);
    let interview = |confidence: u8,
                     missing: &str,
                     question: Option<&str>,
                     guess: Option<&str>,
                     facts: Vec<DraftFact>| DraftInterview {
        reply: String::new(),
        confidence,
        missing: missing.into(),
        question: question.map(str::to_string),
        guess: guess.map(str::to_string),
        facts,
        confirmed: false,
    };
    let known = vec![
        fact(
            "Outcome",
            "Ask in chat, get a briefing since the last release",
            FactState::Known,
        ),
        fact(
            "Success",
            "One line per PR; upgrade-breaking ones flagged with why",
            FactState::Known,
        ),
        fact(
            "Risky means",
            "Config keys, file formats, CLI flags, packs",
            FactState::Known,
        ),
        fact(
            "Constraint",
            "Small models; one PR per step",
            FactState::Known,
        ),
        fact(
            "Out of scope",
            "Slack, writing the CHANGELOG, code quality",
            FactState::Known,
        ),
    ];
    let sketch_network = |nodes: Vec<DraftNode>| DraftNetwork {
        restate: Some(restate()),
        nodes,
        edges: edges(),
        interview: Some(interview(95, "", None, None, known.clone())),
        ..DraftNetwork::default()
    };
    let subagent =
        |agent: &str, node: &str, tools: &[&str], status: &str, summary: &str, seconds: f64| {
            Line::Subagent(Box::new(EntryView::Subagent {
                caller: DRAFTER.into(),
                agent: agent.into(),
                finished: true,
                steps: tools.len() * 2,
                node: Some(node.into()),
                tools: tools.iter().map(|t| (t.to_string(), Some(true))).collect(),
                status: Some(status.into()),
                summary: Some(summary.into()),
                is_error: false,
                seconds: Some(seconds),
            }))
        };
    Some(match name {
        "empty" => (DraftNetwork::default(), session(Vec::new())),
        "working" => (DraftNetwork::default(), session(vec![request])),
        "interview" => (
            DraftNetwork {
                interview: Some(interview(
                    55,
                    "what counts as risky",
                    Some("What makes a change risky to you?"),
                    Some("Anything that makes users change something when they upgrade: config keys, file formats, CLI flags."),
                    vec![
                        fact("Outcome", "A briefing on what changed since the last release", FactState::Known),
                        fact("Who", "The team, right before shipping", FactState::Known),
                        fact("Where", "Asked for in chat, on demand", FactState::Known),
                        fact("Risky means", "Upgrade-breaking: config, formats, CLI flags", FactState::Asking),
                        fact("Success", "", FactState::Missing),
                        fact("Out of scope", "Posting to Slack", FactState::Known),
                    ],
                )),
                ..DraftNetwork::default()
            },
            session(vec![
                request,
                Line::Tool("plan__search_tools", Some(true)),
                Line::Tool("builtin__catalog_tools", Some(true)),
                Line::Tool("builtin__score_candidates", Some(true)),
                Line::Tool("builtin__describe_tools", Some(false)),
                Line::Tool("workbench__list_artifacts", Some(true)),
                Line::Tool("workbench__set_interview", Some(true)),
                interview_card(
                        "My read: a briefing the team reads before shipping, drawn from what merged since the last release.",
                        35,
                        "where the team reads it, what counts as risky",
                        "Where does the team read it: by asking in a chat here, as a Slack post, or as a file in the repo?",
                        "Asking in a chat here, right before a release. Posting it to Slack is a second step you'd add later.",
                    ),
                Line::User("Chat here. Slack can wait."),
                interview_card(
                        "Then it's an on-demand briefing in chat, and Slack is out of scope.",
                        55,
                        "what counts as risky",
                        "What makes a change risky to you?",
                        "Anything that makes users change something when they upgrade: config keys, file formats, CLI flags. Not the size of the diff.",
                    ),
            ]),
        ),
        "pushback" => (
            DraftNetwork {
                interview: Some(interview(80, "", None, None, known.clone())),
                designs: Some(DraftDesigns {
                    yours: DraftDesign {
                        title: "One agent on Opus".into(),
                        model: Some("opus-5-5".into()),
                        nodes: vec![(DraftKind::Agent, "release_agent".into())],
                        lines: vec![
                            "1 agent · 14 GitHub tools".into(),
                            "Per question: 1 large turn that reads ~38 diffs".into(),
                            "Testable as one piece".into(),
                        ],
                        principles: Vec::new(),
                    },
                    suggested: DraftDesign {
                        title: "A small agent and a digest plan".into(),
                        model: None,
                        nodes: vec![
                            (DraftKind::Agent, "release_desk".into()),
                            (DraftKind::Plan, "release_digest".into()),
                            (DraftKind::Plan, "summarize_prs".into()),
                            (DraftKind::Tool, "changelog_section".into()),
                        ],
                        lines: vec![
                            "1 small agent · 2 plans · 1 tool".into(),
                            "Per question: 1 small turn, 38 summaries and 38 risk checks on small models, 8 at a time, 1 reduce".into(),
                            "Each plan tests on its own".into(),
                        ],
                        principles: vec!["Map/reduce".into(), "Smallest model".into(), "Concurrency".into(), "Compose".into()],
                    },
                }),
                ..DraftNetwork::default()
            },
            session(vec![
                Line::User("Honestly, can we just make one agent on Opus with all the GitHub tools? Seems simpler."),
                agent("I'd push back on that.\n\nThat agent reads every PR since the release on the largest model, each time someone asks: one long Opus turn over about 38 diffs, and nothing you can test in pieces.\n\nThe same briefing comes from a small agent that calls a plan: 38 one-line summaries on `fast`, 8 at a time, a risk check per PR on `judge`, and one short reduce. No step reads more than one PR, and the big model never runs.\n\nWhich do you want? I'll build either."),
            ]),
        ),
        "restate" => (
            DraftNetwork {
                interview: Some(DraftInterview {
                    confirmed: true,
                    ..interview(95, "", None, None, known.clone())
                }),
                ..DraftNetwork::default()
            },
            session(vec![
                Line::User("Go with your design."),
                Line::Card(
                    "workbench__set_interview",
                    ToolCard::Restate {
                        intro: "Here's what I think you want:".into(),
                        facts: known.clone(),
                    },
                ),
                Line::User("Yes"),
                Line::Card(
                    "workbench__set_sketch",
                    ToolCard::Confirmed {
                        confidence: Some(95),
                    },
                ),
            ]),
        ),
        "sketch" => (
            sketch_network(sketched([NodeStatus::Sketched; 4])),
            session(vec![
                Line::Card(
                    "workbench__set_sketch",
                    ToolCard::Confirmed {
                        confidence: Some(95),
                    },
                ),
                Line::Tool("workbench__set_sketch", Some(true)),
                agent("The sketch is on the right. The only agent is `release_desk` on a small model; everything that reads PRs is a plan, so each piece can be tested and tuned alone.\n\n`release_digest` exits early when nothing merged, and routes: with no risky PRs it skips the risk section entirely.\n\nBuild it?"),
            ]),
        ),
        "feedback" => {
            let mut nodes = sketched([NodeStatus::Sketched, NodeStatus::Sketched, NodeStatus::Changed, NodeStatus::Sketched]);
            nodes[2].note = Some("Changed: no route; the risk section is always written".into());
            let mut proposed = node("post_message", DraftKind::Tool, NodeStatus::Proposed);
            proposed.note = Some("slack__tool__post_message · proposed, waiting on your answer".into());
            nodes.push(proposed);
            let mut facts = known.clone();
            facts[4] = DraftFact {
                label: "Out of scope".into(),
                text: "reopened by your request".into(),
                state: FactState::Asking,
                previous: Some("Posting to Slack".into()),
            };
            (
                DraftNetwork {
                    interview: Some(interview(70, "when it posts, and who sees it first", Some("Should it post on its own when a release is published, or only when someone asks release_desk to post the briefing?"), Some("Only when asked."), facts)),
                    ..sketch_network(nodes)
                },
                session(vec![
                    agent("The sketch is on the right. Build it?"),
                    Line::User("Drop the route. Always include the risk section, even when it's empty."),
                    Line::Tool("workbench__set_sketch", Some(true)),
                    agent("Done. `release_digest` always writes a risk section and says \u{201c}none\u{201d} when nothing qualifies. It costs nothing extra: the reduce writes it either way."),
                    Line::User("Can it also post the briefing to #releases in Slack?"),
                    interview_card(
                        "That reopens the restate: posting to Slack was out of scope. Before I change the sketch:",
                        70,
                        "when it posts, and who sees it first",
                        "Should it post on its own when a release is published, or only when someone asks release_desk to post the briefing?",
                        "Only when asked, so a briefing nobody has read never reaches the channel. That adds slack__tool__post_message to release_desk and no model call.",
                    ),
                ]),
            )
        }
        "build" => {
            let mut nodes = sketched([NodeStatus::Ready, NodeStatus::Ready, NodeStatus::Question, NodeStatus::Sketched]);
            nodes[0].note = Some("tool_drafter · tried on v0.16.0".into());
            nodes[1].note = Some("plan_drafter · valid".into());
            nodes[2].note = Some("plan_drafter is waiting on your answer".into());
            nodes[3].note = Some("agent_drafter, after release_digest".into());
            (
                sketch_network(nodes),
                session(vec![
                    Line::User("Build it."),
                    subagent("tool_drafter", "changelog_section", &["workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted and tried on v0.16.0 → 14 lines.", 4.2),
                    subagent("plan_drafter", "summarize_prs", &["workbench__describe_tool", "workbench__set_artifact", "workbench__set_artifact"], "drafted", "Drafted: map over PRs on fast, concurrency 8, each item pruned to title, body and file list. Valid.", 11.8),
                    subagent("plan_drafter", "release_digest", &["workbench__describe_tool"], "question", "Returned a question instead of guessing: which counts as the last release?", 3.1),
                    interview_card(
                        "One gap in the sketch before I go on.",
                        90,
                        "which release to compare against",
                        "Which counts as the last release: the latest GitHub release, or the latest git tag?",
                        "The latest GitHub release. Your tags include release candidates like v0.16.0-rc, which would cut the briefing short.",
                    ),
                ]),
            )
        }
        "validate" => (
            DraftNetwork {
                tests: vec![DraftTest {
                    entry: "release_desk".into(),
                    message: "What changed since the last release?".into(),
                    passed: false,
                    ran: vec!["release_desk".into(), "plan__release_digest".into()],
                    answer: "11 of 38 PRs flagged risky; the filter judged diff size, not the restate's criteria.".into(),
                    reason: None,
                }],
                testing: Some("release_desk".into()),
                ..sketch_network(needs_token(sketched([NodeStatus::Ready, NodeStatus::Ready, NodeStatus::Failed, NodeStatus::Ready])))
            },
            session(vec![
                Line::User("The latest GitHub release."),
                Line::Tool("workbench__test_network", Some(false)),
                agent("Too many flags. The risk check judged by diff size; the restate says risky means config keys, file formats, CLI flags and packs."),
                subagent("plan_drafter", "release_digest", &["workbench__set_artifact"], "drafted", "Revised the risk filter's question to the restate's four criteria.", 6.4),
                Line::Tool("workbench__test_network", None),
            ]),
        ),
        "tool-test" | "tool-test-secret" | "tested" => {
            let mut nodes = sketched([NodeStatus::Drafted, if name == "tested" { NodeStatus::Ready } else { NodeStatus::Drafted }, NodeStatus::Sketched, NodeStatus::Sketched]);
            nodes[0].note = Some(if name == "tool-test" { "tool_drafter is trying it on v0.16.0".into() } else { "tool_drafter · tried on v0.16.0".into() });
            if name != "tool-test" {
                nodes[1].note = Some(if name == "tested" { "plan_drafter · tried on 3 PRs".into() } else { "plan_drafter is waiting on a test run".into() });
            }
            (
                sketch_network(nodes),
                session(vec![
                    Line::User("Build it."),
                    subagent("tool_drafter", "changelog_section", &["workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted. Trying it once on v0.16.0 before moving on.", 3.4),
                    if name == "tool-test" {
                        agent("`changelog_section` is drafted. It only reads CHANGELOG.md, so the test is safe to run.")
                    } else {
                        subagent("plan_drafter", "summarize_prs", &["workbench__describe_tool", "workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted: map over PRs on fast, concurrency 8. Trying it on the 3 latest PRs.", 9.6)
                    },
                ]),
            )
        }
        "network-test" | "secrets-wait" => {
            let mut network = sketch_network(sketched([NodeStatus::Ready; 4]));
            if name == "secrets-wait" {
                network = DraftNetwork {
                    waiting_on_secrets: true,
                    test_secrets: vec![loon_dive_ipc::TestSecret {
                        name: "GITHUB_TOKEN".into(),
                        tools: vec!["summarize_prs".into(), "release_digest".into()],
                        description: Some("A GitHub token that can read loon-rocks/dive. Create one at github.com/settings/tokens.".into()),
                        set: false,
                    }],
                    ..sketch_network(needs_token(sketched([NodeStatus::Ready; 4])))
                };
            }
            (
                network,
                session(vec![
                    Line::User("The latest GitHub release."),
                    subagent("plan_drafter", "release_digest", &["workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted: compares against the latest GitHub release, not tags.", 7.2),
                    subagent("agent_drafter", "release_desk", &["workbench__set_artifact"], "drafted", "Drafted on fast; calls plan__release_digest only.", 4.0),
                    if name == "secrets-wait" {
                        agent("Every node is drafted. The test needs `GITHUB_TOKEN`, which isn't set for this project yet. Set it and I'll run the test, or skip testing and save untested.")
                    } else {
                        agent("Every node is drafted. Next I run the whole network once from `release_desk`, on each agent's own model.")
                    },
                ]),
            )
        }
        "network-tested" => (
            DraftNetwork {
                testing: Some("release_desk".into()),
                ..sketch_network(sketched([NodeStatus::Ready; 4]))
            },
            session(vec![
                Line::User("The latest GitHub release."),
                subagent("plan_drafter", "release_digest", &["workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted: compares against the latest GitHub release, not tags.", 7.2),
                subagent("agent_drafter", "release_desk", &["workbench__set_artifact"], "drafted", "Drafted on fast; calls plan__release_digest only.", 4.0),
                agent("Every node is drafted. Next I run the whole network once from `release_desk`, on each agent's own model."),
            ]),
        ),
        "skip" | "saved-untested" => (
            if name == "skip" {
                sketch_network(needs_token(sketched([NodeStatus::Ready; 4])))
            } else {
                DraftNetwork::default()
            },
            session(vec![
                agent("Every node is drafted. The test needs `GITHUB_TOKEN`, which isn't set for this project yet. Set it and I'll run the test, or skip testing and save untested."),
                Line::User("Skip testing for now. Offer to save the build untested."),
                agent("Saving untested: nothing has run end to end, so the first real question is the first test. Approve the save below."),
            ]),
        ),
        "save" | "saved" => (
            DraftNetwork {
                tests: vec![DraftTest {
                    entry: "release_desk".into(),
                    message: "What changed since the last release?".into(),
                    passed: true,
                    ran: vec!["release_desk".into(), "plan__release_digest".into(), "plan__summarize_prs".into()],
                    answer: "38 PRs merged since v0.16.0.".into(),
                    reason: None,
                }],
                tested: true,
                ..sketch_network(sketched([NodeStatus::Ready; 4]))
            },
            session(vec![
                Line::Tool("workbench__test_network", Some(true)),
                Line::Card(
                    "workbench__test_network",
                    ToolCard::Test {
                        entry: "release_desk".into(),
                        passed: true,
                        answer: "38 PRs merged since v0.16.0. Packs install from git; pack authors get new, check, run, test and release.\n\n**Risky:** PR 163 moves github and slack tools into packs, so `[tools].packs` configs must migrate. PR 171 renames tools to `github__tool__*`.".into(),
                    },
                ),
                agent("The test passed: 78 calls, all on small models, none reading more than one PR. Save the network when you're ready."),
            ]),
        ),
        _ => return None,
    })
}

fn run_question(
    id: u64,
    step: &str,
    detail: loon_dive_ipc::TestRunDetail,
) -> crate::shell::transcript::Question {
    let schema = serde_json::json!({
        "type": "object",
        "required": ["run"],
        "properties": {"run": {"type": "boolean", "description": "Run it now?"}}
    });
    crate::shell::transcript::Question {
        id,
        step: step.into(),
        prompt: String::new(),
        fields: crate::shell::ask::fields(&schema),
        default: Some(serde_json::json!({"run": true})),
        detail: Some(loon_dive_ipc::AskDetail::TestRun(Box::new(detail))),
    }
}

fn changelog_test() -> loon_dive_ipc::TestRunDetail {
    loon_dive_ipc::TestRunDetail {
        tool: "user__changelog_section".into(),
        purpose: Some("Check it returns the v0.16.0 section of CHANGELOG.md.".into()),
        runs: loon_dive_ipc::TestRunKind::Exec,
        program: Some("python3".into()),
        command: Some("python3 -c '\nimport sys, re, json\nversion = sys.argv[1]\ntext = open(\"CHANGELOG.md\").read()\nparts = re.split(r\"^## \", text, flags=re.M)\nhit = next((p for p in parts if p.startswith(version)), \"\")\nprint(json.dumps({\"section\": hit.strip()}))\n' '{{input.version}}'".into()),
        input: serde_json::json!({"version": "v0.16.0"}),
        effects: loon_dive_ipc::TestEffects {
            writes: Some(false),
            network: Some(false),
        },
        flagged: Vec::new(),
        secrets: Vec::new(),
        unset: Vec::new(),
        read_only: Some(true),
        uses: Vec::new(),
    }
}

fn summarize_test(unset: bool) -> loon_dive_ipc::TestRunDetail {
    loon_dive_ipc::TestRunDetail {
        tool: "plan__summarize_prs".into(),
        purpose: Some("Check it writes one line for each of the 3 most recent merged PRs.".into()),
        runs: loon_dive_ipc::TestRunKind::Plan,
        program: None,
        command: None,
        input: serde_json::json!({"repo": "loon-rocks/dive", "limit": 3}),
        effects: loon_dive_ipc::TestEffects {
            writes: Some(false),
            network: Some(true),
        },
        flagged: Vec::new(),
        secrets: vec!["GITHUB_TOKEN".into()],
        unset: if unset {
            vec!["GITHUB_TOKEN".into()]
        } else {
            Vec::new()
        },
        read_only: None,
        uses: vec!["github__tool__gh_pr_list".into(), "builtin__infer".into()],
    }
}

fn network_test() -> loon_dive_ipc::TestRunDetail {
    loon_dive_ipc::TestRunDetail {
        tool: "agent__release_desk".into(),
        purpose: Some("Ask release_desk what changed since the last release, end to end, on each agent's own model.".into()),
        runs: loon_dive_ipc::TestRunKind::Agent,
        program: None,
        command: None,
        input: serde_json::json!({"message": "What changed since the last release?"}),
        effects: loon_dive_ipc::TestEffects {
            writes: Some(false),
            network: Some(true),
        },
        flagged: Vec::new(),
        secrets: vec!["GITHUB_TOKEN".into()],
        unset: Vec::new(),
        read_only: None,
        uses: vec![
            "plan__release_digest".into(),
            "plan__summarize_prs".into(),
            "user__changelog_section".into(),
        ],
    }
}

fn tested(
    detail: loon_dive_ipc::TestRunDetail,
    approval: loon_dive_ipc::TestApproval,
) -> crate::shell::transcript::Line {
    crate::shell::transcript::Line::Tested {
        detail: Box::new(detail),
        approval,
    }
}

pub fn live(name: &str) -> Option<crate::shell::transcript::Transcript> {
    use loon_dive_ipc::TestApproval;
    let (question, lines) = match name {
        "tool-test" => (
            Some(run_question(9101, "try_tool", changelog_test())),
            Vec::new(),
        ),
        "tool-test-secret" => (
            Some(run_question(9102, "try_tool", summarize_test(true))),
            vec![tested(changelog_test(), TestApproval::Automatic)],
        ),
        "tested" => (
            None,
            vec![
                tested(changelog_test(), TestApproval::Automatic),
                tested(summarize_test(false), TestApproval::Requested),
            ],
        ),
        "network-test" => (
            Some(run_question(9103, "test_network", network_test())),
            vec![
                tested(changelog_test(), TestApproval::Automatic),
                tested(summarize_test(false), TestApproval::Requested),
            ],
        ),
        "network-tested" => (None, vec![tested(network_test(), TestApproval::AllInChat)]),
        "skip" => {
            let schema = serde_json::json!({
                "type": "object",
                "required": ["save"],
                "properties": {"save": {"type": "boolean", "description": "Save?"}}
            });
            (
                Some(crate::shell::transcript::Question {
                    id: 9104,
                    step: "save_network".into(),
                    prompt: "Save the network untested: 4 files?\n- tool changelog_section \u{2192} .dive/tools/changelog_section.yaml\n- plan summarize_prs \u{2192} .dive/plans/summarize_prs.yaml\n- plan release_digest \u{2192} .dive/plans/release_digest.yaml\n- agent release_desk \u{2192} .dive/agents/release_desk.yaml".into(),
                    fields: crate::shell::ask::fields(&schema),
                    default: Some(serde_json::json!({"save": true})),
                    detail: None,
                }),
                Vec::new(),
            )
        }
        _ => return None,
    };
    Some(crate::shell::transcript::Transcript {
        question,
        lines,
        waiting_since: (name == "network-tested").then(js_sys::Date::now),
        ..crate::shell::transcript::Transcript::default()
    })
}

pub const SAVED_UNTESTED: &str = "saved .dive/tools/changelog_section.yaml, .dive/plans/summarize_prs.yaml, .dive/plans/release_digest.yaml, .dive/agents/release_desk.yaml (untested)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_board_stage_has_a_fixture() {
        for name in [
            "interview",
            "pushback",
            "restate",
            "sketch",
            "feedback",
            "build",
            "validate",
            "save",
        ] {
            let (network, view) = stage(name).unwrap();
            assert!(!network.is_empty(), "{name}");
            assert!(!view.entries.is_empty(), "{name}");
        }
        assert!(stage("bogus").is_none());
    }
}
