//! ResizableGrid: a two-pane grid with keyboard-resizable dividers.
use super::presentation::RenderStyle;
use crossterm::event::{KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use terminalui_core::input::InputEvent;
use terminalui_core::outline::quoted;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, View};

const DEFAULT_MIN_SIZE: u16 = 3;

/// Axis along which the panes are laid out.
///
/// `Row` places panes side by side with vertical dividers (`│`).
/// `Column` stacks panes with horizontal dividers (`─`).
/// Nesting two grids gives a two-dimensional resizable grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum GridAxis {
    /// Panes side by side with vertical dividers (`│`).
    Row,
    /// Panes stacked with horizontal dividers (`─`).
    Column,
}

/// Public state of the grid: area, the active divider.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GridState {
    /// Divider the keyboard resizes. Zero-based, at most `panes - 2`.
    pub divider: usize,
    /// Divider being dragged with the mouse, if any.
    pub dragging: Option<usize>,
}

/// A resizable layout grid: panes separated by draggable dividers.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResizableGrid {
    /// Axis along which the panes are laid out.
    pub axis: GridAxis,
    /// Relative weights of each pane.
    pub weights: Vec<u16>,
    /// Minimum size (cells) of each pane.
    pub min_sizes: Vec<u16>,
    /// Public state: area, the dividers.
    pub state: GridState,
    /// Anchor of the active mouse drag.
    drag_anchor: u16,
    /// One composed view per pane, laid out in order. Children beyond
    /// `weights.len()` are not rendered.
    children: Vec<terminalui_core::Node>,
}

impl ResizableGrid {
    fn with_axis(axis: GridAxis, weights: Vec<u16>) -> Self {
        let weights = if weights.is_empty() {
            vec![1, 1]
        } else {
            weights
        };
        let panes = weights.len();
        Self {
            axis,
            weights,
            min_sizes: vec![DEFAULT_MIN_SIZE; panes],
            state: GridState {
                divider: 0,
                dragging: None,
            },
            drag_anchor: 0,
            children: Vec::new(),
        }
    }

    /// Panes laid out horizontally (side by side).
    pub fn row(weights: Vec<u16>) -> Self {
        Self::with_axis(GridAxis::Row, weights)
    }

    /// Panes laid out vertically (stacked).
    pub fn column(weights: Vec<u16>) -> Self {
        Self::with_axis(GridAxis::Column, weights)
    }

    /// Compose the pane contents, one child per pane in declaration order.
    pub fn panes(mut self, children: Vec<terminalui_core::Node>) -> Self {
        self.children = children;
        self
    }

    /// Builder shorthand: set a minimum pane size per pane; missing entries fall back to the default.
    pub fn with_min_sizes(mut self, min_sizes: Vec<u16>) -> Self {
        self.min_sizes = min_sizes
            .into_iter()
            .take(self.weights.len())
            .chain(std::iter::repeat(DEFAULT_MIN_SIZE))
            .take(self.weights.len())
            .collect();
        self
    }

    /// Current pane lengths (in cells) derived from the weights and the
    /// current area. Defaults to the zero-sized area before the first render.
    pub fn pane_lengths(&self, area: Rect) -> Vec<u16> {
        self.pane_lengths_for(self.axis_length(area))
    }

    /// Resize the divider at `index` by `delta` cells. Positive `delta`
    /// grows the left/top pane at the expense of the next one. Returns
    /// false when the index is out of range or the minimums forbid movement.
    /// This is the same operation the keyboard and the mouse wheel perform.
    pub fn resize_divider(&mut self, index: usize, delta: i32, area: Rect) -> bool {
        self.resize_divider_at(index, delta, area)
    }

    /// Set the left/top pane of divider `index` to exactly `size` cells.
    /// Clamped to the per-pane minimums.
    pub fn set_divider_size(&mut self, index: usize, size: u16, area: Rect) -> bool {
        let axis_len = self.axis_length(area);
        if axis_len == 0 || index >= self.divider_count() {
            return false;
        }
        let current = self.pane_lengths_for(axis_len);
        let current_size = current.get(index).copied().unwrap_or(0);
        self.resize_divider_at(index, size as i32 - current_size as i32, area)
    }

    /// Replace the pane weights and rescale the layout. Sizes stay clamped
    /// to the configured per-pane minimums.
    pub fn set_weights(&mut self, weights: Vec<u16>) {
        let weights = if weights.is_empty() {
            vec![1, 1]
        } else {
            weights
        };
        let panes = weights.len();
        self.weights = weights;
        let previous = std::mem::take(&mut self.min_sizes);
        self.min_sizes = previous
            .into_iter()
            .take(panes)
            .chain(std::iter::repeat(DEFAULT_MIN_SIZE))
            .take(panes)
            .collect();
        self.state.divider = self.state.divider.min(panes.saturating_sub(2));
        self.state.dragging = None;
    }

    /// Computes the rectangle of each pane for a given area.
    ///
    /// Children should render into these rects; the grid only draws the
    /// dividers between them.
    pub fn pane_areas(&self, area: Rect) -> Vec<Rect> {
        let lengths = self.pane_lengths_for(self.axis_length(area));
        let mut rects = Vec::with_capacity(lengths.len());
        match self.axis {
            GridAxis::Row => {
                let mut x = area.x;
                for length in lengths {
                    rects.push(Rect::new(x, area.y, length, area.height));
                    x += length + 1;
                }
            }
            GridAxis::Column => {
                let mut y = area.y;
                for length in lengths {
                    rects.push(Rect::new(area.x, y, area.width, length));
                    y += length + 1;
                }
            }
        }
        rects
    }

    /// Absolute position (column for `Row`, row for `Column`) of each divider.
    pub fn divider_positions(&self, area: Rect) -> Vec<u16> {
        let mut positions = Vec::with_capacity(self.weights.len().saturating_sub(1));
        match self.axis {
            GridAxis::Row => {
                let mut x = area.x;
                let lengths = self.pane_lengths_for(area.width);
                for (index, length) in lengths.iter().enumerate() {
                    if index + 1 < lengths.len() {
                        positions.push(x + length);
                    }
                    x += length + 1;
                }
            }
            GridAxis::Column => {
                let mut y = area.y;
                let lengths = self.pane_lengths_for(area.height);
                for (index, length) in lengths.iter().enumerate() {
                    if index + 1 < lengths.len() {
                        positions.push(y + length);
                    }
                    y += length + 1;
                }
            }
        }
        positions
    }

    fn axis_length(&self, area: Rect) -> u16 {
        match self.axis {
            GridAxis::Row => area.width,
            GridAxis::Column => area.height,
        }
    }

    fn axis_position(&self, event_column: u16, event_row: u16) -> u16 {
        match self.axis {
            GridAxis::Row => event_column,
            GridAxis::Column => event_row,
        }
    }

    fn divider_count(&self) -> usize {
        self.weights.len().saturating_sub(1)
    }

    /// Current length of each pane, derived from weights and `axis_len`.
    fn pane_lengths_for(&self, axis_len: u16) -> Vec<u16> {
        allocate(
            axis_len,
            &self.weights,
            &self.min_sizes,
            self.divider_count() as u16,
        )
    }

    /// Moves the boundary of `divider` by `delta` cells (positive grows the
    /// left/top pane at the expense of the next one). Returns true if moved.
    fn resize_divider_at(&mut self, divider: usize, delta: i32, area: Rect) -> bool {
        let axis_len = self.axis_length(area);
        if axis_len == 0 || divider >= self.divider_count() {
            return false;
        }
        let mut sizes = self.pane_lengths_for(axis_len);
        let next = divider + 1;
        let min_left = self.min_sizes[divider] as i32;
        let min_right = self.min_sizes[next] as i32;
        let left = sizes[divider] as i32;
        let right = sizes[next] as i32;
        let delta = delta.clamp(-(left - min_left), right - min_right);
        if delta == 0 {
            return false;
        }
        sizes[divider] = (left + delta) as u16;
        sizes[next] = (right - delta) as u16;
        // Sum is unchanged, so storing sizes as weights makes the next layout
        // reproduce exactly these sizes.
        self.weights = sizes;
        true
    }

    fn hit_divider(&self, pos: u16, area: Rect) -> Option<usize> {
        self.divider_positions(area)
            .iter()
            .enumerate()
            .find(|(_, position)| pos.abs_diff(**position) <= 1)
            .map(|(index, _)| index)
    }
}

/// Distributes `axis_len - dividers` cells proportionally to weights, then
/// enforces per-pane minimums by stealing from the largest donors.
fn allocate(axis_len: u16, weights: &[u16], min_sizes: &[u16], dividers: u16) -> Vec<u16> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    let total_min: u16 = min_sizes.iter().take(n).sum();
    let avail = axis_len.saturating_sub(dividers);
    if total_min > avail {
        // Not enough room for minimums: spread evenly.
        let base = avail / n as u16;
        let mut sizes = vec![base; n];
        for size in sizes.iter_mut().take((avail % n as u16) as usize) {
            *size += 1;
        }
        return sizes;
    }
    let weight_sum: u32 = weights.iter().map(|weight| *weight as u32).sum();
    let avail_u32 = avail as u32;
    let mut sizes: Vec<u16> = weights
        .iter()
        .map(|weight| ((avail_u32 * *weight as u32) / weight_sum) as u16)
        .collect();
    let assigned: u32 = sizes.iter().map(|size| *size as u32).sum();
    let mut remainder = avail_u32 - assigned;
    let mut index = 0usize;
    while remainder > 0 {
        sizes[index % n] += 1;
        remainder -= 1;
        index += 1;
    }
    // Enforce minimums by stealing from the largest donors.
    while let Some(deficit) = (0..n).find(|&index| sizes[index] < min_sizes[index]) {
        let need = min_sizes[deficit] - sizes[deficit];
        let Some(donor) = (0..n)
            .filter(|&index| index != deficit)
            .max_by_key(|&index| sizes[index].saturating_sub(min_sizes[index]))
        else {
            break;
        };
        let take = need.min(sizes[donor].saturating_sub(min_sizes[donor]));
        if take == 0 {
            sizes[deficit] = min_sizes[deficit];
            break;
        }
        sizes[donor] -= take;
        sizes[deficit] += take;
    }
    sizes
}

terminalui_core::view_kind!(ResizableGrid => "grid");
terminalui_core::impl_style_capabilities!(ResizableGrid: Surface, Border);

impl View for ResizableGrid {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any_ref(&self) -> &dyn std::any::Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!(
            "axis={}, panes={}, focused_divider={}",
            quoted(&format!("{:?}", self.axis)),
            self.weights.len(),
            self.state.divider
        ))
    }

    fn children(&self) -> &[terminalui_core::Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [terminalui_core::Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let _focused = cx.is_focused();
        let positions = self.divider_positions(area);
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
        let divider_color = color(
            |rule| {
                if let terminalui_core::Style::Divider(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.border,
        );
        let active_color = color(
            |rule| {
                if let terminalui_core::Style::ActiveColor(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.ring,
        );
        let presentation = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::RenderPresentation(value) => Some(match value {
                    terminalui_core::StyleRenderStyle::Native => RenderStyle::Native,
                    terminalui_core::StyleRenderStyle::Halftone => RenderStyle::Halftone,
                    terminalui_core::StyleRenderStyle::Braille => RenderStyle::Braille,
                    terminalui_core::StyleRenderStyle::Ascii => RenderStyle::Ascii,
                    terminalui_core::StyleRenderStyle::DenseAscii => RenderStyle::DenseAscii,
                    terminalui_core::StyleRenderStyle::Numbers => RenderStyle::Numbers,
                    terminalui_core::StyleRenderStyle::Binary => RenderStyle::Binary,
                    terminalui_core::StyleRenderStyle::Letters => RenderStyle::Letters,
                    terminalui_core::StyleRenderStyle::Blocks => RenderStyle::Blocks,
                    terminalui_core::StyleRenderStyle::Squares => RenderStyle::Squares,
                    terminalui_core::StyleRenderStyle::Lines => RenderStyle::Lines,
                    terminalui_core::StyleRenderStyle::Dither => RenderStyle::Dither,
                }),
                _ => None,
            })
            .unwrap_or_default();
        let (hairline_h, hairline_v) = presentation.hairline();
        let glyph = |kind: fn(&terminalui_core::Style) -> Option<terminalui_core::StyleGlyph>,
                     fallback: &str| {
            rules
                .iter()
                .rev()
                .find_map(|rule| kind(rule))
                .map(|glyph| match glyph {
                    terminalui_core::StyleGlyph::Space => " ",
                    terminalui_core::StyleGlyph::Dot => "·",
                    terminalui_core::StyleGlyph::Bullet => "•",
                    terminalui_core::StyleGlyph::Bar => "─",
                    terminalui_core::StyleGlyph::VerticalBar => "│",
                    terminalui_core::StyleGlyph::Slash => "/",
                    terminalui_core::StyleGlyph::Backslash => "\\",
                    terminalui_core::StyleGlyph::Arrow => "→",
                    terminalui_core::StyleGlyph::Chevron => "›",
                    terminalui_core::StyleGlyph::Check => "✓",
                    terminalui_core::StyleGlyph::Cross => "×",
                    terminalui_core::StyleGlyph::Block => "█",
                })
                .unwrap_or(fallback)
                .to_string()
        };
        let row_char = glyph(
            |rule| {
                if let terminalui_core::Style::RowGlyph(glyph) = rule {
                    Some(*glyph)
                } else {
                    None
                }
            },
            hairline_v,
        );
        let column_char = glyph(
            |rule| {
                if let terminalui_core::Style::ColumnGlyph(glyph) = rule {
                    Some(*glyph)
                } else {
                    None
                }
            },
            hairline_h,
        );
        for (index, position) in positions.iter().enumerate() {
            let active =
                self.state.dragging == Some(index) || (cx.focused() && self.state.divider == index);
            let style = if active {
                Style::default().fg(active_color)
            } else {
                Style::default().fg(divider_color)
            };
            match self.axis {
                GridAxis::Row => {
                    let divider = Rect::new(*position, area.y, 1, area.height);
                    buf.set_style(divider, style);
                    for y in area.y..area.y + area.height {
                        buf.set_string(*position, y, &row_char, style);
                    }
                }
                GridAxis::Column => {
                    let divider = Rect::new(area.x, *position, area.width, 1);
                    buf.set_style(divider, style);
                    let line = column_char
                        .chars()
                        .cycle()
                        .take(area.width as usize)
                        .collect::<String>();
                    buf.set_string(area.x, *position, line, style);
                }
            }
        }
        let panes = self.pane_areas(area);
        for (index, child) in self.children.iter_mut().enumerate() {
            let Some(pane) = panes.get(index).copied() else {
                break;
            };
            child.render(pane, buf, cx, theme);
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let focused = cx.is_focused();
        let _focused = focused;
        // Direct manipulation never needs the keyboard focus: wheel over a
        // divider resizes it, and press/drag/release captures the mouse.
        if let InputEvent::Mouse(mouse) = event {
            match mouse.kind {
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                    let position = self.axis_position(mouse.column, mouse.row);
                    let Some(divider) = self.hit_divider(position, cx.area()) else {
                        return Outcome::Ignored;
                    };
                    let delta = if matches!(mouse.kind, MouseEventKind::ScrollUp) {
                        2
                    } else {
                        -2
                    };
                    return match self.resize_divider(divider, delta, cx.area()) {
                        true => Outcome::Consumed,
                        false => Outcome::Ignored,
                    };
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    let position = self.axis_position(mouse.column, mouse.row);
                    if let Some(index) = self.hit_divider(position, cx.area()) {
                        self.state.divider = index;
                        self.state.dragging = Some(index);
                        self.drag_anchor = position;
                    }
                    return Outcome::Ignored;
                }
                MouseEventKind::Drag(MouseButton::Left) => {
                    let Some(index) = self.state.dragging else {
                        return Outcome::Ignored;
                    };
                    let position = self.axis_position(mouse.column, mouse.row);
                    let delta = position as i32 - self.drag_anchor as i32;
                    if delta == 0 {
                        return Outcome::Ignored;
                    }
                    return match self.resize_divider(index, delta, cx.area()) {
                        true => {
                            self.drag_anchor = position;
                            Outcome::Consumed
                        }
                        false => Outcome::Ignored,
                    };
                }
                MouseEventKind::Up(MouseButton::Left) => {
                    self.state.dragging = None;
                    return Outcome::Ignored;
                }
                _ => {}
            }
        }
        if !focused {
            return Outcome::Ignored;
        }
        match event {
            InputEvent::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    return Outcome::Ignored;
                }
                let last_divider = self.divider_count();
                match key.code {
                    KeyCode::Left if self.axis == GridAxis::Row => {
                        if self.resize_divider_at(self.state.divider, -1, cx.area()) {
                            Outcome::Consumed
                        } else {
                            Outcome::Ignored
                        }
                    }
                    KeyCode::Right if self.axis == GridAxis::Row => {
                        if self.resize_divider_at(self.state.divider, 1, cx.area()) {
                            Outcome::Consumed
                        } else {
                            Outcome::Ignored
                        }
                    }
                    KeyCode::Up if self.axis == GridAxis::Column => {
                        if self.resize_divider_at(self.state.divider, -1, cx.area()) {
                            Outcome::Consumed
                        } else {
                            Outcome::Ignored
                        }
                    }
                    KeyCode::Down if self.axis == GridAxis::Column => {
                        if self.resize_divider_at(self.state.divider, 1, cx.area()) {
                            Outcome::Consumed
                        } else {
                            Outcome::Ignored
                        }
                    }
                    KeyCode::Char('[') => {
                        self.state.divider = self.state.divider.saturating_sub(1);
                        Outcome::Ignored
                    }
                    KeyCode::Char(']') => {
                        if last_divider > 0 {
                            self.state.divider = (self.state.divider + 1).min(last_divider - 1);
                        }
                        Outcome::Ignored
                    }
                    _ => Outcome::Ignored,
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
