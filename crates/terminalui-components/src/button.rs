//! Button: the main interactive leaf. Composes a label, optional icon and a variant.
use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

use super::chrome::{draw_box, Border, BorderSet, Chrome, Padding, Radius};
use super::layout::{row, Align};
use super::spinner::Spinner;

/// Visual significance of the button. Maps to theme colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ButtonVariant {
    /// The primary action; filled with the theme primary color.
    Primary,
    /// A secondary action; filled with the theme secondary color.
    Secondary,
    /// A destructive action; filled with the theme destructive color.
    Destructive,
    /// No border, no fill; just the label.
    Ghost,
    /// Outlined, transparent fill.
    Outline,
}

/// Public state of the button: area, loading and activation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonState {
    /// Whether the button shows a spinner instead of its label.
    pub loading: bool,
    /// Set when the button is activated (key, click or programmatic press);
    /// drained by the host with [`Button::take_pressed`].
    pub pressed: bool,
    /// True while the primary mouse button is held down on the button.
    /// Purely visual (pressed look); activation is reported on release of
    /// the click as usual.
    pub active: bool,
}

const SPINNER_SLOT: &str = "__spinner";

/// A pressable button with variants, loading state and composed content.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    /// Visual significance of the button.
    pub variant: ButtonVariant,
    /// Public state: area, loading and activation.
    pub state: ButtonState,
    children: Vec<Node>,
}

impl Button {
    /// Convenience constructor: the content is a single [`Text`] view.
    pub fn new(variant: ButtonVariant, label: impl Into<String>) -> Self {
        Self::with_children(variant, vec![node("label", Text::new(label))])
    }

    /// Set the loading state; a spinner is composed into the content while loading.
    pub fn set_loading(&mut self, loading: bool) {
        self.state.loading = loading;
        if loading {
            self.state.active = false;
        }
        match loading {
            true => {
                let has_spinner = self
                    .children
                    .iter()
                    .any(|child| child.view.as_any_ref().is::<Spinner>());
                if !has_spinner {
                    self.children.insert(0, node(SPINNER_SLOT, Spinner::new()));
                }
            }
            false => {
                self.children
                    .retain(|child| !child.view.as_any_ref().is::<Spinner>());
            }
        }
    }
}

impl Button {
    /// Compose a button from arbitrary views.
    pub fn with_children(variant: ButtonVariant, children: Vec<Node>) -> Self {
        Self {
            variant,
            state: ButtonState {
                loading: false,
                pressed: false,
                active: false,
            },
            children,
        }
    }

    /// Programmatic activation (e.g. `tree.press(id)`).
    pub fn press(&mut self) -> bool {
        let ok = !self.state.loading;
        if ok {
            self.state.pressed = true;
        }
        ok
    }

    /// Drains the activation flag. Returns true once per activation.
    pub fn take_pressed(&mut self) -> bool {
        std::mem::take(&mut self.state.pressed)
    }

    fn hit(&self, area: Rect, column: u16, row: u16) -> bool {
        column >= area.x
            && column < area.x.saturating_add(area.width)
            && row >= area.y
            && row < area.y.saturating_add(area.height)
    }

    fn focusable_now(&self) -> bool {
        !self.state.loading
    }

    fn background(&self, theme: &Theme) -> Color {
        match self.variant {
            ButtonVariant::Primary => theme.primary,
            ButtonVariant::Secondary => theme.secondary,
            ButtonVariant::Destructive => theme.destructive,
            ButtonVariant::Ghost => theme.background,
            ButtonVariant::Outline => theme.background,
        }
    }

    /// Hover/active shade of a filled variant: lighten RGB fills so the
    /// emphasized state reads as the same hue, brighter. Non-RGB fills fall
    /// back to the accent color, which contrasts in every shipped palette.
    fn emphasized_fill(fill: Color, accent: Color) -> Color {
        match fill {
            Color::Rgb(red, green, blue) => Color::Rgb(
                red.saturating_add(38),
                green.saturating_add(38),
                blue.saturating_add(38),
            ),
            _ => accent,
        }
    }

    fn content_width(&self, padding: u16, has_border: bool) -> u16 {
        let measured: u16 = self
            .children
            .iter()
            .filter_map(|child| child.view.measure().map(|(width, _)| width))
            .sum::<u16>()
            + self.children.len().saturating_sub(1) as u16;
        let border = u16::from(has_border) * 2;
        measured + padding * 2 + border
    }
}

terminalui_core::view_kind!(Button => "button");
terminalui_core::impl_style_capabilities!(Button: Surface, Border, Text, Interaction);

impl View for Button {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!(
            "pressed={}, loading={}",
            self.state.pressed, self.state.loading
        ))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        Some((self.content_width(1, false), 1))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let _focused = if self.focusable_now() {
            cx.is_focused()
        } else {
            false
        };
        let rules = cx.resolved_styles();
        let ring = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::FocusRing(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.ring);
        let background_override = rules.iter().rev().find_map(|rule| match rule {
            terminalui_core::Style::Background(color) => Some(color.resolve(theme)),
            _ => None,
        });
        let padding_x = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::PaddingX(value) => u16::try_from(*value).ok(),
                _ => None,
            })
            .unwrap_or(1);
        let host_border = rules.iter().rev().find_map(|rule| match rule {
            terminalui_core::Style::Border {
                color,
                kind,
                radius,
            } => {
                let set = match kind {
                    terminalui_core::BorderKind::None => return None,
                    terminalui_core::BorderKind::Plain => BorderSet::Plain,
                    terminalui_core::BorderKind::Rounded => BorderSet::Rounded,
                    terminalui_core::BorderKind::Double => BorderSet::Double,
                    terminalui_core::BorderKind::Thick => BorderSet::Thick,
                };
                let radius = match radius {
                    terminalui_core::CornerRadius::None => Radius::None,
                    _ => Radius::Small,
                };
                Some(Border {
                    set,
                    color: color.as_ref().map(|value| value.resolve(theme)),
                    radius,
                })
            }
            _ => None,
        });
        let radius = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Radius(value) => Some(match value {
                    terminalui_core::CornerRadius::None => Radius::None,
                    _ => Radius::Small,
                }),
                _ => None,
            })
            .or_else(|| host_border.map(|border| border.radius))
            .unwrap_or(Radius::None);
        let emphasized = cx.focused() || self.state.active;
        let is_outline = matches!(self.variant, ButtonVariant::Outline);
        let is_ghost = matches!(self.variant, ButtonVariant::Ghost);
        let transparent_fill = is_ghost || is_outline;
        let emphasized_filled = !transparent_fill && emphasized && host_border.is_none();
        let background = if transparent_fill {
            background_override
        } else if emphasized_filled {
            let base = background_override.unwrap_or(self.background(theme));
            Some(Self::emphasized_fill(base, theme.accent))
        } else {
            match background_override {
                Some(color) => Some(color),
                None if cx.has_interaction(terminalui_core::InteractionState::Disabled) => {
                    Some(theme.muted)
                }
                None => Some(self.background(theme)),
            }
        };
        let border = if let Some(host) = host_border {
            let color = match host.color {
                Some(color) => Some(
                    if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
                        theme.muted
                    } else if emphasized {
                        ring
                    } else {
                        color
                    },
                ),
                None => Some(
                    if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
                        theme.muted
                    } else if emphasized {
                        ring
                    } else {
                        theme.border
                    },
                ),
            };
            Some(Border {
                color,
                radius,
                ..host
            })
        } else if is_outline {
            let color = if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
                theme.muted
            } else if emphasized {
                ring
            } else {
                theme.border
            };
            Some(Border {
                set: BorderSet::Plain,
                color: Some(color),
                radius,
            })
        } else if is_ghost && emphasized {
            Some(Border {
                set: BorderSet::Plain,
                color: Some(ring),
                radius,
            })
        } else {
            None
        };
        let chrome = Chrome {
            background,
            border,
            radius,
            padding: Padding {
                horizontal: padding_x,
                vertical: 0,
            },
            border_gradient: None,
            fill_gradient: None,
        };
        let width = self
            .content_width(padding_x, border.is_some())
            .min(area.width);
        let x = area.x + area.width.saturating_sub(width) / 2;
        let rect = Rect::new(x, area.y, width.max(1), 1);
        let inner = draw_box(buf, rect, &chrome, theme);
        row(&mut self.children, inner, Align::Center, 1, buf, cx, theme);
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let _focused = if self.focusable_now() {
            cx.is_focused()
        } else {
            false
        };
        if self.state.loading {
            self.state.active = false;
            return Outcome::Ignored;
        }
        if let InputEvent::Mouse(mouse) = event {
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if self.hit(cx.area(), mouse.column, mouse.row) {
                        self.state.pressed = true;
                        self.state.active = true;
                        return Outcome::Consumed;
                    }
                }
                MouseEventKind::Up(MouseButton::Left) if self.state.active => {
                    self.state.active = false;
                    return Outcome::Consumed;
                }
                MouseEventKind::Up(MouseButton::Left) => {}
                _ => {}
            }
            return Outcome::Ignored;
        }
        if !cx.focused() {
            return Outcome::Ignored;
        }
        let InputEvent::Key(key) = event else {
            return Outcome::Ignored;
        };
        if key.kind != KeyEventKind::Press {
            return Outcome::Ignored;
        }
        if key.code == KeyCode::Enter || key.code == KeyCode::Char(' ') {
            self.state.pressed = true;
            return Outcome::Consumed;
        }
        Outcome::Ignored
    }

    fn focusable(&self) -> bool {
        self.focusable_now()
    }

    fn activate(&mut self, _cx: &Context) -> bool {
        self.press()
    }
}
