//! Single-choice radio group. Options are composed views (usually [`Text`]);
//! the group owns where the glyph goes and which option is active.

use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use serde::{Deserialize, Serialize};
use std::any::Any;

use super::scroll::clamp_view;
use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

/// Public state of the group: cursor, offset.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RadioState {
    /// Option the keyboard and mouse point at.
    pub cursor: usize,
    /// First visible option when the list overflows.
    pub offset: usize,
}

/// A vertical group of single-choice options. The active option is
/// reported through [`RadioGroup::selected`].
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RadioGroup {
    /// Public state: cursor, offset.
    pub state: RadioState,
    /// Active option, if any has been picked.
    pub selected: Option<usize>,
    children: Vec<Node>,
    hit_areas: Vec<Rect>,
}

impl RadioGroup {
    /// Convenience constructor: every option is a [`Text`] view.
    pub fn with_options(options: Vec<impl Into<String>>) -> Self {
        let children = options
            .into_iter()
            .enumerate()
            .map(|(index, option)| node(format!("option-{index}"), Text::new(option)))
            .collect();
        Self::new(children)
    }

    /// Compose a group from arbitrary views, one per option.
    pub fn new(children: Vec<Node>) -> Self {
        Self {
            state: RadioState {
                cursor: 0,
                offset: 0,
            },
            selected: None,
            children,
            hit_areas: Vec::new(),
        }
    }

    /// Builder shorthand: pre-select the given option index.
    pub fn with_selected(mut self, selected: usize) -> Self {
        if selected < self.children.len() {
            self.selected = Some(selected);
            self.state.cursor = selected;
        }
        self
    }

    /// The active option, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    fn body_height(&self, area: Rect) -> usize {
        area.height as usize
    }

    fn clamp_view(&mut self, area: Rect) {
        let (cursor, offset) = clamp_view(
            self.state.cursor,
            self.state.offset,
            self.body_height(area),
            self.children.len(),
        );
        self.state.cursor = cursor;
        self.state.offset = offset;
    }

    fn pick(&mut self, index: usize, area: Rect) -> Outcome {
        if self.children.is_empty() {
            return Outcome::Ignored;
        }
        let index = index.min(self.children.len() - 1);
        self.state.cursor = index;
        self.clamp_view(area);
        self.selected = Some(index);
        Outcome::Consumed
    }

    fn move_cursor(&mut self, index: usize, area: Rect) -> Outcome {
        if self.children.is_empty() {
            return Outcome::Ignored;
        }
        self.state.cursor = index.min(self.children.len() - 1);
        self.clamp_view(area);
        Outcome::Consumed
    }
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

terminalui_core::view_kind!(RadioGroup => "radio_group");
terminalui_core::impl_style_capabilities!(RadioGroup: Text, Interaction);

impl View for RadioGroup {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        let selected = self
            .selected
            .map(|index| index.to_string())
            .unwrap_or_else(|| "none".to_string());
        Some(format!(
            "selected={}, offset={}",
            selected, self.state.offset
        ))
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
        self.clamp_view(area);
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
        let highlight_bg = color(
            |rule| {
                if let terminalui_core::Style::HighlightBackground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.muted,
        );
        let highlight_fg = color(
            |rule| {
                if let terminalui_core::Style::HighlightForeground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.foreground,
        );
        let on_color = color(
            |rule| {
                if let terminalui_core::Style::On(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.primary,
        );
        let off_color = color(
            |rule| {
                if let terminalui_core::Style::Off(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.foreground,
        );
        let bold = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::BoldCurrent(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(true);
        self.hit_areas.clear();

        let visible = self.body_height(area);
        for visible_index in 0..visible {
            let index = self.state.offset + visible_index;
            let Some(child) = self.children.get_mut(index) else {
                break;
            };
            let y = area.y + visible_index as u16;
            let active = self.selected == Some(index);
            let highlighted = index == self.state.cursor && cx.focused();
            let mut row_style = Style::default();
            if highlighted {
                row_style = row_style.bg(highlight_bg).fg(highlight_fg);
                if bold {
                    row_style = row_style.add_modifier(Modifier::BOLD);
                }
            }
            let row_rect = Rect::new(area.x, y, area.width, 1);
            buf.set_style(row_rect, row_style);
            let glyph_color = if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
                theme.muted
            } else if active {
                on_color
            } else {
                off_color
            };
            let glyph = if active { "(●)" } else { "( )" };
            buf.set_string(area.x, y, glyph, Style::default().fg(glyph_color));
            let content = Rect::new(area.x + 4, y, area.width.saturating_sub(4), 1);
            child.render(content, buf, cx, theme);
            self.hit_areas.push(row_rect);
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let _focused = cx.is_focused();
        if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            return Outcome::Ignored;
        }
        match event {
            InputEvent::Key(key) => {
                if !cx.focused() || key.kind != KeyEventKind::Press {
                    return Outcome::Ignored;
                }
                match key.code {
                    KeyCode::Up => {
                        let index = self.state.cursor.saturating_sub(1);
                        self.move_cursor(index, cx.area())
                    }
                    KeyCode::Down => self.move_cursor(self.state.cursor + 1, cx.area()),
                    KeyCode::Home => self.move_cursor(0, cx.area()),
                    KeyCode::End => self.move_cursor(usize::MAX, cx.area()),
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        let index = self.state.cursor;
                        self.pick(index, cx.area())
                    }
                    _ => Outcome::Ignored,
                }
            }
            InputEvent::Mouse(mouse) => {
                if !matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    return Outcome::Ignored;
                }
                let hit = self
                    .hit_areas
                    .iter()
                    .position(|rect| rect.contains(Position::new(mouse.column, mouse.row)));
                match hit {
                    Some(index) => self.pick(index, cx.area()),
                    None => Outcome::Ignored,
                }
            }
            _ => Outcome::Ignored,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn activate(&mut self, cx: &Context) -> bool {
        let index = self.state.cursor;
        self.pick(index, cx.area());
        true
    }
}
