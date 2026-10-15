use super::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ItemState {
    #[default]
    Default,
    Hover,
    Selected,
    Focus,
    Draft,
    Queued,
    Stub,
    Testing,
    Running,
    Ready,
    Done,
    Failed,
    Missing,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Testing,
    Running,
    Ready,
    Done,
    Failed,
    Missing,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Spin,
    Check,
    Cross,
    Warn,
}

impl ItemState {
    pub fn class(self) -> &'static str {
        match self {
            ItemState::Default => "state-default",
            ItemState::Hover => "state-hover",
            ItemState::Selected => "state-selected",
            ItemState::Focus => "state-focus",
            ItemState::Draft => "state-draft",
            ItemState::Queued => "state-queued",
            ItemState::Stub => "state-stub",
            ItemState::Testing => "state-testing",
            ItemState::Running => "state-running",
            ItemState::Ready => "state-ready",
            ItemState::Done => "state-done",
            ItemState::Failed => "state-failed",
            ItemState::Missing => "state-missing",
            ItemState::Disabled => "state-disabled",
        }
    }

    pub fn status(self) -> Option<Status> {
        match self {
            ItemState::Testing => Some(Status::Testing),
            ItemState::Running => Some(Status::Running),
            ItemState::Ready => Some(Status::Ready),
            ItemState::Done => Some(Status::Done),
            ItemState::Failed => Some(Status::Failed),
            ItemState::Missing => Some(Status::Missing),
            _ => None,
        }
    }

    pub fn tag(self) -> Option<&'static str> {
        match self {
            ItemState::Draft => Some("draft"),
            ItemState::Queued => Some("queued"),
            ItemState::Stub => Some("stub"),
            _ => None,
        }
    }
}

impl Status {
    pub const ALL: [Status; 7] = [
        Status::Testing,
        Status::Running,
        Status::Ready,
        Status::Done,
        Status::Failed,
        Status::Missing,
        Status::Neutral,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Status::Testing => "testing",
            Status::Running => "running",
            Status::Ready => "ready",
            Status::Done => "done",
            Status::Failed => "failed",
            Status::Missing => "not found",
            Status::Neutral => "idle",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Status::Testing | Status::Running => "status-testing",
            Status::Ready | Status::Done => "status-ready",
            Status::Failed => "status-failed",
            Status::Missing => "status-missing",
            Status::Neutral => "status-neutral",
        }
    }

    pub fn glyph(self) -> Option<Glyph> {
        match self {
            Status::Testing | Status::Running => Some(Glyph::Spin),
            Status::Ready | Status::Done => Some(Glyph::Check),
            Status::Failed => Some(Glyph::Cross),
            Status::Missing => Some(Glyph::Warn),
            Status::Neutral => None,
        }
    }
}

pub fn classes(base: &str, kind: Option<Kind>, state: ItemState) -> String {
    let mut classes = vec![base, state.class()];
    if let Some(kind) = kind {
        classes.insert(1, kind.class());
    }
    classes.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_name_the_component_kind_and_state() {
        assert_eq!(
            classes("ds-chip", Some(Kind::Plan), ItemState::Draft),
            "ds-chip kind-plan state-draft"
        );
        assert_eq!(
            classes("ds-tag", None, ItemState::Default),
            "ds-tag state-default"
        );
    }

    #[test]
    fn only_status_states_carry_a_status_and_only_three_carry_a_tag() {
        assert_eq!(ItemState::Missing.status(), Some(Status::Missing));
        assert_eq!(ItemState::Selected.status(), None);
        assert_eq!(ItemState::Draft.tag(), Some("draft"));
        assert_eq!(ItemState::Queued.tag(), Some("queued"));
        assert_eq!(ItemState::Testing.tag(), None);
    }

    #[test]
    fn statuses_pick_their_family_label_and_glyph() {
        assert_eq!(Status::Running.family(), "status-testing");
        assert_eq!(Status::Done.glyph(), Some(Glyph::Check));
        assert_eq!(Status::Missing.label(), "not found");
        assert_eq!(Status::Neutral.glyph(), None);
    }
}
