pub mod button;
pub mod card;
pub mod chip;
pub mod dialog;
pub mod diff;
pub mod draft_row;
pub mod edges;
pub mod fields;
pub mod file;
pub mod gallery;
pub mod group;
pub mod header;
pub mod icons;
pub mod identity;
pub mod intro;
pub mod link;
pub mod missing;
pub mod node;
pub mod page;
pub mod rail;
pub mod row;
pub mod source;
pub mod state;
pub mod status;
pub mod tag;
pub mod toast;
pub mod trail;
pub mod used_by;
pub mod yaml;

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
