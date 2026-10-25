use dive_core::pipeline::catalog::{agent_tool_patterns, step_tools};
use dive_runtime::ops::plan::{self, PlanSummary};
use dive_runtime::runtime::Runtime;
use loon_dive_ipc::{
    BrokenPlan, Origin, PlanBrowse, PlanCall, PlanItem, PlanView, RecordedShape, StepItem,
};

pub fn mode(finish: &dive_core::pipeline::Finish) -> &'static str {
    match finish {
        dive_core::pipeline::Finish::Silent => "silent",
        dive_core::pipeline::Finish::Output(_) => "output",
        dive_core::pipeline::Finish::Solver(_) => "solver",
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
    calls: Vec<PlanCall>,
}

pub fn calls(doc: &dive_core::pipeline::doc::PlanDoc) -> Vec<PlanCall> {
    let called = step_tools(&doc.steps)
        .into_iter()
        .map(|(at, target)| PlanCall {
            at,
            target,
            agent: false,
        });
    let granted = agent_tool_patterns(&doc.steps)
        .into_iter()
        .map(|(at, target)| PlanCall {
            at,
            target,
            agent: true,
        });
    called.chain(granted).collect()
}

pub fn step_items(doc: &dive_core::pipeline::doc::PlanDoc) -> Vec<StepItem> {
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

pub fn output_templates(finish: &dive_core::pipeline::Finish) -> serde_json::Value {
    match finish {
        dive_core::pipeline::Finish::Silent => serde_json::Value::Null,
        dive_core::pipeline::Finish::Output(map) => serde_json::Value::Object(map.clone()),
        dive_core::pipeline::Finish::Solver(solver) => {
            serde_json::Value::Object(solver.data.clone())
        }
    }
}

fn doc_shape(doc: &dive_core::pipeline::doc::PlanDoc) -> Shape {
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
        calls: calls(doc),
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
            calls: Vec::new(),
        },
    }
}

fn overrides_builtin(identifier: &str) -> bool {
    dive_core::pipeline::doc::builtin_plan_docs()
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
        calls: shape.calls,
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
                calls: shape.calls,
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

    #[test]
    fn calls_reach_into_bodies_and_inline_agent_tools() {
        let doc = dive_core::pipeline::doc::parse_plan_source(
            r#"
identifier: digest
name: Digest
description: d
steps:
  - id: fetch
    tool_name: linear__list_issues
    input: {}
  - id: each
    tool_name: map
    input:
      over: "{{fetch.issues}}"
      do:
        - id: lookup
          tool_name: linear__get_issue
          input: { id: "{{item}}" }
  - id: write
    tool_name: agent
    input:
      prompt: hi
      outputSchema: { type: object, properties: {} }
      tools: ["github__*"]
"#,
            "digest.yaml",
        )
        .unwrap();
        let calls: Vec<(String, String, bool)> = super::calls(&doc)
            .into_iter()
            .map(|call| (call.at, call.target, call.agent))
            .collect();
        assert!(calls.contains(&("fetch".into(), "linear__list_issues".into(), false)));
        assert!(calls.contains(&("each/lookup".into(), "linear__get_issue".into(), false)));
        assert!(calls.contains(&("write".into(), "github__*".into(), true)));
    }
}
