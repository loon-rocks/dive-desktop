use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Handoff,
    Subagent,
    TransferBack,
    Uses,
    StepOrder,
}

impl Edge {
    pub fn class(self) -> &'static str {
        match self {
            Edge::Handoff => "ds-edge handoff",
            Edge::Subagent => "ds-edge subagent",
            Edge::TransferBack => "ds-edge transfer-back",
            Edge::Uses => "ds-edge uses",
            Edge::StepOrder => "ds-edge step-order",
        }
    }

    pub fn dash(self) -> Option<&'static str> {
        match self {
            Edge::Subagent => Some("6 4"),
            Edge::TransferBack | Edge::Uses => Some("2 4"),
            Edge::Handoff | Edge::StepOrder => None,
        }
    }

    pub fn arrow(self) -> bool {
        self != Edge::Uses
    }

    pub fn label(self) -> &'static str {
        match self {
            Edge::Handoff => "handoff · transfer_to_",
            Edge::Subagent => "subagent · agent__",
            Edge::TransferBack => "transfer_back",
            Edge::Uses => "uses",
            Edge::StepOrder => "step order",
        }
    }
}

#[component]
pub fn EdgeSample(edge: Edge) -> impl IntoView {
    view! {
        <span class="ds-edge-sample">
            <svg class=edge.class() width="74" height="12" viewBox="0 0 74 12" aria-hidden="true">
                <path class="line" d="M0 6 H70" stroke-dasharray=edge.dash() />
                {edge.arrow().then(|| view! { <path class="head" d="M64 2 L72 6 L64 10" /> })}
            </svg>
            <span>{edge.label()}</span>
        </span>
    }
}

#[component]
pub fn EdgeLegend(#[prop(into)] edges: Vec<Edge>) -> impl IntoView {
    view! {
        <div class="ds-edge-legend">
            {edges.into_iter().map(|edge| view! { <EdgeSample edge /> }).collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_handoffs_and_step_order_are_solid_and_uses_has_no_arrow() {
        assert_eq!(Edge::Handoff.dash(), None);
        assert_eq!(Edge::StepOrder.dash(), None);
        assert_eq!(Edge::Subagent.dash(), Some("6 4"));
        assert_eq!(Edge::TransferBack.dash(), Some("2 4"));
        assert!(!Edge::Uses.arrow());
        assert!(Edge::Handoff.arrow());
    }
}
