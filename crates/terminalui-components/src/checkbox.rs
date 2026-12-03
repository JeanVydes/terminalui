//! Checkbox: a labelled toggle with `[x]` / `[ ]` glyphs and an optional border.
use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

use super::chrome::{draw_box, Border, Chrome, Padding, Radius};
use super::layout::{row, Align};

/// Public state of the checkbox: area, checked.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckboxState {
    /// Whether the box is currently checked.
    pub checked: bool,
}

/// A labelled toggle with `[x]` / `[ ]` glyphs.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Checkbox {
    /// Public state: checked.
    pub state: CheckboxState,
    children: Vec<Node>,
}

impl Checkbox {
    /// Convenience: a single text label.
    pub fn with_label(text: impl Into<String>) -> Self {
        Self::new(vec![node("label", Text::new(text))])
    }
}

impl Checkbox {
    /// Compose a checkbox from arbitrary views as its label.
    pub fn new(children: Vec<Node>) -> Self {
        Self {
            state: CheckboxState { checked: false },
            children,
        }
    }

    /// Builder shorthand: set the checked state.
    pub fn with_checked(mut self, checked: bool) -> Self {
        self.state.checked = checked;
        self
    }

    /// Whether the box is checked.
    pub fn is_checked(&self) -> bool {
        self.state.checked
    }

    /// Flip the checked state.
    pub fn toggle(&mut self) -> bool {
        self.state.checked = !self.state.checked;
        self.state.checked
    }
}

terminalui_core::view_kind!(Checkbox => "checkbox");
terminalui_core::impl_style_capabilities!(Checkbox: Surface, Border, Text, Interaction);

impl View for Checkbox {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("on={}", self.state.checked))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let _focused = cx.is_focused();
        let rules = cx.resolved_styles();
        let color = |kind: fn(&terminalui_core::Style) -> Option<&terminalui_core::StyleColor>,
                     fallback| {
            rules
                .iter()
                .rev()
                .find_map(|rule| kind(rule))
                .map(|color| color.resolve(theme))
                .unwrap_or(fallback)
        };
        let background = rules.iter().rev().find_map(|rule| match rule {
            terminalui_core::Style::Background(color) => Some(color.resolve(theme)),
            _ => None,
        });
        let border = rules.iter().rev().find_map(|rule| match rule {
            terminalui_core::Style::Border {
                color,
                kind,
                radius,
            } => {
                let set = match kind {
                    terminalui_core::BorderKind::None => return None,
                    terminalui_core::BorderKind::Plain => super::chrome::BorderSet::Plain,
                    terminalui_core::BorderKind::Rounded => super::chrome::BorderSet::Rounded,
                    terminalui_core::BorderKind::Double => super::chrome::BorderSet::Double,
                    terminalui_core::BorderKind::Thick => super::chrome::BorderSet::Thick,
                };
                Some(Border {
                    set,
                    color: color.as_ref().map(|color| color.resolve(theme)),
                    radius: match radius {
                        terminalui_core::CornerRadius::None => Radius::None,
                        _ => Radius::Small,
                    },
                })
            }
            _ => None,
        });
        let radius = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Radius(radius) => Some(match radius {
                    terminalui_core::CornerRadius::None => Radius::None,
                    _ => Radius::Small,
                }),
                _ => None,
            })
            .unwrap_or(Radius::None);
        let checked_color = color(
            |rule| {
                if let terminalui_core::Style::Checked(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.success,
        );
        let fg = color(
            |rule| {
                if let terminalui_core::Style::Foreground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.foreground,
        );
        let glyph_char =
            |kind: fn(&terminalui_core::Style) -> Option<terminalui_core::StyleGlyph>, fallback| {
                rules
                    .iter()
                    .rev()
                    .find_map(|rule| kind(rule))
                    .map(|glyph| match glyph {
                        terminalui_core::StyleGlyph::Space => ' ',
                        terminalui_core::StyleGlyph::Dot => '·',
                        terminalui_core::StyleGlyph::Bullet => '•',
                        terminalui_core::StyleGlyph::Bar => '─',
                        terminalui_core::StyleGlyph::VerticalBar => '│',
                        terminalui_core::StyleGlyph::Slash => '/',
                        terminalui_core::StyleGlyph::Backslash => '\\',
                        terminalui_core::StyleGlyph::Arrow => '→',
                        terminalui_core::StyleGlyph::Chevron => '›',
                        terminalui_core::StyleGlyph::Check => '✓',
                        terminalui_core::StyleGlyph::Cross => '×',
                        terminalui_core::StyleGlyph::Block => '█',
                    })
                    .unwrap_or(fallback)
            };
        let chrome = Chrome {
            background,
            border: border.map(|border| {
                if cx.focused() {
                    Border {
                        color: Some(theme.accent),
                        ..border
                    }
                } else {
                    border
                }
            }),
            radius,
            padding: Padding::default(),
            border_gradient: None,
            fill_gradient: None,
        };
        let inner = draw_box(buf, area, &chrome, theme);
        let y = inner.y + inner.height / 2;
        let box_color = if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            theme.muted
        } else if self.state.checked {
            checked_color
        } else {
            fg
        };
        let glyph = if self.state.checked {
            glyph_char(
                |rule| {
                    if let terminalui_core::Style::CheckedGlyph(glyph) = rule {
                        Some(*glyph)
                    } else {
                        None
                    }
                },
                'x',
            )
        } else {
            glyph_char(
                |rule| {
                    if let terminalui_core::Style::UncheckedGlyph(glyph) = rule {
                        Some(*glyph)
                    } else {
                        None
                    }
                },
                ' ',
            )
        };
        buf.set_string(
            inner.x,
            y,
            format!("[{glyph}]"),
            Style::default().fg(box_color),
        );
        let content = Rect::new(inner.x + 4, y, inner.width.saturating_sub(4), 1);
        row(&mut self.children, content, Align::Left, 1, buf, cx, theme);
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

    fn measure(&self) -> Option<(u16, u16)> {
        let measured: u16 = self
            .children
            .iter()
            .filter_map(|child| child.view.measure().map(|(width, _)| width))
            .sum();
        let gaps = (self.children.len().saturating_sub(1)) as u16;
        Some((2 + 2 + measured + gaps, 1))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn activate(&mut self, _cx: &Context) -> bool {
        self.toggle();
        true
    }
}
