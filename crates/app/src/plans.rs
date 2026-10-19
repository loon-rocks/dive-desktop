use graph_runtime::ops::plan::{self, PlanSummary};
use graph_runtime::runtime::Runtime;
use loon_dive_ipc::{BrokenPlan, Origin, PlanBrowse, PlanItem, PlanView, RecordedShape, StepItem};

pub fn mode(finish: &graph_core::pipeline::Finish) -> &'static str {
    match finish {
        graph_core::pipeline::Finish::Silent => "silent",
        graph_core::pipeline::Finish::Output(_) => "output",
        graph_core::pipeline::Finish::Solver(_) => "solver",
    }
}

pub fn schema_fields(schema: Option<&serde_json::Value>) -> Vec<String> {
    schema
        .and_then(|schema| schema.get("properties"))
        .and_then(|properties| properties.as_object())
        .map(|properties| properties.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn agent_steps<'a>(steps: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<StepItem> {
    steps
        .filter(|(_, tool)| tool.starts_with("agent__"))
        .map(|(id, tool)| StepItem {
            id: id.to_string(),
            tool: tool.to_string(),
            reasoning: String::new(),
            input: serde_json::Value::Null,
        })
        .collect()
}

pub struct Shape {
    mode: String,
    agent_steps: Vec<StepItem>,
    output_schema: Option<serde_json::Value>,
    step_items: Vec<StepItem>,
    output: serde_json::Value,
}

pub fn step_items(doc: &graph_core::pipeline::doc::PlanDoc) -> Vec<StepItem> {
    doc.steps
        .iter()
        .map(|step| StepItem {
            id: step.id.clone(),
            tool: step.tool_name.clone(),
            reasoning: step.reasoning.clone().unwrap_or_default(),
            input: serde_json::Value::Object(step.input.clone()),
        })
        .collect()
}

pub fn output_templates(finish: &graph_core::pipeline::Finish) -> serde_json::Value {
    match finish {
        graph_core::pipeline::Finish::Silent => serde_json::Value::Null,
        graph_core::pipeline::Finish::Output(map) => serde_json::Value::Object(map.clone()),
        graph_core::pipeline::Finish::Solver(solver) => {
            serde_json::Value::Object(solver.data.clone())
        }
    }
}

fn doc_shape(doc: &graph_core::pipeline::doc::PlanDoc) -> Shape {
    Shape {
        mode: mode(&doc.finish).to_string(),
        agent_steps: agent_steps(
            doc.steps
                .iter()
                .map(|step| (step.id.as_str(), step.tool_name.as_str())),
        ),
        output_schema: doc.output_schema.clone(),
        step_items: step_items(doc),
        output: output_templates(&doc.finish),
    }
}

fn shape(runtime: &Runtime, identifier: &str) -> Shape {
    match plan::show(runtime, identifier) {
        Ok(detail) => doc_shape(&detail.doc),
        Err(_) => Shape {
            mode: String::new(),
            agent_steps: Vec::new(),
            output_schema: None,
            step_items: Vec::new(),
            output: serde_json::Value::Null,
        },
    }
}

fn overrides_builtin(identifier: &str) -> bool {
    graph_core::pipeline::doc::builtin_plan_docs()
        .iter()
        .any(|doc| doc.identifier == identifier)
}

fn item(runtime: &Runtime, summary: &PlanSummary) -> PlanItem {
    let (origin, official) = match (&summary.pack, &summary.path) {
        (Some(pack), _) => (Origin::Pack, crate::agents::official_pack(runtime, pack)),
        (None, Some(_)) => (Origin::User, false),
        (None, None) => (Origin::Builtin, false),
    };
    let source = match (&summary.path, origin) {
        (Some(path), Origin::User) => crate::workspace::abbreviate(std::path::Path::new(path)),
        (_, Origin::Builtin) => "Built-in".to_string(),
        _ => summary.source.clone(),
    };
    let shape = shape(runtime, &summary.identifier);
    PlanItem {
        identifier: summary.identifier.clone(),
        name: summary.name.clone(),
        description: summary.description.clone(),
        steps: summary.steps,
        origin,
        source,
        official,
        overrides: origin == Origin::User && overrides_builtin(&summary.identifier),
        mode: shape.mode,
        agent_steps: shape.agent_steps,
        output_schema: shape.output_schema,
        step_items: shape.step_items,
        output: shape.output,
    }
}

pub fn browse(runtime: &Runtime) -> PlanBrowse {
    let listed = plan::list(runtime);
    let mut plans: Vec<PlanItem> = listed.plans.iter().map(|s| item(runtime, s)).collect();
    plans.sort_by(|a, b| a.identifier.cmp(&b.identifier));
    let broken = listed
        .skipped
        .iter()
        .map(|skipped| BrokenPlan {
            label: crate::workspace::abbreviate(std::path::Path::new(&skipped.path)),
            reason: skipped.reason.clone(),
        })
        .chain(listed.hidden.iter().map(|hidden| BrokenPlan {
            label: hidden.identifier.clone(),
            reason: format!(
                "needs MCP servers this workspace doesn't configure: {}",
                hidden.missing_servers.join(", ")
            ),
        }))
        .collect();
    PlanBrowse { plans, broken }
}

pub async fn recorded(runtime: &Runtime) -> anyhow::Result<Vec<RecordedShape>> {
    let store = runtime.store()?;
    let shapes = store.tool_shapes().await?;
    Ok(shapes
        .into_iter()
        .map(|shape| RecordedShape {
            tool: shape.tool,
            schema: shape.schema,
            example: shape.example,
            seen_count: shape.seen_count,
        })
        .collect())
}

pub fn view(runtime: &Runtime, identifier: &str) -> anyhow::Result<PlanView> {
    let detail = plan::show(runtime, identifier)?;
    let validation = plan::validate(runtime, identifier)?;
    let summary = plan::list(runtime)
        .plans
        .into_iter()
        .find(|summary| summary.identifier == detail.doc.identifier);
    let item = match &summary {
        Some(summary) => item(runtime, summary),
        None => {
            let shape = doc_shape(&detail.doc);
            PlanItem {
                identifier: detail.doc.identifier.clone(),
                name: detail.doc.name.clone(),
                description: detail.doc.description.clone(),
                steps: detail.doc.steps.len(),
                origin: Origin::User,
                source: detail.source.clone(),
                official: false,
                overrides: overrides_builtin(&detail.doc.identifier),
                mode: shape.mode,
                agent_steps: shape.agent_steps,
                output_schema: shape.output_schema,
                step_items: shape.step_items,
                output: shape.output,
            }
        }
    };
    let yaml = detail
        .doc
        .path
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or(detail.yaml);
    Ok(PlanView {
        item,
        path: detail.doc.path.as_ref().map(|p| p.display().to_string()),
        yaml,
        steps: step_items(&detail.doc),
        inputs: schema_fields(detail.doc.input_schema.as_ref()),
        input_schema: detail.doc.input_schema.clone(),
        outputs: schema_fields(detail.doc.output_schema.as_ref()),
        ok: validation.ok,
        problems: validation.problems,
        notes: validation.notes,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn schema_fields_are_the_property_names() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": { "base": { "type": "string" }, "head": { "type": "string" } }
        });
        assert_eq!(super::schema_fields(Some(&schema)), ["base", "head"]);
        assert!(super::schema_fields(None).is_empty());
    }

    #[test]
    fn only_steps_that_run_agents_are_kept_in_plan_order() {
        let steps = super::agent_steps(
            [
                ("E1", "github__tool__git_log"),
                ("E2", "agent__reviewer"),
                ("E3", "agent__triage"),
            ]
            .into_iter(),
        );
        let ids: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["E2", "E3"]);
        assert_eq!(steps[0].tool, "agent__reviewer");
    }
}
