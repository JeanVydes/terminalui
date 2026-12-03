//! Overlay: a modal scrim that consumes pointer events underneath it and dims content.
use std::any::Any;

use crossterm::event::MouseEventKind;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::Context;
use terminalui_core::{Outcome, View};

fn dim(theme: &Theme) -> ratatui::style::Color {
    match theme.background {
        ratatui::style::Color::Rgb(red, green, blue) => ratatui::style::Color::Rgb(
            (red as u32 * 40 / 100) as u8,
            (green as u32 * 40 / 100) as u8,
            (blue as u32 * 40 / 100) as u8,
        ),
        _ => theme.muted,
    }
}

/// A modal scrim: blocks and dims everything underneath it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {}

impl Overlay {
    /// Creates an empty overlay.
    pub fn new() -> Self {
        Self {}
    }

    /// `true` when the cell at `(column, row)` is inside the overlay.
    pub fn is_hit(&self, area: Rect, column: u16, row: u16) -> bool {
        column >= area.x
            && column < area.x.saturating_add(area.width)
            && row >= area.y
            && row < area.y.saturating_add(area.height)
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

terminalui_core::view_kind!(Overlay => "overlay");
terminalui_core::impl_style_capabilities!(Overlay: Surface);

impl View for Overlay {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let background = cx
            .resolved_styles()
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Background(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or_else(|| dim(theme));
        // A real modal scrim: blank every cell under the overlay rather than
        // tint the background. The dimmed app must not bleed through.
        for y in area.y..area.y + area.height {
            buf.set_string(
                area.x,
                y,
                " ".repeat(area.width as usize),
                Style::default().bg(background),
            );
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let InputEvent::Mouse(mouse) = event else {
            return Outcome::Ignored;
        };
        let is_press = matches!(mouse.kind, MouseEventKind::Down(_));
        if is_press && self.is_hit(cx.area(), mouse.column, mouse.row) {
            Outcome::Consumed
        } else {
            Outcome::Ignored
        }
    }
}
