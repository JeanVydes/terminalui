//! A filler view consuming the remaining space along an axis.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};

use crate::context::Context;
use crate::input::InputEvent;
use crate::outcome::Outcome;
use crate::theme::Theme;
use crate::view::View;

/// Fills the remaining space along its parent's main axis, rendering nothing.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Spacer;

impl Spacer {
    /// Creates a `Spacer` leaf; layout allocates every free cell to it.
    pub fn new() -> Self {
        Self
    }
}

impl Default for Spacer {
    fn default() -> Self {
        Self::new()
    }
}

crate::view_kind!(Spacer => "spacer");

impl View for Spacer {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn as_any_ref(&self) -> &dyn std::any::Any {
        self
    }
    fn render(&mut self, _area: Rect, _buf: &mut Buffer, _cx: &mut Context, _theme: &Theme) {}
    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
