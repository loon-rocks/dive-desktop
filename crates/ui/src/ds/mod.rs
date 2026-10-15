pub mod gallery;
pub mod icons;
pub mod identity;
pub mod state;
pub mod status;
pub mod tag;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Agent,
    Plan,
    Tool,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Agent, Kind::Plan, Kind::Tool];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Agent => "Agent",
            Kind::Plan => "Plan",
            Kind::Tool => "Tool",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Kind::Agent => "kind-agent",
            Kind::Plan => "kind-plan",
            Kind::Tool => "kind-tool",
        }
    }
}
