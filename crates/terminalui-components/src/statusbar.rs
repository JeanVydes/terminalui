//! A one-row status bar. Composed views flow from the left and from the
//! right edge, separated by a muted hairline. Focusable children see events
//! through the normal tree walk like anywhere else.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Node, Outcome, View};

const SEPARATOR: &str = " │ ";
/// Width assumed for children that do not implement `measure()`.
const DEFAULT_UNMEASURED: u16 = 12;

/// Public state of the bar: the last rendered area.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusBarState {}

/// One row of segments pinned to the left and right edges of the bar.
/// The trailing [`StatusBar::right`] children render flush to the right.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusBar {
    /// Public state: the last rendered area.
    pub state: StatusBarState,
    children: Vec<Node>,
    /// Number of trailing children pinned to the right edge.
    right_count: usize,
}

impl StatusBar {
    /// Creates an empty status bar.
    pub fn new() -> Self {
        Self {
            state: StatusBarState {},
            children: Vec::new(),
            right_count: 0,
        }
    }

    /// Append composed views to the left-pinned cluster.
    pub fn left(mut self, children: Vec<Node>) -> Self {
        let split = self.children.len() - self.right_count;
        let tail: Vec<Node> = self.children.split_off(split);
        self.children.extend(children);
        self.children.extend(tail);
        self
    }

    /// Append composed views to the right-pinned cluster.
    pub fn right(mut self, children: Vec<Node>) -> Self {
        self.right_count += children.len();
        self.children.extend(children);
        self
    }

    fn left_count(&self) -> usize {
        self.children.len() - self.right_count
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

fn width_of(node: &Node) -> u16 {
    node.view
        .measure()
        .map(|(width, _)| width)
        .unwrap_or(DEFAULT_UNMEASURED)
}

terminalui_core::view_kind!(StatusBar => "status_bar");
terminalui_core::impl_style_capabilities!(StatusBar: Surface, Text);

impl View for StatusBar {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let width: u16 = self
            .children
            .iter()
            .map(|node| width_of(node) + SEPARATOR.chars().count() as u16)
            .sum();
        Some((width.max(1), 1))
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
        let separator = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::SeparatorColor(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.muted);
        buf.set_style(area, Style::default().bg(background));

        let separator_style = Style::default().fg(separator).bg(background);
        let count = self.left_count();
        let right_count = self.right_count;
        let sep = SEPARATOR.chars().count() as u16;
        let right_total: u16 = self.children[count..].iter().map(width_of).sum::<u16>()
            + sep.saturating_mul(right_count.saturating_sub(1) as u16);
        let protected = (area.x + area.width).saturating_sub(right_total);

        let mut x = area.x;
        for (index, child) in self.children[..count].iter_mut().enumerate() {
            let width = width_of(child).min(protected.saturating_sub(x));
            if width == 0 {
                break;
            }
            child
                .view
                .render(Rect::new(x, area.y, width, 1), buf, cx, theme);
            x += width;
            if index + 1 < count {
                buf.set_string(x, area.y, SEPARATOR, separator_style);
                x += sep;
            }
        }

        let mut right_x = protected;
        for (index, child) in self.children[count..].iter_mut().enumerate() {
            let width = width_of(child);
            child
                .view
                .render(Rect::new(right_x, area.y, width, 1), buf, cx, theme);
            right_x += width;
            if index + 1 < right_count {
                buf.set_string(right_x, area.y, SEPARATOR, separator_style);
                right_x += sep;
            }
        }
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
