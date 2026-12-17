use dive_runtime::workbench::{ArtifactKind, NetworkView, Start};
use loon_dive_ipc::{
    DraftDesign, DraftDesigns, DraftEdge, DraftFact, DraftInterview, DraftItem, DraftKind,
    DraftNetwork, DraftNode, DraftRestate, DraftStart, DraftTest, FactState, NodeSecret,
    NodeStatus, TestSecret,
};

pub fn start(spec: &DraftStart) -> Start {
    match spec.kind {
        None if spec.session.is_some() => Start::Resume(spec.session.clone().unwrap_or_default()),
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

pub fn network(view: &NetworkView) -> DraftNetwork {
    use dive_runtime::workbench::NodeStatus as Status;
    DraftNetwork {
        restate: view.restate.as_ref().map(|restate| DraftRestate {
            outcome: restate.outcome.clone(),
            problem: restate.problem.clone(),
            change: restate.change.clone(),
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
                change: node.change.clone(),
                role: match node.role {
                    dive_runtime::workbench::EditRole::Edit => loon_dive_ipc::EditRole::Edit,
                    dive_runtime::workbench::EditRole::New => loon_dive_ipc::EditRole::New,
                    dive_runtime::workbench::EditRole::AsIs => loon_dive_ipc::EditRole::AsIs,
                },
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
                    .secrets
                    .iter()
                    .map(|secret| NodeSecret {
                        name: secret.name.clone(),
                        set: secret.set,
                        description: secret.description.clone(),
                    })
                    .collect(),
                origin: node.origin.to_string(),
                pack: node.pack.clone(),
                path: node
                    .path
                    .as_deref()
                    .map(|path| crate::workspace::abbreviate(std::path::Path::new(path))),
                base: node.base.clone(),
                changed: node.changed,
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
                reason: test.reason.clone(),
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
                        dive_runtime::workbench::FactState::Known => FactState::Known,
                        dive_runtime::workbench::FactState::Guess => FactState::Guess,
                        dive_runtime::workbench::FactState::Asking => FactState::Asking,
                        dive_runtime::workbench::FactState::Missing => FactState::Missing,
                    },
                    previous: fact.previous.clone(),
                })
                .collect(),
            confirmed: interview.confirmed,
        }),
        designs: view.designs.as_ref().map(|designs| {
            let design = |design: &dive_runtime::workbench::Design| DraftDesign {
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
        test_secrets: view
            .test_secrets
            .iter()
            .map(|secret| TestSecret {
                name: secret.name.clone(),
                tools: secret.tools.clone(),
                description: secret.description.clone(),
                set: secret.set,
            })
            .collect(),
        waiting_on_secrets: view.waiting_on_secrets,
    }
}

pub fn plan_item(doc: &dive_core::pipeline::doc::PlanDoc, dirty: bool) -> DraftItem {
    DraftItem {
        kind: DraftKind::Plan,
        yaml: dive_core::pipeline::authoring::to_yaml(doc).unwrap_or_default(),
        problems: dive_core::pipeline::authoring::static_problems(doc),
        tested: false,
        last_run: None,
        dirty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_sketch_reaches_the_window_with_its_restate_and_roles() {
        use dive_runtime::workbench::artifact::Existing;
        use dive_runtime::workbench::network::{Network, Origin};
        let mut draft = Network::default();
        draft.open(
            ArtifactKind::Agent,
            Existing {
                yaml: "name: research_agent\n".into(),
                editing: None,
                name: "research_agent".into(),
                origin: Origin::File,
            },
            Vec::new(),
        );
        draft
            .set_sketch(&serde_json::json!({
                "restate": {"problem": "p", "change": "c", "success": "s", "out_of_scope": []},
                "nodes": [
                    {"name": "research_agent", "kind": "agent", "job": "j", "change": "calls the plan"},
                    {"name": "research_round", "kind": "plan", "job": "j"}
                ]
            }))
            .unwrap();
        let shown = network(&draft.view());
        let restate = shown.restate.unwrap();
        assert!(restate.is_edit());
        assert_eq!(
            (restate.problem.as_str(), restate.change.as_str()),
            ("p", "c")
        );
        assert!(shown.nodes.iter().any(|node| {
            node.name == "research_agent"
                && node.role == loon_dive_ipc::EditRole::Edit
                && node.change == "calls the plan"
        }));
        assert!(
            shown
                .nodes
                .iter()
                .any(|node| node.name == "research_round"
                    && node.role == loon_dive_ipc::EditRole::New)
        );
    }

    #[test]
    fn starts_map_to_workbench_modes() {
        assert!(matches!(
            start(&DraftStart {
                kind: None,
                name: None,
                session: None,
                ..Default::default()
            }),
            Start::FrontDesk
        ));
        assert!(matches!(
            start(&DraftStart { kind: None, name: None, session: Some("t1".into()), ..Default::default() }),
            Start::Resume(id) if id == "t1"
        ));
        assert!(matches!(
            start(&DraftStart { kind: Some(DraftKind::Tool), name: Some("greet".into()), session: None, ..Default::default() }),
            Start::Tool(Some(name)) if name == "greet"
        ));
        assert!(matches!(
            start(&DraftStart {
                kind: Some(DraftKind::Plan),
                name: None,
                session: None,
                ..Default::default()
            }),
            Start::Plan(None)
        ));
    }
}
