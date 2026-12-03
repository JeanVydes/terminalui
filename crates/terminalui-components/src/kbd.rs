//! A keyboard key cap. Rendered as a single-row pill: background, bold
//! foreground, bracketed label. Compose several into hint rows with a
//! horizontal stack plus [`terminalui_core::Text`] views.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::outline::quoted;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, View};

/// Public state of the key cap: the last rendered area.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KbdState {}

/// A single key cap. Pass the key text (e.g. `"Ctrl"`, `"Enter"`, `"F1"`);
/// for combined modifiers compose the pill yourself with separate [`Kbd`]s
/// plus [`terminalui_core::Text`].
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Kbd {
    /// The key text, e.g. `Ctrl`, `Enter`, `F1`.
    pub key: String,
    /// Where the cap rendered in the last pass.
    pub state: KbdState,
}

impl Kbd {
    /// Creates a key cap with the given key text.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            state: KbdState {},
        }
    }
}

terminalui_core::view_kind!(Kbd => "kbd");
terminalui_core::impl_style_capabilities!(Kbd: Surface, Text);

impl View for Kbd {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("key={}", quoted(&self.key)))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let width = self.key.chars().count() as u16 + 4;
        Some((width, 1))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let rules = cx.resolved_styles();
        let background = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Background(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.secondary);
        let foreground = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Foreground(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.foreground);
        let style = Style::default()
            .bg(background)
            .fg(foreground)
            .add_modifier(Modifier::BOLD);
        buf.set_stringn(
            area.x,
            area.y,
            format!("[ {} ]", self.key),
            area.width as usize,
            style,
        );
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
