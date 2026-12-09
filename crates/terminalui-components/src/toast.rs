//! Toast: a transient notification with kind styling that fades after its TTL.
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::outline::quoted;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, TextStyle, View};

use super::floating::{FloatingBox, FloatingPosition};

/// Toast significance. Maps to a color via the theme, like a badge variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ToastKind {
    /// Informational; uses the theme accent color.
    Info,
    /// Positive outcome; uses the theme success color.
    Success,
    /// Warning; uses the theme warning color.
    Warning,
    /// Error/failure; uses the theme destructive color.
    Destructive,
}

/// Public state of the toast: area and elapsed time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ToastState {
    /// Time elapsed since the toast was created.
    pub elapsed: Duration,
}

/// A transient notification anchored inside its area. The content is composed:
/// pass arbitrary views to [`Toast::with_children`].
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Toast {
    /// Significance of the toast; selects the title and the accent color.
    pub kind: ToastKind,
    /// Time to live before the toast fades out.
    pub ttl: Duration,
    /// Public state: area and elapsed time.
    pub state: ToastState,
    floating: FloatingBox,
}

impl Toast {
    /// Convenience constructor: a bold kind title plus the message as [`Text`] views.
    pub fn new(kind: ToastKind, message: impl Into<String>) -> Self {
        let children = vec![
            node(
                "title",
                Text::new(Self::kind_title(kind)).with_style(TextStyle::default().bold()),
            ),
            node("message", Text::new(message)),
        ];
        Self::with_children(kind, children)
    }

    /// Compose a toast from arbitrary views.
    pub fn with_children(kind: ToastKind, children: Vec<Node>) -> Self {
        Self {
            kind,
            ttl: Duration::from_secs(4),
            state: ToastState {
                elapsed: Duration::ZERO,
            },
            floating: FloatingBox::new(children).with_position(FloatingPosition::BottomRight),
        }
    }
}
impl Toast {
    /// Builder shorthand: set the time to live.
    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Builder shorthand: anchor the toast to a floating position.
    pub fn with_position(mut self, position: FloatingPosition) -> Self {
        self.floating = self.floating.with_position(position);
        self
    }

    /// Builder shorthand: set the box width in cells.
    pub fn with_width(mut self, width: u16) -> Self {
        self.floating = self.floating.with_width(width);
        self
    }

    /// Whether the toast's time-to-live has elapsed.
    pub fn expired(&self) -> bool {
        self.state.elapsed >= self.ttl
    }

    fn kind_title(kind: ToastKind) -> &'static str {
        match kind {
            ToastKind::Info => "Info",
            ToastKind::Success => "Success",
            ToastKind::Warning => "Warning",
            ToastKind::Destructive => "Error",
        }
    }
}

terminalui_core::view_kind!(Toast => "toast");

impl View for Toast {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!(
            "kind={}, expired={}",
            quoted(&format!("{:?}", self.kind)),
            self.expired()
        ))
    }

    fn children(&self) -> &[Node] {
        self.floating.children()
    }

    fn children_mut(&mut self) -> &mut [Node] {
        self.floating.children_mut()
    }

    fn render(&mut self, _area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let accent = match self.kind {
            ToastKind::Info => theme.accent,
            ToastKind::Success => theme.success,
            ToastKind::Warning => theme.warning,
            ToastKind::Destructive => theme.destructive,
        };
        let mut chrome = super::floating::floating_chrome(cx, theme);
        chrome.border = Some(super::chrome::Border {
            set: super::chrome::BorderSet::Plain,
            color: Some(accent),
            radius: super::chrome::Radius::None,
        });
        self.floating.paint(buf, cx, theme, &chrome);
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }

    fn tick(&mut self, delta: Duration, cx: &mut Context) {
        let expired = self.expired();
        self.state.elapsed = self.state.elapsed.saturating_add(delta);
        if expired != self.expired() {
            cx.request_redraw();
        }
        if !self.expired() {
            cx.wake_after(self.ttl.saturating_sub(self.state.elapsed));
        }
        self.floating.tick(delta, cx);
    }
}
