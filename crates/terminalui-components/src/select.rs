//! Select: a dropdown trigger that opens a list of options.
use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Node, Outcome, View};

use super::chrome::{draw_box, Border, BorderSet, Chrome, Radius};
use super::icons::Icon;
use super::scroll::{render_scrollbar, Scroll, ScrollbarStyle};

/// Public state of the select: open and highlight.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SelectState {
    /// Whether the dropdown is open.
    pub open: bool,
    /// Index of the highlighted option while the popup is open.
    pub highlight: usize,
    /// First visible option index (scroll offset).
    pub offset: usize,
}

/// A select dropdown with composed option views.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Select {
    /// Composed options; each one is arbitrary views (usually text + icon).
    /// Serialized as `children` so every node exposes a uniform child key.
    #[serde(rename = "children")]
    pub options: Vec<Node>,
    /// Index of the selected option. `None` when nothing is selected yet.
    pub selected: Option<usize>,
    /// Public state: open and highlight.
    pub state: SelectState,
    /// Maximum options visible in the popup before it scrolls. Default 8.
    pub max_visible: u16,
    trigger_hit: Rect,
    option_hits: Vec<Rect>,
}

impl Select {
    /// Compose a select from arbitrary option views.
    pub fn new(options: Vec<Node>) -> Self {
        Self {
            options,
            selected: None,
            state: SelectState {
                open: false,
                highlight: 0,
                offset: 0,
            },
            max_visible: 8,
            trigger_hit: Rect::new(0, 0, 0, 0),
            option_hits: Vec::new(),
        }
    }

    /// Builder shorthand: pre-select the given option index.
    pub fn with_selected(mut self, selected: usize) -> Self {
        if let Some(index) = (selected < self.options.len()).then_some(selected) {
            self.selected = Some(index);
            self.state.highlight = index;
        }
        self
    }

    /// The selected option index, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Select an option by index. `None` clears the selection.
    pub fn set_selected(&mut self, selected: Option<usize>) {
        self.selected = selected.filter(|index| *index < self.options.len());
        self.state.highlight = self.selected.unwrap_or(0);
    }

    /// Replace the composed options entirely.
    pub fn set_options(&mut self, options: Vec<Node>) {
        self.options = options;
        self.selected = self.selected.filter(|index| *index < self.options.len());
        self.state.highlight = self.selected.unwrap_or(0);
        self.state.offset = 0;
    }

    /// Whether the dropdown is open.
    pub fn is_open(&self) -> bool {
        self.state.open
    }

    /// Toggle the dropdown; an empty select stays closed.
    pub fn toggle_open(&mut self) {
        if self.options.is_empty() {
            return;
        }
        self.state.open = !self.state.open;
        if self.state.open {
            self.state.highlight = self.selected.unwrap_or(0);
            self.clamp_popup();
        }
    }

    /// Open the dropdown; an empty select stays closed.
    pub fn open(&mut self) {
        if self.options.is_empty() {
            return;
        }
        self.state.open = true;
        self.state.highlight = self.selected.unwrap_or(0);
        self.clamp_popup();
    }

    /// Close the dropdown.
    pub fn close(&mut self) {
        self.state.open = false;
    }

    fn option_width(&self) -> u16 {
        self.options
            .iter()
            .filter_map(|node| node.view.measure())
            .map(|(width, _)| width)
            .max()
            .unwrap_or(8)
            .max(8)
    }

    fn popup_height(&self, border: bool) -> u16 {
        let visible = self.options.len().min(self.max_visible as usize) as u16;
        let vertical = u16::from(border) * 2;
        visible + vertical
    }

    fn chrome(&self, theme: &Theme, rules: &[&terminalui_core::Style]) -> Chrome {
        let mut chrome = Chrome::bordered(BorderSet::Plain, None);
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
                        _ => Some(Border {
                            set: match kind {
                                terminalui_core::BorderKind::Rounded => BorderSet::Rounded,
                                terminalui_core::BorderKind::Double => BorderSet::Double,
                                terminalui_core::BorderKind::Thick => BorderSet::Thick,
                                _ => BorderSet::Plain,
                            },
                            color: color.as_ref().map(|color| color.resolve(theme)),
                            radius: match radius {
                                terminalui_core::CornerRadius::None => Radius::None,
                                _ => Radius::Small,
                            },
                        }),
                    };
                }
                terminalui_core::Style::Radius(radius) => {
                    chrome.radius = match radius {
                        terminalui_core::CornerRadius::None => Radius::None,
                        _ => Radius::Small,
                    };
                }
                _ => {}
            }
        }
        chrome
    }

    fn popup_chrome(&self, theme: &Theme, rules: &[&terminalui_core::Style]) -> Chrome {
        let mut chrome = self.chrome(theme, rules);
        chrome.background = Some(
            rules
                .iter()
                .rev()
                .find_map(|rule| match rule {
                    terminalui_core::Style::OpenBackground(color) => Some(color.resolve(theme)),
                    _ => None,
                })
                .unwrap_or(theme.secondary),
        );
        chrome
    }

    fn clamp_popup(&mut self) {
        let max_offset = self.options.len().saturating_sub(self.max_visible as usize);
        let highlight = self.state.highlight;
        if highlight < self.state.offset {
            self.state.offset = highlight;
        } else if highlight >= self.state.offset + self.max_visible as usize {
            self.state.offset = highlight + 1 - self.max_visible as usize;
        }
        self.state.offset = self.state.offset.min(max_offset);
    }

    /// The rect the popup renders into, anchored to the trigger. `bounds`
    /// are the frame buffer dimensions: the popup may cover sibling views,
    /// but never leaves the screen.
    fn popup_rect(&self, bounds: Rect, border: bool) -> Rect {
        let width = self.option_width().max(self.trigger_hit.width).max(8);
        let height = self.popup_height(border);
        let trigger_bottom = self.trigger_hit.y.saturating_add(self.trigger_hit.height);
        let space_below = bounds.y + bounds.height.saturating_sub(trigger_bottom);
        let space_above = self.trigger_hit.y.saturating_sub(bounds.y);
        let y = if space_below >= height || space_below >= space_above {
            trigger_bottom.min(bounds.y + bounds.height.saturating_sub(height))
        } else {
            self.trigger_hit.y.saturating_sub(height).max(bounds.y)
        };
        let max_x = bounds.x + bounds.width.saturating_sub(width);
        let x = self.trigger_hit.x.min(max_x);
        Rect::new(x, y, width, height)
    }
}

terminalui_core::view_kind!(Select => "select");

impl View for Select {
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
        Some(format!("selected={selected}, open={}", self.state.open))
    }

    fn children(&self) -> &[Node] {
        &self.options
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.options
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let width = self.option_width().max(8) + 4;
        Some((width, 1))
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
        let disabled = cx.has_interaction(terminalui_core::InteractionState::Disabled);
        let highlight_bg = color(
            |rule| {
                if let terminalui_core::Style::HighlightBackground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.primary,
        );
        let highlight_fg = color(
            |rule| {
                if let terminalui_core::Style::HighlightForeground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.background,
        );
        let chevron_color = color(
            |rule| {
                if let terminalui_core::Style::Chevron(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.muted,
        );
        let chrome = self.chrome(theme, &rules);
        let trigger = Rect::new(area.x, area.y, area.width, 1);
        let inner = draw_box(buf, trigger, &chrome, theme);
        let open_background = rules.iter().rev().find_map(|rule| match rule {
            terminalui_core::Style::OpenBackground(color) => Some(color.resolve(theme)),
            _ => None,
        });
        let popup_chrome = self.popup_chrome(theme, &rules);
        let trigger_bg = if self.state.open {
            open_background.unwrap_or(theme.secondary)
        } else {
            chrome.background.unwrap_or(theme.background)
        };
        buf.set_style(inner, Style::default().bg(trigger_bg));
        let chevron = if self.state.open {
            Icon::ChevronUp.glyph()
        } else {
            Icon::ChevronDown.glyph()
        };
        let chevron_x = inner.x + inner.width.saturating_sub(1);
        buf.set_string(
            chevron_x,
            inner.y,
            chevron,
            Style::default().fg(if disabled { theme.muted } else { chevron_color }),
        );
        // Trigger content: the selected option, or nothing when unselected.
        let content = Rect::new(inner.x, inner.y, inner.width.saturating_sub(2).max(1), 1);
        let selected_view = self.selected.filter(|index| *index < self.options.len());
        if let Some(index) = selected_view {
            // Render the selected option's view in the trigger.
            if let Some(node) = self.options.get_mut(index) {
                node.render(content, buf, cx, theme);
            }
        }
        self.trigger_hit = trigger;

        if !self.state.open {
            self.option_hits.clear();
            return;
        }
        // Popup.
        let popup = self.popup_rect(buf.area, chrome.border.is_some());
        let popup_inner = draw_box(buf, popup, &popup_chrome, theme);
        let scroll = Scroll::new(popup_inner.height as usize, self.options.len());
        let max_offset = scroll.max_offset();
        self.state.offset = self.state.offset.min(max_offset);
        let scroll_offset = self.state.offset;
        self.option_hits.clear();
        let visible = popup_inner.height;
        for visible_index in 0..visible as usize {
            let option_index = scroll_offset + visible_index;
            if option_index >= self.options.len() {
                break;
            }
            let y = popup_inner.y + visible_index as u16;
            let row = Rect::new(popup_inner.x, y, popup_inner.width, 1);
            let highlighted = option_index == self.state.highlight;
            if highlighted {
                buf.set_style(row, Style::default().bg(highlight_bg).fg(highlight_fg));
            }
            if let Some(node) = self.options.get_mut(option_index) {
                node.render(row, buf, cx, theme);
            }
            self.option_hits.push(row);
        }
        // Scrollbar.
        let mut xscroll = Scroll::new(visible as usize, self.options.len());
        xscroll.offset = scroll_offset;
        render_scrollbar(
            buf,
            popup_inner,
            &ScrollbarStyle::from_styles(cx.styles(), theme),
            theme,
            &xscroll,
        );
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let _focused = cx.is_focused();
        if cx.has_interaction(terminalui_core::InteractionState::Disabled) {
            return Outcome::Ignored;
        }
        let max_highlight = self.options.len().saturating_sub(1);
        match event {
            InputEvent::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    return Outcome::Ignored;
                }
                if !cx.focused() {
                    return Outcome::Ignored;
                }
                match key.code {
                    KeyCode::Down => {
                        if self.state.open {
                            self.state.highlight = (self.state.highlight + 1).min(max_highlight);
                            self.clamp_popup();
                        } else {
                            self.open();
                        }
                        Outcome::Consumed
                    }
                    KeyCode::Up => {
                        if self.state.open {
                            self.state.highlight = self.state.highlight.saturating_sub(1);
                            self.clamp_popup();
                        }
                        Outcome::Consumed
                    }
                    KeyCode::Home if self.state.open => {
                        self.state.highlight = 0;
                        self.clamp_popup();
                        Outcome::Consumed
                    }
                    KeyCode::End if self.state.open => {
                        self.state.highlight = max_highlight;
                        self.clamp_popup();
                        Outcome::Consumed
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        if self.state.open {
                            self.selected = Some(self.state.highlight);
                            self.state.open = false;
                        } else {
                            self.open();
                        }
                        Outcome::Consumed
                    }
                    KeyCode::Esc if self.state.open => {
                        self.state.open = false;
                        Outcome::Consumed
                    }
                    _ => Outcome::Ignored,
                }
            }
            InputEvent::Mouse(mouse) => {
                let is_click = matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left));
                if !is_click {
                    return Outcome::Ignored;
                }
                let in_rect = |rect: Rect| rect.contains(Position::new(mouse.column, mouse.row));
                if in_rect(self.trigger_hit) {
                    self.toggle_open();
                    return Outcome::Consumed;
                }
                if self.state.open {
                    if let Some(index) = self
                        .option_hits
                        .iter()
                        .position(|rect| in_rect(*rect))
                        .map(|offset| self.state.offset + offset)
                    {
                        if index < self.options.len() {
                            self.selected = Some(index);
                            self.state.highlight = index;
                            self.state.open = false;
                            return Outcome::Consumed;
                        }
                    }
                    self.state.open = false;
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
        self.toggle_open();
        true
    }
}
