//! Generic scrollable region support: math, scrollbar state and rendering.
//!
//! Used by row lists, tables, multi-line inputs, the console-style chart and
//! anything else whose content does not fit its viewport. The style of the
//! scrollbar (visible/hidden, colors, glyphs, radius) is shared too.

mod rail;
pub use rail::ScrollRail;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style as RatatuiStyle};
use serde::{Deserialize, Serialize};

use super::chrome::Radius;
use super::presentation::RenderStyle;
use terminalui_core::styles::{CornerRadius, Style, StyleRenderStyle, Styles, Visibility};

/// Clamp `selected` to `total` and adjust `offset` so the selected row
/// stays visible in a viewport of `body` rows. Returns `(selected, offset)`.
pub fn clamp_view(selected: usize, offset: usize, body: usize, total: usize) -> (usize, usize) {
    if total == 0 {
        return (0, 0);
    }
    let selected = selected.min(total - 1);
    if body == 0 {
        return (selected, offset);
    }
    let offset = if selected < offset {
        selected
    } else if selected.saturating_sub(offset) >= body {
        selected.saturating_sub(body.saturating_sub(1))
    } else {
        offset
    }
    .min(total - 1);
    (selected, offset)
}

/// When to draw the scrollbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ScrollbarVisibility {
    /// Draw only when the content overflows the viewport.
    #[default]
    Auto,
    /// Always draw the scrollbar, even without overflow.
    Always,
    /// Never draw the scrollbar.
    Never,
}

/// Style of a vertical scrollbar drawn at the right edge of its area.
/// The glyph set comes from [`RenderStyle`]; nothing is drawn with a
/// hardcoded glyph.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScrollbarStyle {
    /// When the scrollbar is drawn.
    pub visible: ScrollbarVisibility,
    /// Presentation for the glyphs; defaults to [`RenderStyle::Native`].
    pub presentation: RenderStyle,
    /// Track (background) color. Defaults to `theme.muted`.
    pub track_color: Option<Color>,
    /// Thumb color. Defaults to `theme.foreground`.
    pub thumb_color: Option<Color>,
    /// `Small` draws rounded caps on a tall-enough thumb.
    pub radius: Radius,
}

impl ScrollbarStyle {
    pub(crate) fn from_styles(styles: &Styles, theme: &terminalui_core::theme::Theme) -> Self {
        let rules = styles.resolve(&[]);
        let mut result = Self::default();
        for rule in rules {
            match rule {
                Style::ScrollbarVisibility(visibility) => {
                    result.visible = match visibility {
                        Visibility::Always => ScrollbarVisibility::Always,
                        Visibility::Never => ScrollbarVisibility::Never,
                        Visibility::Auto => ScrollbarVisibility::Auto,
                    }
                }
                Style::RenderPresentation(presentation) => {
                    result.presentation = match presentation {
                        StyleRenderStyle::Native => RenderStyle::Native,
                        StyleRenderStyle::Halftone => RenderStyle::Halftone,
                        StyleRenderStyle::Braille => RenderStyle::Braille,
                        StyleRenderStyle::Ascii => RenderStyle::Ascii,
                        StyleRenderStyle::DenseAscii => RenderStyle::DenseAscii,
                        StyleRenderStyle::Numbers => RenderStyle::Numbers,
                        StyleRenderStyle::Binary => RenderStyle::Binary,
                        StyleRenderStyle::Letters => RenderStyle::Letters,
                        StyleRenderStyle::Blocks => RenderStyle::Blocks,
                        StyleRenderStyle::Squares => RenderStyle::Squares,
                        StyleRenderStyle::Lines => RenderStyle::Lines,
                        StyleRenderStyle::Dither => RenderStyle::Dither,
                    }
                }
                Style::TrackColor(color) => result.track_color = Some(color.resolve(theme)),
                Style::ThumbColor(color) => result.thumb_color = Some(color.resolve(theme)),
                Style::Radius(radius) => {
                    result.radius = match radius {
                        CornerRadius::None => Radius::None,
                        _ => Radius::Small,
                    }
                }
                _ => {}
            }
        }
        result
    }
}

impl Default for ScrollbarStyle {
    fn default() -> Self {
        Self {
            visible: ScrollbarVisibility::Auto,
            presentation: RenderStyle::Native,
            track_color: None,
            thumb_color: None,
            radius: Radius::None,
        }
    }
}

fn should_draw(style: &ScrollbarStyle, total: usize, viewport: usize) -> bool {
    match style.visible {
        ScrollbarVisibility::Always => true,
        ScrollbarVisibility::Never => false,
        ScrollbarVisibility::Auto => total > viewport,
    }
}

/// Page-offset scroll model shared by lists, tables and the console input.
///
/// `offset` is the index of the first visible row, `viewport` the visible
/// row count, `total` the total rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Scroll {
    /// Index of the first visible row.
    pub offset: usize,
    /// Number of visible rows.
    pub viewport: usize,
    /// Total number of rows.
    pub total: usize,
}

impl Scroll {
    /// Creates a scroll model at offset 0 with the given viewport and total.
    pub fn new(viewport: usize, total: usize) -> Self {
        Self {
            offset: 0,
            viewport,
            total,
        }
    }

    /// A view whose `viewport`/`total`/`offset` are in content units (e.g.
    /// candles), rendered onto a `track`-cell rail. The thumb size and
    /// position stay proportional to `window / total`.
    pub fn scaled(track: usize, offset: usize, window: usize, total: usize) -> Self {
        let track = track.min(usize::from(u16::MAX));
        if track == 0 || window == 0 {
            return Self::default();
        }
        let expanded = (total.max(window) as u128) * (track as u128) / (window as u128);
        let min_total = track.saturating_add(usize::from(total > window));
        let mut scroll = Self::new(
            track,
            usize::try_from(expanded)
                .unwrap_or(usize::MAX)
                .max(min_total),
        );
        let max = total.saturating_sub(window);
        scroll.offset = rail::ratio(scroll.max_offset(), offset.min(max), max);
        scroll
    }

    /// Project this logical window directly onto a physical track.
    #[must_use]
    pub fn rail(self, track_height: u16) -> ScrollRail {
        ScrollRail::new(self, track_height)
    }

    /// Builder shorthand: set the offset; clamps to the max offset afterwards.
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.clamp();
        self.offset = offset.min(self.max_offset());
        self
    }

    /// The largest legal offset: total minus viewport.
    pub fn max_offset(&self) -> usize {
        self.total.saturating_sub(self.viewport)
    }

    /// Clamp the offset to the valid range.
    pub fn clamp(&mut self) {
        if self.total == 0 {
            self.offset = 0;
            return;
        }
        self.offset = self.offset.min(self.max_offset());
    }

    /// Thumb height and offset in cells, for drawing the scrollbar.
    pub fn thumb(&self) -> (u16, u16) {
        self.rail(u16::try_from(self.viewport).unwrap_or(u16::MAX))
            .thumb()
    }
}

/// Draw the scrollbar for `scroll` at the right edge of `area` (one cell).
/// Does nothing when the style says to hide it.
pub fn render_scrollbar(
    buf: &mut Buffer,
    area: Rect,
    style: &ScrollbarStyle,
    theme: &terminalui_core::theme::Theme,
    scroll: &Scroll,
) {
    let track = style.track_color.unwrap_or(theme.muted);
    let thumb = style.thumb_color.unwrap_or(theme.accent);
    if !should_draw(style, scroll.total, scroll.viewport) || area.is_empty() {
        return;
    }
    let x = area.right().saturating_sub(1);
    let visible = area.intersection(buf.area);
    if visible.is_empty() || x < visible.x || x >= visible.right() {
        return;
    }
    let glyphs = style.presentation.scrollbar();
    for y in visible.y..visible.bottom() {
        buf.set_string(x, y, glyphs.track, RatatuiStyle::default().fg(track));
    }
    let (top, size) = scroll.rail(area.height).thumb();
    for offset in 0..size {
        let glyph = match style.radius {
            Radius::Small if size >= 3 && offset == 0 => glyphs.cap_top,
            Radius::Small if size >= 3 && offset == size - 1 => glyphs.cap_bottom,
            _ => glyphs.thumb,
        };
        let Some(y) = area.y.checked_add(top).and_then(|y| y.checked_add(offset)) else {
            break;
        };
        if y < visible.y || y >= visible.bottom() {
            continue;
        }
        buf.set_string(x, y, glyph, RatatuiStyle::default().fg(thumb));
    }
}
