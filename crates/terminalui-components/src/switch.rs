//! An on/off switch rendered as a sliding knob in a track. Children compose
//! the label; the switch owns the track and the knob.

use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

/// Public state of the switch: on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchState {
    /// Whether the switch is currently on.
    pub on: bool,
}

/// A toggling switch. Label is composed: pass arbitrary views to
/// [`Switch::new`]; the common case is a single [`Text`] view.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Switch {
    /// Public state: on.
    pub state: SwitchState,
    children: Vec<Node>,
}

impl Switch {
    /// Convenience constructor: the label is a single [`Text`] view.
    pub fn with_label(label: impl Into<String>) -> Self {
        Self::new(vec![node("label", Text::new(label))])
    }

    /// Compose a switch from arbitrary views rendered after the track.
    pub fn new(children: Vec<Node>) -> Self {
        Self {
            state: SwitchState { on: false },
            children,
        }
    }

    /// Builder shorthand: set whether the switch starts on.
    pub fn with_on(mut self, on: bool) -> Self {
        self.state.on = on;
        self
    }

    /// Toggle the switch. Returns the new state.
    pub fn toggle(&mut self) -> bool {
        self.state.on = !self.state.on;
        self.state.on
    }

    /// Whether the switch is on.
    pub fn on(&self) -> bool {
        self.state.on
    }
}

impl Default for Switch {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

terminalui_core::view_kind!(Switch => "switch");
terminalui_core::impl_style_capabilities!(Switch: Surface, Text, Interaction);

impl View for Switch {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("on={}", self.state.on))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let mut width = 0u16;
        for child in &self.children {
            width = width.max(child.view.measure().map(|(w, _)| w).unwrap_or(0));
        }
        Some((8 + width, 1))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let _focused = cx.is_focused();
        if area.width == 0 || area.height == 0 {
            return;
        }
        let y = area.y;
        let muted = theme.muted;
        let rules = cx.resolved_styles();
        let on_color = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::On(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.success);
        let off_color = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Off(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(muted);
        let track = if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            muted
        } else if self.state.on {
            on_color
        } else {
            off_color
        };
        let knob_color = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Thumb(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.foreground);
        let knob = if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            muted
        } else if cx.focused() {
            theme.accent
        } else {
            knob_color
        };
        const TRACK_WIDTH: u16 = 6;
        let track_style = Style::default().fg(track);
        let knob_style = Style::default().fg(knob);
        for x in 0..TRACK_WIDTH {
            buf.set_string(area.x + x, y, "─", track_style);
        }
        let knob_x = if self.state.on {
            area.x + TRACK_WIDTH - 1
        } else {
            area.x
        };
        buf.set_string(knob_x, y, "●", knob_style);
        let content = Rect::new(
            area.x + TRACK_WIDTH + 2,
            y,
            area.width.saturating_sub(TRACK_WIDTH + 2),
            1,
        );
        for child in &mut self.children {
            child.render(content, buf, cx, theme);
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let _focused = cx.is_focused();
        if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            return Outcome::Ignored;
        }
        match event {
            InputEvent::Mouse(mouse) => {
                let is_click = matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left));
                let inside = mouse.column >= cx.area().x
                    && mouse.column < cx.area().x.saturating_add(cx.area().width)
                    && mouse.row >= cx.area().y
                    && mouse.row < cx.area().y.saturating_add(cx.area().height);
                if is_click && inside {
                    self.toggle();
                    return Outcome::Consumed;
                }
                Outcome::Ignored
            }
            InputEvent::Key(key) => {
                if !cx.focused() || key.kind != KeyEventKind::Press {
                    return Outcome::Ignored;
                }
                if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    self.toggle();
                    return Outcome::Consumed;
                }
                Outcome::Ignored
            }
            _ => Outcome::Ignored,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn activate(&mut self, _cx: &Context) -> bool {
        self.toggle();
        true
    }
}
