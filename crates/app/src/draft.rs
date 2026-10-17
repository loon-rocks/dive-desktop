use graph_runtime::workbench::{ArtifactKind, NetworkView, Start};
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftFact, DraftInterview, DraftItem, DraftKind,
    DraftNetwork, DraftNode, DraftRestate, DraftStart, DraftTest, FactState, NodeSecret,
    NodeStatus,
};

pub fn start(spec: &DraftStart) -> Start {
    match spec.kind {
        None if spec.thread.is_some() => Start::Resume(spec.thread.clone().unwrap_or_default()),
        None => Start::FrontDesk,
        Some(DraftKind::Agent) => Start::Agent(spec.name.clone()),
        Some(DraftKind::Tool) => Start::Tool(spec.name.clone()),
        Some(DraftKind::Plan) => Start::Plan(spec.name.clone()),
    }
}

fn kind(kind: ArtifactKind) -> DraftKind {
    match kind {
        ArtifactKind::Agent => DraftKind::Agent,
        ArtifactKind::Plan => DraftKind::Plan,
        ArtifactKind::Tool => DraftKind::Tool,
    }
}

pub fn needed_secrets(yaml: &str) -> Vec<String> {
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(yaml) else {
        return Vec::new();
    };
    let Some(env) = doc.get("env").and_then(|env| env.as_mapping()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = env
        .values()
        .filter_map(|value| value.as_str())
        .flat_map(graph_core::secrets::env_references)
        .filter(|reference| {
            reference.default.is_none() && graph_core::secrets::is_secret_name(reference.name)
        })
        .map(|reference| reference.name.to_string())
        .collect();
    names.sort();
    names.dedup();
    names
}

pub fn mark_secrets(network: &mut DraftNetwork, root: &std::path::Path) {
    let workspace = graph_runtime::runtime::Workspace::new(root);
    let system = graph_runtime::secrets::Secrets::system();
    for secret in network
        .nodes
        .iter_mut()
        .flat_map(|node| node.secrets.iter_mut())
    {
        secret.set = graph_runtime::secrets::reveal(&system, &workspace, &secret.name).is_some();
    }
}

pub fn network(view: &NetworkView) -> DraftNetwork {
    use graph_runtime::workbench::NodeStatus as Status;
    DraftNetwork {
        restate: view.restate.as_ref().map(|restate| DraftRestate {
            outcome: restate.outcome.clone(),
            success: restate.success.clone(),
            constraint: restate.constraint.clone(),
            out_of_scope: restate.out_of_scope.clone(),
        }),
        nodes: view
            .nodes
            .iter()
            .map(|node| DraftNode {
                name: node.name.clone(),
                kind: kind(node.kind),
                job: node.job.clone(),
                model: node.model.clone(),
                principles: node.principles.clone(),
                takes: node.takes.clone(),
                returns: node.returns.clone(),
                sketched: node.sketched,
                status: match node.status {
                    Status::Sketched => NodeStatus::Sketched,
                    Status::Proposed => NodeStatus::Proposed,
                    Status::Changed => NodeStatus::Changed,
                    Status::Drafting => NodeStatus::Drafting,
                    Status::Question => NodeStatus::Question,
                    Status::Drafted => NodeStatus::Drafted,
                    Status::Ready => NodeStatus::Ready,
                    Status::Failed => NodeStatus::Failed,
                },
                yaml: node.yaml.clone(),
                problems: node.problems.clone(),
                last_run: node.last_run.clone(),
                builder: node.builder.clone(),
                note: node.note.clone(),
                secrets: node
                    .yaml
                    .as_deref()
                    .filter(|_| node.kind == ArtifactKind::Tool)
                    .map(needed_secrets)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|name| NodeSecret { name, set: false })
                    .collect(),
            })
            .collect(),
        edges: view
            .edges
            .iter()
            .map(|edge| DraftEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
                kind: edge.kind.label().to_string(),
            })
            .collect(),
        tests: view
            .tests
            .iter()
            .map(|test| DraftTest {
                entry: test.entry.clone(),
                message: test.message.clone(),
                passed: test.passed,
                ran: test.ran.clone(),
                answer: test.answer.clone(),
            })
            .collect(),
        tested: view.tested,
        interview: view.interview.as_ref().map(|interview| DraftInterview {
            reply: interview.reply.clone(),
            confidence: interview.confidence,
            missing: interview.missing.clone(),
            question: interview.question.clone(),
            guess: interview.guess.clone(),
            facts: interview
                .facts
                .iter()
                .map(|fact| DraftFact {
                    label: fact.label.clone(),
                    text: fact.text.clone(),
                    state: match fact.state {
                        graph_runtime::workbench::FactState::Known => FactState::Known,
                        graph_runtime::workbench::FactState::Guess => FactState::Guess,
                        graph_runtime::workbench::FactState::Asking => FactState::Asking,
                        graph_runtime::workbench::FactState::Missing => FactState::Missing,
                    },
                    previous: fact.previous.clone(),
                })
                .collect(),
            confirmed: interview.confirmed,
        }),
        designs: view.designs.as_ref().map(|designs| {
            let design = |design: &graph_runtime::workbench::Design| DraftDesign {
                title: design.title.clone(),
                model: design.model.clone(),
                nodes: design
                    .nodes
                    .iter()
                    .map(|(node_kind, name)| (kind(*node_kind), name.clone()))
                    .collect(),
                lines: design.lines.clone(),
                principles: design.principles.clone(),
            };
            DraftDesigns {
                yours: design(&designs.yours),
                suggested: design(&designs.suggested),
            }
        }),
        testing: view.testing.clone(),
    }
}

pub fn plan_item(doc: &graph_core::pipeline::doc::PlanDoc, dirty: bool) -> DraftItem {
    DraftItem {
        kind: DraftKind::Plan,
        yaml: graph_core::pipeline::authoring::to_yaml(doc).unwrap_or_default(),
        problems: graph_core::pipeline::authoring::static_problems(doc),
        tested: false,
        last_run: None,
        dirty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_needs_the_secrets_its_env_reads_without_a_default() {
        let yaml = "name: crawl\nenv:\n  KEY: ${CRAWL4AI_API_KEY}\n  URL: ${CRAWL4AI_URL:-http://x}\n  BOTH: \"${CRAWL4AI_API_KEY}:${OTHER_TOKEN}\"\n";
        assert_eq!(
            needed_secrets(yaml),
            vec!["CRAWL4AI_API_KEY".to_string(), "OTHER_TOKEN".to_string()]
        );
        assert!(needed_secrets("name: plain\n").is_empty());
    }

    #[test]
    fn starts_map_to_workbench_modes() {
        assert!(matches!(
            start(&DraftStart {
                kind: None,
                name: None,
                thread: None
            }),
            Start::FrontDesk
        ));
        assert!(matches!(
            start(&DraftStart { kind: None, name: None, thread: Some("t1".into()) }),
            Start::Resume(id) if id == "t1"
        ));
        assert!(matches!(
            start(&DraftStart { kind: Some(DraftKind::Tool), name: Some("greet".into()), thread: None }),
            Start::Tool(Some(name)) if name == "greet"
        ));
        assert!(matches!(
            start(&DraftStart {
                kind: Some(DraftKind::Plan),
                name: None,
                thread: None
            }),
            Start::Plan(None)
        ));
    }
}
