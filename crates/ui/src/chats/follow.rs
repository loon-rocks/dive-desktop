use leptos::html::Div;
use leptos::prelude::*;

const SLACK: i32 = 48;

pub fn near_bottom(scroll_top: i32, scroll_height: i32, client_height: i32) -> bool {
    scroll_height - scroll_top - client_height <= SLACK
}

#[derive(Clone, Copy)]
pub struct Follow {
    pub node: NodeRef<Div>,
    pinned: RwSignal<bool>,
}

impl Follow {
    pub fn new() -> Self {
        Self {
            node: NodeRef::new(),
            pinned: RwSignal::new(true),
        }
    }

    pub fn scrolled(self) {
        if let Some(element) = self.node.get_untracked() {
            self.pinned.set(near_bottom(
                element.scroll_top(),
                element.scroll_height(),
                element.client_height(),
            ));
        }
    }

    pub fn watch(self, track: impl Fn() + 'static) {
        Effect::new(move |_| {
            track();
            if self.pinned.get_untracked() {
                request_animation_frame(move || {
                    if let Some(element) = self.node.get_untracked() {
                        element.set_scroll_top(element.scroll_height());
                    }
                });
            }
        });
    }

    pub fn pin(self) {
        self.pinned.set(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_view_at_or_near_the_bottom_keeps_following() {
        assert!(near_bottom(600, 1000, 400));
        assert!(near_bottom(560, 1000, 400));
        assert!(!near_bottom(300, 1000, 400));
    }
}
