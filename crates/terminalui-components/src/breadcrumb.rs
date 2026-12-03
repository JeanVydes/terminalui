//! Breadcrumb: the trail from root to current inside the current area.
use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, StyleGlyph, View};

use super::icons::Icon;

fn style_glyph(glyph: StyleGlyph) -> &'static str {
    match glyph {
        StyleGlyph::Space => " ",
        StyleGlyph::Dot => "·",
        StyleGlyph::Bullet => "•",
        StyleGlyph::Bar => "|",
        StyleGlyph::VerticalBar => "│",
        StyleGlyph::Slash => "/",
        StyleGlyph::Backslash => "\\",
        StyleGlyph::Arrow => "→",
        StyleGlyph::Chevron => "›",
        StyleGlyph::Check => "✓",
        StyleGlyph::Cross => "×",
        StyleGlyph::Block => "█",
    }
}

/// Public state of the breadcrumb: highlighted segment.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BreadcrumbState {
    /// Index into the composed segments used by keyboard navigation.
    pub highlight: usize,
}

/// A navigation path rendered as a row of composed segments separated by a
/// glyph. Segments are arbitrary views (usually [`terminalui_core::Text`]).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Breadcrumb {
    /// Public state: highlighted segment.
    pub state: BreadcrumbState,
    children: Vec<terminalui_core::Node>,
    hit_areas: Vec<Rect>,
}

impl Breadcrumb {
    /// Convenience constructor: every segment is a [`terminalui_core::Text`] view.
    pub fn with_segments(segments: Vec<impl Into<String>>) -> Self {
        use terminalui_core::{node, Text};
        let children = segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| node(format!("segment-{index}"), Text::new(segment)))
            .collect();
        Self::new(children)
    }

    /// Rebuild every segment as a [`terminalui_core::Text`] view.
    pub fn set_segments(&mut self, segments: Vec<impl Into<String>>) {
        use terminalui_core::{node, Text};
        self.children = segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| node(format!("segment-{index}"), Text::new(segment)))
            .collect();
        self.state.highlight = self.children.len().saturating_sub(1);
    }
}
impl Breadcrumb {
    /// Compose a breadcrumb from arbitrary views, one per segment.
    pub fn new(children: Vec<terminalui_core::Node>) -> Self {
        let highlight = children.len().saturating_sub(1);
        Self {
            state: BreadcrumbState { highlight },
            children,
            hit_areas: Vec::new(),
        }
    }

    /// The segment the keyboard highlight is on.
    pub fn highlight(&self) -> usize {
        self.state.highlight
    }

    fn hit_test(&self, column: u16, row: u16) -> Option<usize> {
        let position = Position::new(column, row);
        self.hit_areas
            .iter()
            .position(|rect| rect.contains(position))
    }
}

terminalui_core::view_kind!(Breadcrumb => "breadcrumb");
terminalui_core::impl_style_capabilities!(Breadcrumb: Surface, Text);

impl View for Breadcrumb {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("highlight={}", self.state.highlight))
    }

    fn children(&self) -> &[terminalui_core::Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [terminalui_core::Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let focused = cx.is_focused();
        let _focused = focused;
        self.hit_areas.clear();
        if self.children.is_empty() {
            return;
        }
        let y = area.y + area.height.saturating_sub(1) / 2;
        let last = self.children.len() - 1;
        let rules = cx.resolved_styles();
        let foreground = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Foreground(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.foreground);
        let accent = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Accent(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.accent);
        let muted = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Muted(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.muted);
        let bold_current = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::BoldCurrent(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(true);
        let separator = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Separator(glyph) => {
                    Some(format!(" {} ", style_glyph(*glyph)))
                }
                _ => None,
            })
            .unwrap_or_else(|| format!(" {} ", Icon::ChevronRight.glyph()));
        let right = area.x + area.width;
        let mut x = area.x;
        for (index, child) in self.children.iter_mut().enumerate() {
            if x >= right {
                break;
            }
            let remaining = right - x;
            let width = child
                .view
                .measure()
                .map(|(width, _)| width.min(remaining))
                .unwrap_or(remaining)
                .max(1);
            let is_current = index == last;
            let highlight = cx.focused() && index == self.state.highlight;
            let mut style = Style::default().fg(if is_current { foreground } else { accent });
            if is_current && bold_current {
                style = style.add_modifier(Modifier::BOLD);
            }
            if highlight && !is_current {
                style = style.add_modifier(Modifier::UNDERLINED);
            }
            buf.set_style(Rect::new(x, y, width, 1), style);
            let cell = Rect::new(x, y, width, 1);
            child.render(cell, buf, cx, theme);
            self.hit_areas.push(cell);
            x = x.saturating_add(width);
            if !is_current {
                let sep: String = separator
                    .chars()
                    .take((right.saturating_sub(x)) as usize)
                    .collect();
                buf.set_string(x, y, &sep, Style::default().fg(muted));
                x = x.saturating_add(sep.chars().count() as u16);
            }
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let focused = cx.is_focused();
        let _focused = focused;
        if self.children.is_empty() {
            return Outcome::Ignored;
        }
        match event {
            InputEvent::Key(key) => {
                if !focused || key.kind != KeyEventKind::Press {
                    return Outcome::Ignored;
                }
                match key.code {
                    KeyCode::Left => {
                        self.state.highlight = self.state.highlight.saturating_sub(1);
                        Outcome::Consumed
                    }
                    KeyCode::Right => {
                        self.state.highlight =
                            (self.state.highlight + 1).min(self.children.len() - 1);
                        Outcome::Consumed
                    }
                    KeyCode::Home => {
                        self.state.highlight = 0;
                        Outcome::Consumed
                    }
                    KeyCode::End => {
                        self.state.highlight = self.children.len() - 1;
                        Outcome::Consumed
                    }
                    KeyCode::Enter => Outcome::Consumed,
                    _ => Outcome::Ignored,
                }
            }
            InputEvent::Mouse(mouse) => {
                let is_click = matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left));
                if !is_click {
                    return Outcome::Ignored;
                }
                match self.hit_test(mouse.column, mouse.row) {
                    Some(index) => {
                        self.state.highlight = index;
                        Outcome::Consumed
                    }
                    None => Outcome::Ignored,
                }
            }
            _ => Outcome::Ignored,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn activate(&mut self, _cx: &Context) -> bool {
        true
    }
}
