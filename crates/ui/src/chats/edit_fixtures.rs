use super::{CallDetail, PaneView};
use crate::shell::transcript::{Question, Transcript};
use loon_dive_ipc::ModelType;
use loon_dive_ipc::{
    AttachmentState, AttachmentView, DraftEdge, DraftKind, DraftNetwork, DraftNode, DraftRestate,
    DraftTest, EditItem, EditRole, EntryView, EvidenceView, NetworkAttachmentView, NodeStatus,
    SessionSummary, SessionView, SpanKind, SpanView, ToolCallState, ToolCard, ValueField,
};

pub struct Staged {
    pub view: SessionView,
    pub source: Option<SessionSummary>,
    pub pane: PaneView,
    pub question: Option<Question>,
    pub skipped: bool,
    pub call: Option<CallDetail>,
    pub ran: Vec<crate::shell::transcript::Line>,
}

const EDITOR: &str = "network_editor";
const START: i64 = 1_792_339_000_000;
const SOURCE_ID: &str = "4c1f2e9ab7d3";
const SOURCE_TITLE: &str = "With the latest macOS release, how do I get native tabs in Ghostty?";

const PLAN_BASE: &str = "version: 2\nidentifier: scored_search\nname: Scored search\ndescription: Searches the web for a query and ranks the results by how well they answer it.\ninput_schema:\n  type: object\n  properties:\n    query: {type: string}\n    time_range: {type: string}\nsteps:\n  - id: search\n    tool_name: web__tool__search\n    input:\n      query: \"{{input.query}}\"\n      time_range: \"{{input.time_range}}\"\n  - id: score\n    tool_name: builtin__infer\n    input:\n      question: How well does each result answer the query?\n  - id: top\n    tool_name: filter\nfinish: output\n";

const TOOL_BASE: &str = "version: 2\nname: search\ndescription: Searches SearXNG and returns the top results.\nkind: http\nurl: ${SEARXNG_URL}/search\nargs:\n  q: ${query}\n  categories: ${categories}\n  time_range: ${time_range}\n  format: json\n";

fn plan_edited() -> String {
    PLAN_BASE.replace(
        "      time_range: \"{{input.time_range}}\"\n",
        "      time_range: \"{{input.time_range | default: null}}\"\n",
    )
}

fn tool_edited() -> String {
    TOOL_BASE.replace(
        "  time_range: ${time_range}\n  format: json\n",
        "  time_range: ${time_range:-}\n  format: json\nomit_empty: [time_range]\n",
    )
}

fn field(key: &str, text: &str) -> ValueField {
    ValueField {
        key: key.into(),
        preview: text.into(),
        text: text.into(),
        ..Default::default()
    }
}

fn evidence() -> EvidenceView {
    EvidenceView {
        session: SOURCE_ID.into(),
        call: Some("toolu_01HfQ9".into()),
        item: EditItem {
            kind: DraftKind::Plan,
            name: "scored_search".into(),
        },
        input: serde_json::json!({"query": "ghostty macos tab style config", "categories": "general"}),
        output: None,
        error: Some("400 Bad Request: time_range must be one of day, week, month, year".into()),
        input_fields: vec![
            field("query", "ghostty macos tab style config"),
            field("categories", "general"),
        ],
        output_fields: Vec::new(),
    }
}

fn node(name: &str, kind: DraftKind, origin: &str, edited: bool, status: NodeStatus) -> DraftNode {
    let (base, after, path, pack) = match kind {
        DraftKind::Tool => (
            TOOL_BASE.to_string(),
            tool_edited(),
            "~/.config/dive/packs/web/tools/search.yaml",
            Some("web".to_string()),
        ),
        _ => (
            PLAN_BASE.to_string(),
            plan_edited(),
            "~/.config/dive/plans/scored_search.yaml",
            None,
        ),
    };
    DraftNode {
        name: name.into(),
        kind,
        job: String::new(),
        model: None,
        principles: Vec::new(),
        takes: String::new(),
        returns: String::new(),
        change: String::new(),
        role: loon_dive_ipc::EditRole::AsIs,
        sketched: false,
        status,
        yaml: Some(if edited { after } else { base.clone() }),
        problems: Vec::new(),
        last_run: None,
        builder: None,
        note: None,
        secrets: Vec::new(),
        origin: origin.into(),
        pack,
        path: Some(path.into()),
        base: Some(base),
        changed: edited,
    }
}

fn attachments(network: DraftNetwork) -> Vec<AttachmentView> {
    vec![
        AttachmentView::Network(NetworkAttachmentView {
            state: AttachmentState::Open,
            saved: None,
            network,
            item: None,
        }),
        AttachmentView::Evidence(evidence()),
    ]
}

enum Line {
    User(&'static str),
    Agent(&'static str),
    Tool(&'static str),
    Builder(&'static str, &'static str, &'static str, f64),
    Card(ToolCard),
    Named(&'static str, ToolCard),
}

fn session(title: &str, lines: Vec<Line>) -> SessionView {
    let mut entries = Vec::new();
    let mut at = START;
    let mut ids = 0;
    let mut trace = super::fixtures::Trace::new();
    let model = |entries: &mut Vec<EntryView>, trace: &mut super::fixtures::Trace, at: &mut i64| {
        *at += 2100;
        let parent = trace.parent();
        let span = trace.model(
            parent,
            "chat",
            "claude-sonnet-5-5",
            ModelType::Chat,
            *at - 2100,
            *at,
            (7200, 410),
            Some(27_000),
        );
        entries.push(EntryView::Model {
            author: EDITOR.into(),
            role: Some("chat".into()),
            model_type: ModelType::Chat,
            model: "claude-sonnet-5-5".into(),
            input_tokens: 7200,
            output_tokens: 410,
            image_tokens: 0,
            ms: Some(2100),
            cost_micros: Some(27_000),
            at: Some(*at),
            span: Some(span),
        });
    };
    let mut tool = |entries: &mut Vec<EntryView>,
                    trace: &mut super::fixtures::Trace,
                    at: &mut i64,
                    name: String,
                    ms: u64,
                    card: Option<ToolCard>| {
        ids += 1;
        let kind = if name.starts_with("agent__") {
            SpanKind::Agent
        } else if name.starts_with("plan__") {
            SpanKind::Plan
        } else {
            SpanKind::Tool
        };
        let parent = trace.parent();
        let span = trace.call(parent, &name, kind, *at, Some(*at + ms as i64), false);
        trace.tool_call(&span, &format!("e{ids}"));
        if kind == SpanKind::Agent {
            trace.model(
                Some(span.clone()),
                "drafter",
                "claude-haiku-5-5",
                ModelType::Chat,
                *at,
                *at + ms as i64 / 2,
                (5400, 380),
                Some(6_000),
            );
        }
        *at += ms as i64;
        entries.push(EntryView::Tool {
            id: format!("e{ids}"),
            author: EDITOR.into(),
            name,
            state: ToolCallState::Done,
            summary: String::new(),
            ms: Some(ms),
            card,
            span: Some(span),
            input: Vec::new(),
            error: None,
            needs_sign_in: None,
            output: Vec::new(),
        });
    };
    for line in lines {
        match line {
            Line::User(text) => {
                at += 30_000;
                trace.turn(EDITOR, at);
                entries.push(EntryView::User {
                    text: text.into(),
                    at: Some(at),
                    images: Vec::new(),
                });
            }
            Line::Agent(text) => {
                model(&mut entries, &mut trace, &mut at);
                entries.push(EntryView::Agent {
                    author: EDITOR.into(),
                    text: text.into(),
                });
            }
            Line::Tool(name) => {
                model(&mut entries, &mut trace, &mut at);
                tool(&mut entries, &mut trace, &mut at, name.into(), 40, None);
            }
            Line::Builder(agent, node, summary, seconds) => {
                let ms = (seconds * 1000.0) as u64;
                tool(
                    &mut entries,
                    &mut trace,
                    &mut at,
                    format!("agent__{agent}"),
                    ms,
                    None,
                );
                entries.push(EntryView::Subagent {
                    caller: EDITOR.into(),
                    agent: agent.into(),
                    finished: true,
                    steps: 4,
                    node: Some(node.into()),
                    tools: vec![
                        ("workbench__show_artifact".into(), Some(true)),
                        ("workbench__set_artifact".into(), Some(true)),
                    ],
                    status: Some("drafted".into()),
                    summary: Some(summary.into()),
                    is_error: false,
                    seconds: Some(seconds),
                });
            }
            Line::Named(name, card) => {
                model(&mut entries, &mut trace, &mut at);
                tool(
                    &mut entries,
                    &mut trace,
                    &mut at,
                    name.into(),
                    60,
                    Some(card),
                );
            }
            Line::Card(card) => {
                model(&mut entries, &mut trace, &mut at);
                tool(
                    &mut entries,
                    &mut trace,
                    &mut at,
                    "workbench__test_network".into(),
                    2300,
                    Some(card),
                );
            }
        }
    }
    SessionView {
        summary: SessionSummary {
            id: "edit-fixture".into(),
            title: title.into(),
            message_count: entries.len() as i64,
            updated_at: at,
            owner: EDITOR.into(),
            active: EDITOR.into(),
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

const PROPOSAL: &str = "**What went wrong.** `scored_search` passes `time_range` straight through to `web__tool__search`. The question didn't ask for a time range, so the plan sent an empty string, and SearXNG only accepts `day`, `week`, `month` or `year`.\n\n**What I'd change.** In the plan, only send `time_range` when the input has one:\n\n```yaml\n    time_range: \"{{input.time_range | default: null}}\"\n```\n\nThe tool should also leave out an empty `time_range`, so other callers are safe too. That's a second item, and I'll ask before I attach it.\n\n**Test.** Rerun the failed call: `ghostty macos tab style config`, no time range.\n\nGo, or tell me what to change?";

fn proposal() -> Vec<Line> {
    vec![
        Line::Tool("workbench__show_artifact"),
        Line::Agent(PROPOSAL),
    ]
}

fn source() -> Option<SessionSummary> {
    Some(SessionSummary {
        id: SOURCE_ID.into(),
        title: SOURCE_TITLE.into(),
        message_count: 6,
        updated_at: START - 600_000,
        owner: "chat".into(),
        active: "chat".into(),
        ..SessionSummary::default()
    })
}

fn attach_question() -> Question {
    let schema = serde_json::json!({
        "type": "object",
        "required": ["attach"],
        "properties": {"attach": {"type": "boolean", "description": "Go ahead?"}}
    });
    Question {
        id: 9001,
        step: super::edit::ATTACH_STEP.into(),
        prompt: "Attach the tool web__tool__search to this edit? The empty `time_range` reaches SearXNG through this tool. Leaving out empty arguments here covers every plan that calls it, not just this one.".into(),
        fields: crate::shell::ask::fields(&schema),
        default: Some(serde_json::json!({"attach": true})),
        detail: None,
    }
}

const SAVE_NOTE: &str = "python3 -c '\nimport sys, os, json\ntitle, body = sys.argv[1], sys.argv[2]\npath = os.path.join(\"notes\", title + \".md\")\nos.makedirs(\"notes\", exist_ok=True)\nwith open(path, \"w\") as f:\n    f.write(body)\nprint(json.dumps({\"saved\": path}))\n' '{{input.title}}' '{{input.body}}'";

fn test_question(unset: &[&str]) -> Question {
    let schema = serde_json::json!({
        "type": "object",
        "required": ["run"],
        "properties": {"run": {"type": "boolean", "description": "Run it now?"}}
    });
    let secret = !unset.is_empty();
    let detail = loon_dive_ipc::TestRunDetail {
        tool: if secret {
            "user__list_issues"
        } else {
            "user__save_note"
        }
        .into(),
        purpose: Some(
            if secret {
                "Check it lists open issues for loon-rocks/dive with their titles and numbers."
            } else {
                "Check it writes notes/scratch.md and returns the path it saved."
            }
            .into(),
        ),
        runs: loon_dive_ipc::TestRunKind::Exec,
        program: Some(if secret { "curl" } else { "python3" }.into()),
        command: Some(if secret {
            "curl -sf -H 'Authorization: Bearer ${GITHUB_TOKEN}' 'https://api.github.com/repos/{{input.repo}}/issues?state=open'".into()
        } else {
            SAVE_NOTE.into()
        }),
        input: if secret {
            serde_json::json!({"repo": "loon-rocks/dive"})
        } else {
            serde_json::json!({"title": "scratch", "body": "hello"})
        },
        effects: loon_dive_ipc::TestEffects {
            writes: if secret { None } else { Some(true) },
            network: Some(secret),
        },
        flagged: if secret { vec![0] } else { vec![4, 5] },
        secrets: unset.iter().map(|name| name.to_string()).collect(),
        unset: unset.iter().map(|name| name.to_string()).collect(),
        read_only: None,
        uses: Vec::new(),
    };
    Question {
        id: 9002,
        step: "try_tool".into(),
        prompt: String::new(),
        fields: crate::shell::ask::fields(&schema),
        default: Some(serde_json::json!({"run": true})),
        detail: Some(loon_dive_ipc::AskDetail::TestRun(Box::new(detail))),
    }
}

fn tested_lines() -> Vec<crate::shell::transcript::Line> {
    let read = loon_dive_ipc::TestRunDetail {
        tool: "user__read_text_file".into(),
        purpose: Some("Check it returns README.md's text and size.".into()),
        runs: loon_dive_ipc::TestRunKind::Exec,
        program: Some("python3".into()),
        command: Some("python3 -c '\nimport sys, os, json\nraw = sys.argv[1]\nwith open(raw, \"rb\") as f:\n    data = f.read()\nprint(json.dumps({\"size\": len(data)}))\n' '{{input.path}}'".into()),
        input: serde_json::json!({"path": "README.md"}),
        effects: loon_dive_ipc::TestEffects {
            writes: Some(false),
            network: Some(false),
        },
        flagged: Vec::new(),
        secrets: Vec::new(),
        unset: Vec::new(),
        read_only: Some(true),
        uses: Vec::new(),
    };
    let network = loon_dive_ipc::TestRunDetail {
        tool: "agent__note_keeper".into(),
        purpose: Some("Check it files a note and replies with its path.".into()),
        runs: loon_dive_ipc::TestRunKind::Agent,
        program: None,
        command: None,
        input: serde_json::json!({"message": "Save a note called scratch that says hello"}),
        effects: loon_dive_ipc::TestEffects {
            writes: Some(true),
            network: None,
        },
        flagged: Vec::new(),
        secrets: Vec::new(),
        unset: Vec::new(),
        read_only: None,
        uses: vec!["user__save_note".into(), "user__read_text_file".into()],
    };
    vec![
        crate::shell::transcript::Line::Tested {
            detail: Box::new(read),
            approval: loon_dive_ipc::TestApproval::Automatic,
        },
        crate::shell::transcript::Line::Tested {
            detail: Box::new(network),
            approval: loon_dive_ipc::TestApproval::AllInChat,
        },
    ]
}

fn both(status: NodeStatus, edited: bool) -> Vec<DraftNode> {
    vec![
        node("search", DraftKind::Tool, "pack", edited, status),
        node("scored_search", DraftKind::Plan, "file", edited, status),
    ]
}

const SKETCHED: &str = "`scored_search` passes an empty `time_range` straight through to `web__tool__search`, and SearXNG only accepts `day`, `week`, `month` or `year`. The sketch is on the right: the plan sends `time_range` only when the input has one, and the tool leaves an empty one out, so other plans that call it are covered too.\n\nBuild it?";

fn sketched_network() -> DraftNetwork {
    let mut nodes = both(NodeStatus::Drafted, false);
    for node in &mut nodes {
        node.sketched = true;
        node.role = EditRole::Edit;
        node.change = match node.kind {
            DraftKind::Tool => "Leaves out time_range when it's empty".into(),
            _ => "Sends time_range only when the input has one".into(),
        };
    }
    nodes[0].job = "Searches SearXNG and returns the top results".into();
    nodes[1].job = "Searches the web for a query and ranks the results".into();
    nodes.reverse();
    DraftNetwork {
        restate: Some(DraftRestate {
            problem: "scored_search sends an empty time_range, and SearXNG rejects it".into(),
            change: "Send time_range only when there is one, in the plan and in the search tool".into(),
            success: "ghostty macos tab style config, with no time range, returns results instead of a 400".into(),
            out_of_scope: vec!["How results are scored".into(), "Other SearXNG arguments".into()],
            ..DraftRestate::default()
        }),
        nodes,
        edges: vec![DraftEdge {
            from: "scored_search".into(),
            to: "search".into(),
            kind: "calls".into(),
        }],
        ..DraftNetwork::default()
    }
}

fn passed() -> DraftTest {
    DraftTest {
        entry: "scored_search".into(),
        message: "ghostty macos tab style config".into(),
        passed: true,
        ran: vec!["plan__scored_search".into(), "web__tool__search".into()],
        answer: "8 results · top: \u{201c}Ghostty config: macos-titlebar-style = tabs\u{201d}"
            .into(),
        reason: None,
    }
}

fn edited_lines() -> Vec<Line> {
    let mut lines = proposal();
    lines.extend([
        Line::User("Makes sense, but fix it in the tool too so other plans don't hit this."),
        Line::Agent("Agreed. Go, and I'll ask to attach the tool first."),
        Line::User("go"),
        Line::Tool("workbench__load_artifact"),
        Line::Agent("Editing both now."),
        Line::Builder("plan_drafter", "scored_search", "Sends time_range only when the input has one.", 6.2),
        Line::Builder("tool_drafter", "search", "Leaves out time_range when it's empty.", 4.8),
        Line::Agent("Both edits are in, with no problems found. Test reruns the call that failed, against both edits."),
    ]);
    lines
}

pub fn stage(name: &str) -> Option<(Staged, Vec<AttachmentView>)> {
    let title = "Fix plan scored_search";
    Some(match name {
        "edit-proposal" => (
            Staged {
                view: session(title, proposal()),
                source: source(),
                pane: PaneView::Evidence,
                question: None,
                skipped: false,
                ran: Vec::new(),
                call: None,
            },
            attachments(DraftNetwork {
                nodes: vec![node(
                    "scored_search",
                    DraftKind::Plan,
                    "file",
                    false,
                    NodeStatus::Drafted,
                )],
                ..DraftNetwork::default()
            }),
        ),
        "edit-attach" => {
            let mut lines = proposal();
            lines.extend([
                Line::User(
                    "Makes sense, but fix it in the tool too so other plans don't hit this.",
                ),
                Line::Agent("Agreed. The tool needs to be attached first."),
            ]);
            (
                Staged {
                    view: session(title, lines),
                    source: source(),
                    pane: PaneView::Items,
                    question: Some(attach_question()),
                    skipped: false,
                    ran: Vec::new(),
                    call: None,
                },
                attachments(DraftNetwork {
                    nodes: vec![node(
                        "scored_search",
                        DraftKind::Plan,
                        "file",
                        false,
                        NodeStatus::Drafted,
                    )],
                    ..DraftNetwork::default()
                }),
            )
        }
        "edit-test-run" | "edit-test-secret" | "edit-test-ran" => {
            let mut lines = proposal();
            lines.push(Line::Agent("Drafted. Testing it once before you save."));
            let unset: &[&str] = if name == "edit-test-secret" {
                &["GITHUB_TOKEN"]
            } else {
                &[]
            };
            (
                Staged {
                    view: session(title, lines),
                    source: source(),
                    pane: PaneView::Items,
                    question: Some(test_question(unset)),
                    skipped: false,
                    ran: if name == "edit-test-ran" {
                        tested_lines()
                    } else {
                        Vec::new()
                    },
                    call: None,
                },
                attachments(DraftNetwork {
                    nodes: vec![node(
                        "scored_search",
                        DraftKind::Plan,
                        "file",
                        false,
                        NodeStatus::Drafted,
                    )],
                    ..DraftNetwork::default()
                }),
            )
        }
        "edit-sketch" => {
            let mut lines = proposal();
            lines.truncate(1);
            lines.extend([
                Line::Tool("workbench__load_artifact"),
                Line::Tool("workbench__set_sketch"),
                Line::Agent(SKETCHED),
            ]);
            (
                Staged {
                    view: session(title, lines),
                    source: source(),
                    pane: PaneView::Network,
                    question: None,
                    skipped: false,
                    ran: Vec::new(),
                    call: None,
                },
                attachments(sketched_network()),
            )
        }
        "edit-gate" | "edit-skipped" => (
            Staged {
                view: session(title, edited_lines()),
                source: source(),
                pane: PaneView::Items,
                question: None,
                skipped: name == "edit-skipped",
                ran: Vec::new(),
                call: None,
            },
            attachments(DraftNetwork {
                nodes: both(NodeStatus::Drafted, true),
                ..DraftNetwork::default()
            }),
        ),
        "edit-tested" | "edit-save" => {
            let mut lines = edited_lines();
            lines.extend([
                Line::User(super::TEST_EDITS),
                Line::Card(ToolCard::Test {
                    entry: "scored_search".into(),
                    passed: true,
                    answer: passed().answer,
                }),
                Line::Agent("It works now: the same query returns 8 results instead of a 400. Save the edits when you're ready."),
            ]);
            (
                Staged {
                    view: session(title, lines),
                    source: source(),
                    pane: if name == "edit-save" {
                        PaneView::Items
                    } else {
                        PaneView::Evidence
                    },
                    question: None,
                    skipped: false,
                    ran: Vec::new(),
                    call: None,
                },
                attachments(DraftNetwork {
                    nodes: both(NodeStatus::Ready, true),
                    tests: vec![passed()],
                    tested: true,
                    ..DraftNetwork::default()
                }),
            )
        }
        "edit-entry" => {
            let mut view = session(
                SOURCE_TITLE,
                vec![
                    Line::User(SOURCE_TITLE),
                    Line::Tool("plan__scored_search"),
                    Line::Agent("The search failed, so I can't check the latest docs. From memory: set `macos-titlebar-style = tabs` in your Ghostty config."),
                ],
            );
            view.summary.id = SOURCE_ID.into();
            view.summary.owner = "chat".into();
            view.summary.active = "chat".into();
            let mut failed = None;
            for entry in &mut view.entries {
                match entry {
                    EntryView::Tool {
                        id,
                        name,
                        state,
                        author,
                        error,
                        input,
                        ms,
                        ..
                    } if name == "plan__scored_search" => {
                        *state = ToolCallState::Failed;
                        *author = "chat".into();
                        *ms = Some(1200);
                        *error = evidence().error;
                        *input = evidence().input_fields;
                        failed = Some(CallDetail {
                            id: id.clone(),
                            author: "chat".into(),
                            name: name.clone(),
                            failed: true,
                            ms: Some(1200),
                            input: input.clone(),
                            error: error.clone(),
                            output: Vec::new(),
                            finished: true,
                            facts: Vec::new(),
                            model: None,
                            recorded: true,
                            not_sent: Vec::new(),
                        });
                    }
                    EntryView::Agent { author, .. } | EntryView::Model { author, .. } => {
                        *author = "chat".into();
                    }
                    _ => {}
                }
            }
            view.editable.insert(
                "plan__scored_search".into(),
                EditItem {
                    kind: DraftKind::Plan,
                    name: "scored_search".into(),
                },
            );
            (
                Staged {
                    view,
                    source: None,
                    pane: PaneView::Usage,
                    question: None,
                    skipped: false,
                    ran: Vec::new(),
                    call: failed,
                },
                Vec::new(),
            )
        }
        "edit-step" => {
            let (mut staged, attachments) = stage("edit-entry")?;
            let view = &mut staged.view;
            let plan = view
                .spans
                .iter()
                .find(|span| span.name == "plan__scored_search")?
                .clone();
            for span in &mut view.spans {
                if span.kind == SpanKind::Turn {
                    span.name = "chat".into();
                }
                if span.id == plan.id {
                    span.failed = true;
                }
            }
            let from = plan.start_us;
            let step =
                |id: &str, name: &str, path: &str, at: u64, ms: u64, failed: bool| SpanView {
                    id: id.into(),
                    trace: plan.trace.clone(),
                    parent: Some(plan.id.clone()),
                    name: name.into(),
                    kind: SpanKind::Tool,
                    start_us: from + at,
                    end_us: Some(from + at + ms),
                    failed,
                    error: failed.then(|| evidence().error.unwrap_or_default()),
                    input: Vec::new(),
                    output: Vec::new(),
                    model: None,
                    call_id: None,
                    facts: vec![
                        ("step".into(), path.into()),
                        ("plan".into(), "scored_search".into()),
                    ],
                };
            let searched = step("s-search", "user__web_search", "search", 0, 900_000, true);
            view.spans.push(searched.clone());
            view.spans.push(step(
                "s-score",
                "builtin__infer",
                "score",
                900_000,
                300_000,
                false,
            ));
            view.editable.insert(
                "user__web_search".into(),
                EditItem {
                    kind: DraftKind::Tool,
                    name: "web_search".into(),
                },
            );
            view.editable.insert(
                "agent__chat".into(),
                EditItem {
                    kind: DraftKind::Agent,
                    name: "chat".into(),
                },
            );
            staged.call = Some(CallDetail {
                id: searched.id.clone(),
                author: "chat".into(),
                name: searched.name.clone(),
                failed: true,
                ms: Some(900),
                input: evidence().input_fields,
                error: searched.error.clone(),
                output: Vec::new(),
                finished: true,
                facts: searched.facts.clone(),
                model: None,
                recorded: false,
                not_sent: Vec::new(),
            });
            (staged, attachments)
        }
        "files-reply" => (
            Staged {
                view: session(
                    "Back up the Dotwork page",
                    vec![
                        Line::User("Back up every surface before you change anything."),
                        Line::Tool("plan__launchnotes_snapshot"),
                        Line::Agent(
                            "Backed up all seven surfaces of What's new at Dotwork. Each one is a file you can open or restore:\n\n- [Custom CSS](blob:sha256-7bea05ce21c2e67abe5d8f31e0eb403557451d7ec38e3db665cd3bfc85d13887.json)\n- [Colors](blob:sha256-847a878a670c9053f6b3de496b8d8bb7103145eed3fb238478cea17026c2bbfb.json)\n- ![Index hero markup](blob:sha256-c343f6c14d2091877eb271c2821bf735e8311146609163e439215c4081a52c04.html)\n\nNothing on the page has changed yet.",
                        ),
                    ],
                ),
                source: None,
                pane: PaneView::Evidence,
                question: None,
                skipped: false,
                ran: Vec::new(),
                call: None,
            },
            Vec::new(),
        ),
        _ => return improve(name),
    })
}

const STALE: &str = "Set `macos-titlebar-style = tabs` in your Ghostty config and restart Ghostty. That puts native macOS tabs in the titlebar.";

const FRESH: &str = "Going by the Ghostty 1.2 release notes from this year: set `macos-titlebar-style = tabs`, then open a tab with \u{2318}T. Tabs now sit in the native macOS titlebar.";

const AGENT_CHAT: &str = "version: 2\nname: chat\ndescription: Answers questions in chat, searching the web when it needs to.\nmodel: chat\ntools:\n  - plan__scored_search\n";

fn plan_improved() -> String {
    PLAN_BASE.replace(
        "      question: How well does each result answer the query?\n",
        "      question: How well does each result answer the query? When the query asks for the latest or newest, rank results published in the last year first.\n      fields: [title, url, content, publishedDate]\n",
    )
}

fn improve_evidence(turn: bool) -> EvidenceView {
    if turn {
        EvidenceView {
            session: SOURCE_ID.into(),
            call: None,
            item: EditItem {
                kind: DraftKind::Agent,
                name: "chat".into(),
            },
            input: serde_json::json!({"message": SOURCE_TITLE}),
            output: Some(serde_json::Value::String(STALE.into())),
            error: None,
            input_fields: vec![field("message", SOURCE_TITLE)],
            output_fields: vec![field("answer", STALE)],
        }
    } else {
        EvidenceView {
            session: SOURCE_ID.into(),
            call: Some("toolu_01HfQ9".into()),
            item: EditItem {
                kind: DraftKind::Plan,
                name: "scored_search".into(),
            },
            input: serde_json::json!({"query": "ghostty macos native tabs latest release"}),
            output: Some(serde_json::Value::String(RESULTS.into())),
            error: None,
            input_fields: vec![field("query", "ghostty macos native tabs latest release")],
            output_fields: vec![field("results", RESULTS)],
        }
    }
}

const RESULTS: &str = "8 results \u{b7} newest from March 2024 \u{b7} top: \u{201c}Native tabs in Ghostty (2023)\u{201d}";

fn plan_node(changed: bool, status: NodeStatus, sketched: bool) -> DraftNode {
    let mut plan = node("scored_search", DraftKind::Plan, "file", false, status);
    plan.yaml = Some(if changed {
        plan_improved()
    } else {
        PLAN_BASE.to_string()
    });
    plan.changed = changed;
    plan.job = "Searches the web for a query and ranks the results".into();
    if sketched {
        plan.sketched = true;
        plan.role = EditRole::Edit;
        plan.change = "The score step ranks results from the last year first when the query asks for the latest".into();
    }
    plan
}

fn chat_node() -> DraftNode {
    let mut chat = node(
        "chat",
        DraftKind::Agent,
        "builtin",
        false,
        NodeStatus::Drafted,
    );
    chat.yaml = Some(AGENT_CHAT.into());
    chat.base = Some(AGENT_CHAT.into());
    chat.path = None;
    chat.job = "Answers questions in chat".into();
    chat
}

fn improve_network(plan: Option<DraftNode>, restate: bool, tested: bool) -> DraftNetwork {
    let edges = match plan {
        Some(_) => vec![DraftEdge {
            from: "chat".into(),
            to: "scored_search".into(),
            kind: "calls".into(),
        }],
        None => Vec::new(),
    };
    let nodes: Vec<DraftNode> = plan.into_iter().chain([chat_node()]).collect();
    DraftNetwork {
        restate: restate.then(|| DraftRestate {
            problem: "The answer described an older Ghostty, because scored_search ranked 2023 results above this year's".into(),
            change: "Rank results from the last year first when the query asks for the latest".into(),
            success: format!("{SOURCE_TITLE} cites this year's release and its setting"),
            out_of_scope: vec!["The chat agent's prompt".into(), "Which search engine runs".into()],
            ..DraftRestate::default()
        }),
        edges,
        nodes,
        tests: if tested {
            vec![DraftTest {
                entry: "chat".into(),
                message: SOURCE_TITLE.into(),
                passed: true,
                ran: vec!["plan__scored_search".into(), "web__tool__search".into()],
                answer: FRESH.into(),
                reason: None,
            }]
        } else {
            Vec::new()
        },
        tested,
        ..DraftNetwork::default()
    }
}

fn improve_attachments(network: DraftNetwork, turn: bool) -> Vec<AttachmentView> {
    vec![
        AttachmentView::Network(NetworkAttachmentView {
            state: AttachmentState::Open,
            saved: None,
            network,
            item: None,
        }),
        AttachmentView::Evidence(improve_evidence(turn)),
    ]
}

fn source_chat() -> (SessionView, Option<CallDetail>, Option<CallDetail>) {
    let mut view = session(
        SOURCE_TITLE,
        vec![
            Line::User(SOURCE_TITLE),
            Line::Tool("plan__scored_search"),
            Line::Agent(STALE),
        ],
    );
    view.summary.id = SOURCE_ID.into();
    view.summary.owner = "chat".into();
    view.summary.active = "chat".into();
    let input = improve_evidence(false).input_fields;
    let output = improve_evidence(false).output_fields;
    let mut call = None;
    for entry in &mut view.entries {
        match entry {
            EntryView::Tool {
                id,
                name,
                author,
                input: called,
                output: returned,
                ms,
                ..
            } if name == "plan__scored_search" => {
                *author = "chat".into();
                *ms = Some(2400);
                *called = input.clone();
                *returned = output.clone();
                call = Some(CallDetail {
                    id: id.clone(),
                    author: "chat".into(),
                    name: name.clone(),
                    failed: false,
                    ms: Some(2400),
                    input: input.clone(),
                    error: None,
                    output: output.clone(),
                    finished: true,
                    facts: Vec::new(),
                    model: None,
                    recorded: true,
                    not_sent: Vec::new(),
                });
            }
            EntryView::Agent { author, .. } | EntryView::Model { author, .. } => {
                *author = "chat".into();
            }
            _ => {}
        }
    }
    let plan = view
        .spans
        .iter()
        .find(|span| span.name == "plan__scored_search")
        .cloned();
    for span in &mut view.spans {
        if span.kind == SpanKind::Turn {
            span.name = "chat".into();
        }
    }
    let mut step_call = None;
    if let Some(plan) = plan {
        let from = plan.start_us;
        let step = |id: &str, name: &str, path: &str, at: u64, ms: u64| SpanView {
            id: id.into(),
            trace: plan.trace.clone(),
            parent: Some(plan.id.clone()),
            name: name.into(),
            kind: SpanKind::Tool,
            start_us: from + at,
            end_us: Some(from + at + ms),
            failed: false,
            error: None,
            input: Vec::new(),
            output: Vec::new(),
            model: None,
            call_id: None,
            facts: vec![
                ("step".into(), path.into()),
                ("plan".into(), "scored_search".into()),
            ],
        };
        view.spans.push(step(
            "s-search",
            "web__tool__search",
            "search",
            0,
            1_400_000,
        ));
        let scored = step("s-score", "builtin__infer", "score", 1_400_000, 900_000);
        view.spans.push(scored.clone());
        step_call = Some(CallDetail {
            id: scored.id.clone(),
            author: "chat".into(),
            name: scored.name.clone(),
            failed: false,
            ms: Some(900),
            input: vec![field(
                "question",
                "How well does each result answer the query?",
            )],
            error: None,
            output: vec![field("scores", "[0.91, 0.88, 0.62, \u{2026}]")],
            finished: true,
            facts: scored.facts.clone(),
            model: None,
            recorded: false,
            not_sent: Vec::new(),
        });
    }
    view.editable.insert(
        "plan__scored_search".into(),
        EditItem {
            kind: DraftKind::Plan,
            name: "scored_search".into(),
        },
    );
    view.editable.insert(
        "agent__chat".into(),
        EditItem {
            kind: DraftKind::Agent,
            name: "chat".into(),
        },
    );
    (view, call, step_call)
}

fn plain(view: SessionView, pane: PaneView, call: Option<CallDetail>) -> Staged {
    Staged {
        view,
        source: source(),
        pane,
        question: None,
        skipped: false,
        ran: Vec::new(),
        call,
    }
}

const TURN_ASK: &str = "The answer came from `plan__scored_search`, whose top results were from 2023 and early 2024. Nothing failed, so I need to know what you wanted instead.";

const TURN_SKETCH: &str = "`scored_search` ranks results only by how well they match the query, so a 2023 guide beat this year's release notes. The sketch is on the right: when the query asks for the latest, the score step ranks results from the last year first. The chat agent stays as it is.\n\nBuild it?";

const CALL_SKETCH: &str = "Nothing failed, so I read the output: the newest of the 8 results is from March 2024, and the query asked for the latest release. `scored_search` ranks only by match, never by date. The sketch is on the right: the score step ranks results from the last year first when the query asks for the latest.\n\nBuild it?";

fn turn_lines(upto: usize) -> Vec<Line> {
    let all = vec![
        Line::Tool("workbench__show_artifact"),
        Line::Named(
            "workbench__set_interview",
            ToolCard::Interview {
                intro: TURN_ASK.into(),
                confidence: 60,
                missing: "what was wrong with the answer".into(),
                question: "What should the answer have done better?".into(),
                guess: "It's out of date: you wanted the setting for the latest macOS and Ghostty, and the answer used 2023 results.".into(),
            },
        ),
        Line::User("Yes, it's stale. I wanted what the current release does."),
        Line::Tool("builtin__open_network"),
        Line::Tool("workbench__set_sketch"),
        Line::Agent(TURN_SKETCH),
        Line::User("build"),
        Line::Builder("plan_drafter", "scored_search", "The score step ranks results from the last year first when the query asks for the latest.", 5.4),
        Line::Agent("The edit is in, with no problems found. Test reruns the question against it, or save it untested."),
        Line::User(super::TEST_EDITS),
        Line::Card(ToolCard::Test {
            entry: "chat".into(),
            passed: true,
            answer: FRESH.into(),
        }),
        Line::Agent("It works: the same question now leads with this year's release notes. Save the edit when you're ready."),
    ];
    all.into_iter().take(upto).collect()
}

fn call_lines(upto: usize) -> Vec<Line> {
    let all = vec![
        Line::Tool("workbench__show_artifact"),
        Line::Tool("workbench__set_sketch"),
        Line::Agent(CALL_SKETCH),
        Line::User("build"),
        Line::Builder("plan_drafter", "scored_search", "The score step ranks results from the last year first when the query asks for the latest.", 5.4),
        Line::Agent("The edit is in, with no problems found. Test reruns the call against it, or save it untested."),
    ];
    all.into_iter().take(upto).collect()
}

fn improve(name: &str) -> Option<(Staged, Vec<AttachmentView>)> {
    let turn_title = "Improve agent chat";
    let call_title = "Improve agent chat, plan scored_search";
    Some(match name {
        "improve-source" | "improve-legend" => {
            let (view, _, _) = source_chat();
            (plain(view, PaneView::Usage, None), Vec::new())
        }
        "improve-call" => {
            let (view, call, _) = source_chat();
            (plain(view, PaneView::Usage, call), Vec::new())
        }
        "improve-step" => {
            let (view, _, step) = source_chat();
            (plain(view, PaneView::Usage, step), Vec::new())
        }
        "improve-turn-start" => (
            plain(session(turn_title, Vec::new()), PaneView::Evidence, None),
            improve_attachments(improve_network(None, false, false), true),
        ),
        "improve-turn-ask" => {
            let mut network = improve_network(None, false, false);
            network.interview = Some(loon_dive_ipc::DraftInterview {
                reply: TURN_ASK.into(),
                confidence: 60,
                missing: "what was wrong with the answer".into(),
                question: Some("What should the answer have done better?".into()),
                guess: Some("It's out of date: you wanted the setting for the latest macOS and Ghostty, and the answer used 2023 results.".into()),
                facts: vec![
                    loon_dive_ipc::DraftFact { label: "Problem".into(), text: "The answer describes an older Ghostty".into(), state: loon_dive_ipc::FactState::Guess, previous: None },
                    loon_dive_ipc::DraftFact { label: "Change".into(), text: String::new(), state: loon_dive_ipc::FactState::Missing, previous: None },
                    loon_dive_ipc::DraftFact { label: "Success".into(), text: "The same question cites this year's release".into(), state: loon_dive_ipc::FactState::Guess, previous: None },
                    loon_dive_ipc::DraftFact { label: "Out of scope".into(), text: String::new(), state: loon_dive_ipc::FactState::Missing, previous: None },
                ],
                confirmed: false,
            });
            (
                plain(session(turn_title, turn_lines(2)), PaneView::Network, None),
                improve_attachments(network, true),
            )
        }
        "improve-turn-sketch" => (
            plain(session(turn_title, turn_lines(6)), PaneView::Network, None),
            improve_attachments(
                improve_network(
                    Some(plan_node(false, NodeStatus::Drafted, true)),
                    true,
                    false,
                ),
                true,
            ),
        ),
        "improve-turn-gate" => (
            plain(session(turn_title, turn_lines(9)), PaneView::Items, None),
            improve_attachments(
                improve_network(Some(plan_node(true, NodeStatus::Ready, true)), true, false),
                true,
            ),
        ),
        "improve-turn-tested" | "improve-turn-save" => (
            plain(
                session(turn_title, turn_lines(12)),
                if name == "improve-turn-save" {
                    PaneView::Items
                } else {
                    PaneView::Evidence
                },
                None,
            ),
            improve_attachments(
                improve_network(Some(plan_node(true, NodeStatus::Ready, true)), true, true),
                true,
            ),
        ),
        "improve-turn-saved" => (
            plain(session(turn_title, turn_lines(12)), PaneView::Items, None),
            improve_attachments(
                improve_network(
                    Some(plan_node(false, NodeStatus::Ready, false)),
                    false,
                    false,
                ),
                true,
            ),
        ),
        "improve-call-start" => (
            plain(session(call_title, Vec::new()), PaneView::Evidence, None),
            improve_attachments(
                improve_network(
                    Some(plan_node(false, NodeStatus::Drafted, false)),
                    false,
                    false,
                ),
                false,
            ),
        ),
        "improve-call-sketch" => (
            plain(session(call_title, call_lines(3)), PaneView::Network, None),
            improve_attachments(
                improve_network(
                    Some(plan_node(false, NodeStatus::Drafted, true)),
                    true,
                    false,
                ),
                false,
            ),
        ),
        "improve-call-gate" => (
            plain(session(call_title, call_lines(6)), PaneView::Items, None),
            improve_attachments(
                improve_network(Some(plan_node(true, NodeStatus::Ready, true)), true, false),
                false,
            ),
        ),
        _ => return None,
    })
}

pub fn improve_saved() -> loon_dive_ipc::SaveResult {
    loon_dive_ipc::SaveResult {
        saved: "Saved plan scored_search".into(),
        files: vec![loon_dive_ipc::SavedFile {
            kind: DraftKind::Plan,
            name: "scored_search".into(),
            path: "~/.config/dive/plans/scored_search.yaml".into(),
            destination: "file".into(),
        }],
        untested: false,
    }
}

pub fn live(
    question: Option<Question>,
    ran: Vec<crate::shell::transcript::Line>,
) -> Option<Transcript> {
    (question.is_some() || !ran.is_empty()).then(|| Transcript {
        question,
        lines: ran,
        ..Transcript::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_edit_board_has_a_fixture() {
        for name in [
            "edit-proposal",
            "edit-sketch",
            "edit-attach",
            "edit-test-run",
            "edit-test-secret",
            "edit-test-ran",
            "edit-gate",
            "edit-tested",
            "edit-save",
            "edit-entry",
            "edit-step",
        ] {
            let (staged, _) = stage(name).unwrap();
            assert!(!staged.view.entries.is_empty(), "{name}");
        }
        let (_, attached) = stage("edit-gate").unwrap();
        match &attached[0] {
            AttachmentView::Network(network) => {
                assert!(network.network.is_edit());
                assert_eq!(super::super::edit::gate(&network.network, false), Some(2));
            }
            other => panic!("{other:?}"),
        }
        assert!(stage("bogus").is_none());
    }
}
