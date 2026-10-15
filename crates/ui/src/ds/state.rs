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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_pick_their_family_label_and_glyph() {
        assert_eq!(Status::Running.family(), "status-testing");
        assert_eq!(Status::Done.glyph(), Some(Glyph::Check));
        assert_eq!(Status::Missing.label(), "not found");
        assert_eq!(Status::Neutral.glyph(), None);
    }
}
