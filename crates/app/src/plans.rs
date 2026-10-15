use graph_runtime::ops::plan::{self, PlanSummary};
use graph_runtime::runtime::Runtime;
use loon_dive_ipc::{BrokenPlan, Origin, PlanBrowse, PlanItem, PlanView, StepItem};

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
    PlanItem {
        identifier: summary.identifier.clone(),
        name: summary.name.clone(),
        description: summary.description.clone(),
        steps: summary.steps,
        origin,
        source,
        official,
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

pub fn view(runtime: &Runtime, identifier: &str) -> anyhow::Result<PlanView> {
    let detail = plan::show(runtime, identifier)?;
    let validation = plan::validate(runtime, identifier)?;
    let summary = plan::list(runtime)
        .plans
        .into_iter()
        .find(|summary| summary.identifier == detail.doc.identifier);
    let item = match &summary {
        Some(summary) => item(runtime, summary),
        None => PlanItem {
            identifier: detail.doc.identifier.clone(),
            name: detail.doc.name.clone(),
            description: detail.doc.description.clone(),
            steps: detail.doc.steps.len(),
            origin: Origin::User,
            source: detail.source.clone(),
            official: false,
        },
    };
    Ok(PlanView {
        item,
        path: detail.doc.path.as_ref().map(|p| p.display().to_string()),
        yaml: detail.yaml,
        steps: detail
            .doc
            .steps
            .iter()
            .map(|step| StepItem {
                id: step.id.clone(),
                tool: step.tool_name.clone(),
            })
            .collect(),
        ok: validation.ok,
        problems: validation.problems,
        notes: validation.notes,
    })
}
