//! A menu with a field in it, which finds what else is in the menu. It
//! stays open for more than one click or key, so that a page of it can
//! lead to the next, and its height changes while it is open.

use super::{EDGE, Menu};
use egui::{Id, PopupCloseBehavior, RectAlign};

impl Menu<'_> {
    /// Has it stay open whatever is clicked or pressed in it: what it shows
    /// closes it, by `Ui::close`. A click elsewhere, Escape and Tab still do.
    pub fn stays(mut self) -> Self {
        let behavior = PopupCloseBehavior::CloseOnClickOutside;
        self.popup = self.popup.close_behavior(behavior);
        self.stays = true;
        self
    }

    /// What it goes by, for what is kept while it is open.
    pub fn id(&self) -> Id {
        self.popup.get_id()
    }

    /// Whether it was open before this frame.
    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Has it open over its button where there is no room under it for
    /// `wants` points and more over it. Returns whether it does, and the
    /// most height it can have there. egui chooses by the height it has,
    /// and one that grows would go from one side to the other.
    pub fn side(mut self, wants: f32) -> (Self, bool, f32) {
        let button = &self.button;
        let window = button.ctx.content_rect().shrink(EDGE);
        let under = window.bottom() - button.rect.bottom();
        let over = button.rect.top() - window.top();
        let goes_over = under < wants && over > under;
        if goes_over {
            self.popup = self.popup.align(RectAlign::TOP_START);
        }
        let style = button.ctx.global_style();
        let frame = style.spacing.menu_margin.sum().y + 2.0;
        let room = if goes_over { over } else { under } - frame;
        (self, goes_over, room)
    }
}
