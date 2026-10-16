use super::draft::DraftLine;
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftFact, DraftInterview, DraftKind, DraftNetwork,
    DraftNode, DraftRestate, DraftTest, FactState, NodeStatus,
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
        sketched: true,
        status,
        yaml: drafted.then(|| yaml.unwrap_or_default().to_string()),
        problems: Vec::new(),
        last_run: None,
        builder: None,
        note: None,
        secrets: Vec::new(),
    }
}

fn needing(mut nodes: Vec<DraftNode>, name: &str) -> Vec<DraftNode> {
    nodes[0].secrets.push(loon_dive_ipc::NodeSecret {
        name: name.into(),
        set: false,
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

fn agent(text: &str) -> DraftLine {
    DraftLine::Agent {
        author: "network_drafter".into(),
        text: text.into(),
    }
}

pub fn stage(name: &str) -> Option<(DraftNetwork, Vec<DraftLine>)> {
    let request = DraftLine::User(
        "I want something that tells the team what changed since the last release, and flags anything risky.".into(),
    );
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
    let subagent = |run: u64,
                    agent: &str,
                    node: &str,
                    tools: &[&str],
                    status: &str,
                    summary: &str,
                    seconds: f64| DraftLine::Subagent {
        run,
        agent: agent.into(),
        node: Some(node.into()),
        tools: tools.iter().map(|t| (t.to_string(), Some(true))).collect(),
        status: Some(status.into()),
        summary: Some(summary.into()),
        is_error: false,
        seconds: Some(seconds),
    };
    Some(match name {
        "empty" => (DraftNetwork::default(), Vec::new()),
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
            vec![
                request,
                DraftLine::Tool { name: "plan__search_tools".into(), state: Some(true) },
                DraftLine::Tool { name: "builtin__catalog_tools".into(), state: Some(true) },
                DraftLine::Tool { name: "builtin__score_candidates".into(), state: Some(true) },
                DraftLine::Tool { name: "builtin__describe_tools".into(), state: Some(false) },
                DraftLine::Tool { name: "workbench__list_artifacts".into(), state: Some(true) },
                DraftLine::Tool { name: "workbench__set_interview".into(), state: Some(true) },
                DraftLine::Interview {
                    author: "network_drafter".into(),
                    intro: "My read: a briefing the team reads before shipping, drawn from what merged since the last release.".into(),
                    confidence: 35,
                    missing: "where the team reads it, what counts as risky".into(),
                    question: "Where does the team read it: by asking in a chat here, as a Slack post, or as a file in the repo?".into(),
                    guess: "Asking in a chat here, right before a release. Posting it to Slack is a second step you'd add later.".into(),
                },
                DraftLine::User("Chat here. Slack can wait.".into()),
                DraftLine::Interview {
                    author: "network_drafter".into(),
                    intro: "Then it's an on-demand briefing in chat, and Slack is out of scope.".into(),
                    confidence: 55,
                    missing: "what counts as risky".into(),
                    question: "What makes a change risky to you?".into(),
                    guess: "Anything that makes users change something when they upgrade: config keys, file formats, CLI flags. Not the size of the diff.".into(),
                },
            ],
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
            vec![
                DraftLine::Divider("4 questions answered · 80% confident".into()),
                DraftLine::User("Honestly, can we just make one agent on Opus with all the GitHub tools? Seems simpler.".into()),
                agent("I'd push back on that.\n\nThat agent reads every PR since the release on the largest model, each time someone asks: one long Opus turn over about 38 diffs, and nothing you can test in pieces.\n\nThe same briefing comes from a small agent that calls a plan: 38 one-line summaries on `fast`, 8 at a time, a risk check per PR on `judge`, and one short reduce. No step reads more than one PR, and the big model never runs.\n\nWhich do you want? I'll build either."),
            ],
        ),
        "restate" => (
            DraftNetwork {
                interview: Some(DraftInterview {
                    confirmed: true,
                    ..interview(95, "", None, None, known.clone())
                }),
                ..DraftNetwork::default()
            },
            vec![
                DraftLine::User("Go with your design.".into()),
                DraftLine::Restate {
                    author: "network_drafter".into(),
                    intro: "Here's what I think you want:".into(),
                    facts: known.clone(),
                },
                DraftLine::User("Yes".into()),
                DraftLine::Divider("You confirmed the restate · 95% confident".into()),
            ],
        ),
        "sketch" => (
            sketch_network(sketched([NodeStatus::Sketched; 4])),
            vec![
                DraftLine::Divider("You confirmed the restate · 95% confident".into()),
                DraftLine::Tool { name: "workbench__set_sketch".into(), state: Some(true) },
                agent("The sketch is on the right. The only agent is `release_desk` on a small model; everything that reads PRs is a plan, so each piece can be tested and tuned alone.\n\n`release_digest` exits early when nothing merged, and routes: with no risky PRs it skips the risk section entirely.\n\nBuild it?"),
            ],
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
                vec![
                    agent("The sketch is on the right. Build it?"),
                    DraftLine::User("Drop the route. Always include the risk section, even when it's empty.".into()),
                    DraftLine::Tool { name: "workbench__set_sketch".into(), state: Some(true) },
                    agent("Done. `release_digest` always writes a risk section and says \u{201c}none\u{201d} when nothing qualifies. It costs nothing extra: the reduce writes it either way."),
                    DraftLine::User("Can it also post the briefing to #releases in Slack?".into()),
                    DraftLine::Interview {
                        author: "network_drafter".into(),
                        intro: "That reopens the restate: posting to Slack was out of scope. Before I change the sketch:".into(),
                        confidence: 70,
                        missing: "when it posts, and who sees it first".into(),
                        question: "Should it post on its own when a release is published, or only when someone asks release_desk to post the briefing?".into(),
                        guess: "Only when asked, so a briefing nobody has read never reaches the channel. That adds slack__tool__post_message to release_desk and no model call.".into(),
                    },
                ],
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
                vec![
                    DraftLine::User("Build it.".into()),
                    subagent(1, "tool_drafter", "changelog_section", &["workbench__set_artifact", "workbench__try_artifact"], "drafted", "Drafted and tried on v0.16.0 → 14 lines.", 4.2),
                    subagent(2, "plan_drafter", "summarize_prs", &["workbench__describe_tool", "workbench__set_artifact", "workbench__set_artifact"], "drafted", "Drafted: map over PRs on fast, concurrency 8, each item pruned to title, body and file list. Valid.", 11.8),
                    subagent(3, "plan_drafter", "release_digest", &["workbench__describe_tool"], "question", "Returned a question instead of guessing: which counts as the last release?", 3.1),
                    DraftLine::Interview {
                        author: "network_drafter".into(),
                        intro: "One gap in the sketch before I go on.".into(),
                        confidence: 90,
                        missing: "which release to compare against".into(),
                        question: "Which counts as the last release: the latest GitHub release, or the latest git tag?".into(),
                        guess: "The latest GitHub release. Your tags include release candidates like v0.16.0-rc, which would cut the briefing short.".into(),
                    },
                ],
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
                }],
                testing: Some("release_desk".into()),
                ..sketch_network(needing(sketched([NodeStatus::Ready, NodeStatus::Ready, NodeStatus::Failed, NodeStatus::Ready]), "GITHUB_TOKEN"))
            },
            vec![
                DraftLine::User("The latest GitHub release.".into()),
                DraftLine::Divider("plan_drafter drafted release_digest · agent_drafter drafted release_desk".into()),
                DraftLine::Tool { name: "workbench__test_network".into(), state: Some(false) },
                agent("Too many flags. The risk check judged by diff size; the restate says risky means config keys, file formats, CLI flags and packs."),
                subagent(4, "plan_drafter", "release_digest", &["workbench__set_artifact"], "drafted", "Revised the risk filter's question to the restate's four criteria.", 6.4),
                DraftLine::Tool { name: "workbench__test_network".into(), state: None },
            ],
        ),
        "save" => (
            DraftNetwork {
                tests: vec![DraftTest {
                    entry: "release_desk".into(),
                    message: "What changed since the last release?".into(),
                    passed: true,
                    ran: vec!["release_desk".into(), "plan__release_digest".into(), "plan__summarize_prs".into()],
                    answer: "38 PRs merged since v0.16.0.".into(),
                }],
                tested: true,
                ..sketch_network(sketched([NodeStatus::Ready; 4]))
            },
            vec![
                DraftLine::Tool { name: "workbench__test_network".into(), state: Some(true) },
                DraftLine::TestAnswer {
                    entry: "release_desk".into(),
                    passed: true,
                    answer: "38 PRs merged since v0.16.0. Packs install from git; pack authors get new, check, run, test and release.\n\n**Risky:** PR 163 moves github and slack tools into packs, so `[tools].packs` configs must migrate. PR 171 renames tools to `github__tool__*`.".into(),
                },
                agent("The test passed: 78 calls, all on small models, none reading more than one PR. Save the network when you're ready."),
            ],
        ),
        _ => return None,
    })
}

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
            let (network, lines) = stage(name).unwrap();
            assert!(!network.is_empty(), "{name}");
            assert!(!lines.is_empty(), "{name}");
        }
        assert!(stage("bogus").is_none());
    }
}
