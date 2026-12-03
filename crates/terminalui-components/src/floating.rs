//! FloatingBox: an anchored floating box that composites arbitrary children.
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::outline::quoted;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, TextStyle, View};

use super::chrome::{draw_box, Chrome};
use super::layout::column;

/// Resolve the box chrome from the inherited style rules, falling back to
/// the historical filled surface.
pub(crate) fn floating_chrome(cx: &Context, theme: &Theme) -> Chrome {
    let rules = cx.resolved_styles();
    let mut chrome = Chrome::filled(theme.secondary);
    for rule in rules {
        match rule {
            terminalui_core::Style::Background(color) => {
                chrome.background = Some(color.resolve(theme));
            }
            terminalui_core::Style::Border {
                color,
                kind,
                radius,
            } => {
                chrome.border = match kind {
                    terminalui_core::BorderKind::None => None,
                    _ => Some(super::chrome::Border {
                        set: match kind {
                            terminalui_core::BorderKind::Rounded => {
                                super::chrome::BorderSet::Rounded
                            }
                            terminalui_core::BorderKind::Double => super::chrome::BorderSet::Double,
                            terminalui_core::BorderKind::Thick => super::chrome::BorderSet::Thick,
                            _ => super::chrome::BorderSet::Plain,
                        },
                        color: color.as_ref().map(|color| color.resolve(theme)),
                        radius: match radius {
                            terminalui_core::CornerRadius::None => super::chrome::Radius::None,
                            _ => super::chrome::Radius::Small,
                        },
                    }),
                };
            }
            terminalui_core::Style::Radius(radius) => {
                chrome.radius = match radius {
                    terminalui_core::CornerRadius::None => super::chrome::Radius::None,
                    _ => super::chrome::Radius::Small,
                };
            }
            terminalui_core::Style::Padding {
                horizontal,
                vertical,
            } => {
                chrome.padding = super::chrome::Padding {
                    horizontal: (*horizontal).clamp(0, u16::MAX as i64) as u16,
                    vertical: (*vertical).clamp(0, u16::MAX as i64) as u16,
                };
            }
            _ => {}
        }
    }
    chrome
}

///
/// One of the nine anchors, or free `Coordinates` clamped to keep the box
/// inside its area. The box never owns meaning; the host decides what goes
/// inside and how it is animated (e.g. the `terminalui_animations::Effect` type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FloatingPosition {
    /// Top-left corner.
    TopLeft,
    /// Top edge, horizontally centered.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Left edge, vertically centered.
    CenterLeft,
    /// Center of the area.
    #[default]
    Center,
    /// Right edge, vertically centered.
    CenterRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, horizontally centered.
    BottomCenter,
    /// Bottom-right corner.
    BottomRight,
    /// Free position; clamped to keep the box inside its area.
    Coordinates {
        /// Horizontal offset of the box's left edge, in cells.
        x: u16,
        /// Vertical offset of the box's top edge, in cells.
        y: u16,
    },
}

/// Public state of the box: the last rendered area.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FloatingState {}

/// A bordered, floating box anchored inside its area. Content is composed:
/// pass arbitrary views (text, badges, buttons) as children.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FloatingBox {
    /// Box width in cells.
    pub width: u16,
    /// Where the box anchors inside its area.
    pub position: FloatingPosition,
    /// Public state: the last rendered area.
    pub state: FloatingState,
    children: Vec<Node>,
}

impl FloatingBox {
    /// Convenience constructor: a bold title line in the accent color plus body lines.
    pub fn with_title_body(title: impl Into<String>, body: Vec<impl Into<String>>) -> Self {
        let mut children = vec![node(
            "title",
            Text::new(title).with_style(TextStyle::default().bold()),
        )];
        children.extend(
            body.into_iter()
                .enumerate()
                .map(|(index, line)| node(format!("line-{index}"), Text::new(line))),
        );
        Self::new(children)
    }
}
impl FloatingBox {
    /// Compose a floating box from arbitrary views.
    pub fn new(children: Vec<Node>) -> Self {
        Self {
            width: 44,
            position: FloatingPosition::default(),
            state: FloatingState {},
            children,
        }
    }

    /// Builder shorthand: set the box width in cells; clamped to at least 8.
    pub fn with_width(mut self, width: u16) -> Self {
        self.width = width.max(8);
        self
    }

    /// Builder shorthand: anchor the box to a floating position.
    pub fn with_position(mut self, position: FloatingPosition) -> Self {
        self.position = position;
        self
    }

    /// Move the box to a floating position.
    pub fn set_position(&mut self, position: FloatingPosition) {
        self.position = position;
    }

    /// Total content height in cells, derived from measured children.
    pub fn content_height(&self, chrome: &Chrome) -> u16 {
        let inner: u16 = self
            .children
            .iter()
            .map(|child| child.view.measure().map(|(_, height)| height).unwrap_or(1))
            .sum();
        let vertical = u16::from(chrome.border.is_some()) * 2;
        inner + chrome.padding.vertical * 2 + vertical
    }

    /// Resolves the box rect inside `bounds`. Bounds come from the frame
    /// buffer at render time, so a floating box can cover sibling views.
    pub fn box_rect(&self, bounds: Rect, chrome: &Chrome) -> Rect {
        let width = self.width.min(bounds.width).max(1);
        let height = self.content_height(chrome).min(bounds.height).max(1);
        let (x, y) = match self.position {
            FloatingPosition::TopLeft => (bounds.x, bounds.y),
            FloatingPosition::TopCenter => (bounds.x + (bounds.width - width) / 2, bounds.y),
            FloatingPosition::TopRight => (bounds.x + bounds.width - width, bounds.y),
            FloatingPosition::CenterLeft => (bounds.x, bounds.y + (bounds.height - height) / 2),
            FloatingPosition::Center => (
                bounds.x + (bounds.width - width) / 2,
                bounds.y + (bounds.height - height) / 2,
            ),
            FloatingPosition::CenterRight => (
                bounds.x + bounds.width - width,
                bounds.y + (bounds.height - height) / 2,
            ),
            FloatingPosition::BottomLeft => (bounds.x, bounds.y + bounds.height - height),
            FloatingPosition::BottomCenter => (
                bounds.x + (bounds.width - width) / 2,
                bounds.y + bounds.height - height,
            ),
            FloatingPosition::BottomRight => (
                bounds.x + bounds.width - width,
                bounds.y + bounds.height - height,
            ),
            FloatingPosition::Coordinates { x, y } => {
                let max_x = bounds.x + bounds.width.saturating_sub(width);
                let max_y = bounds.y + bounds.height.saturating_sub(height);
                (x.min(max_x), y.min(max_y))
            }
        };
        Rect::new(x, y, width, height)
    }

    pub(crate) fn paint(
        &mut self,
        buf: &mut Buffer,
        cx: &mut Context,
        theme: &Theme,
        chrome: &Chrome,
    ) -> Rect {
        let rect = self.box_rect(buf.area, chrome);
        let inner = draw_box(buf, rect, chrome, theme);
        column(&mut self.children, inner, buf, cx, theme);
        rect
    }
}

terminalui_core::view_kind!(FloatingBox => "floating_box");
terminalui_core::impl_style_capabilities!(FloatingBox: Surface, Border, Text);

impl View for FloatingBox {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!(
            "position={}",
            quoted(&format!("{:?}", self.position))
        ))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, _area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let chrome = floating_chrome(cx, theme);
        self.paint(buf, cx, theme, &chrome);
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
