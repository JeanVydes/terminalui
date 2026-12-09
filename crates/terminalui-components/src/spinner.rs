//! Spinner: a rotating glyph for indeterminate or busy states.
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

use super::layout::{row, Align};
use super::presentation::RenderStyle;

/// Public state of the spinner: area, frame index and elapsed time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpinnerState {
    /// Index of the current animation frame.
    pub frame: usize,
    /// Time elapsed since the spinner was created.
    pub elapsed: Duration,
}

/// A rotating glyph, optionally with composed views next to it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Spinner {
    /// Which glyph set to draw. Defaults to [`RenderStyle::Native`].
    pub presentation: RenderStyle,
    /// Public state: area, frame index and elapsed time.
    pub state: SpinnerState,
    children: Vec<Node>,
}

impl Spinner {
    /// Convenience constructor: the label is a single [`Text`] view.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.children = vec![node("label", Text::new(label))];
        self
    }
}
impl Spinner {
    /// Creates a spinner.
    pub fn new() -> Self {
        Self {
            presentation: RenderStyle::Native,
            state: SpinnerState {
                frame: 0,
                elapsed: Duration::ZERO,
            },
            children: Vec::new(),
        }
    }

    /// Compose a spinner with arbitrary views next to the glyph.
    pub fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    /// Builder shorthand: pick the glyph set.
    pub fn with_presentation(mut self, presentation: RenderStyle) -> Self {
        self.presentation = presentation;
        self
    }

    fn children_width(&self) -> u16 {
        let measured: u16 = self
            .children
            .iter()
            .filter_map(|child| child.view.measure().map(|(width, _)| width))
            .sum();
        measured + self.children.len().min(1) as u16
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

terminalui_core::view_kind!(Spinner => "spinner");
terminalui_core::impl_style_capabilities!(Spinner: Surface, Text);

impl View for Spinner {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("frame={}", self.state.frame))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let glyph = 2u16;
        let gap = if self.children.is_empty() { 0 } else { 1 };
        Some((glyph + gap + self.children_width(), 1))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let color = cx
            .resolved_styles()
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Accent(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.accent);
        let frames = self.presentation.frames();
        let glyph = frames[self.state.frame % frames.len()];
        let y = area.y + area.height.saturating_sub(1) / 2;
        buf.set_string(area.x, y, glyph, Style::default().fg(color));
        if self.children.is_empty() {
            return;
        }
        let inner = Rect::new(area.x + 2, y, area.width.saturating_sub(2), 1);
        row(&mut self.children, inner, Align::Left, 1, buf, cx, theme);
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }

    fn tick(&mut self, delta: Duration, cx: &mut Context) {
        self.state.elapsed = self.state.elapsed.saturating_add(delta);
        let interval_ms = cx
            .resolved_styles()
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::IntervalMilliseconds(value) => Some((*value).max(1) as u64),
                _ => None,
            })
            .unwrap_or(90);
        let interval = Duration::from_millis(interval_ms);
        let frames = self.presentation.frames();
        let previous = frames.get(self.state.frame);
        if let Some(timing) = terminalui_animations::Cadence::sample(self.state.elapsed, interval) {
            self.state.elapsed = timing.remainder;
            let count = frames.len().max(1);
            let advances = usize::try_from(timing.steps % count as u128).unwrap_or(0);
            self.state.frame = (self.state.frame % count).saturating_add(advances) % count;
            if previous != frames.get(self.state.frame) {
                cx.request_redraw();
            }
            if frames.len() > 1 {
                cx.wake_after(timing.next);
            }
        }
        for child in &mut self.children {
            child.tick(delta, cx);
        }
    }
}
