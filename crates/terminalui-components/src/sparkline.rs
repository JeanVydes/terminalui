//! A one-row inline chart. No axes, no labels: just the shape of a series,
//! drawn with block glyphs in a single cell row.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style as CellStyle;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, Style, View};

use super::presentation::RenderStyle;

const BLOCKS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
const ASCII_RAMP: [&str; 8] = [".", ":", "-", "=", "+", "*", "#", "@"];

/// A tiny inline chart for table cells, stats and captions. The host feeds
/// values in order; the last `width` of them are drawn.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sparkline {
    /// `Native` draws block glyphs; `Ascii` draws an ASCII ramp.
    pub presentation: RenderStyle,
    series: Vec<f64>,
}

impl Sparkline {
    /// Creates a sparkline with the given series; non-finite values are dropped.
    pub fn new(series: Vec<f64>) -> Self {
        Self {
            presentation: RenderStyle::Native,
            series: series
                .into_iter()
                .filter(|value| value.is_finite())
                .collect(),
        }
    }

    /// Builder shorthand: pick the glyph ramp.
    pub fn with_presentation(mut self, presentation: RenderStyle) -> Self {
        self.presentation = presentation;
        self
    }

    /// Number of samples currently held.
    pub fn len(&self) -> usize {
        self.series.len()
    }

    /// `true` when there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    fn glyph(presentation: RenderStyle, value: f64, low: f64, range: f64) -> &'static str {
        let ramp = match presentation {
            RenderStyle::Ascii | RenderStyle::DenseAscii => &ASCII_RAMP,
            _ => &BLOCKS,
        };
        let index = ((value - low) / range * (BLOCKS.len() - 1) as f64)
            .round()
            .clamp(0.0, (BLOCKS.len() - 1) as f64) as usize;
        ramp[index]
    }
}

impl Default for Sparkline {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

terminalui_core::view_kind!(Sparkline => "sparkline");
terminalui_core::impl_style_capabilities!(Sparkline: Surface, Text);

impl View for Sparkline {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        Some(format!("points={}", self.series.len()))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        Some((self.series.len().min(u16::MAX as usize) as u16, 1))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        if area.width == 0 || area.height == 0 || self.series.is_empty() {
            return;
        }
        let color = cx
            .resolved_styles()
            .iter()
            .rev()
            .find_map(|style| match style {
                Style::Line(color) => Some(color.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.accent);
        let start = self.series.len().saturating_sub(area.width as usize);
        let visible = &self.series[start..];
        let low = visible.iter().copied().fold(f64::INFINITY, f64::min);
        let high = visible.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let range = (high - low).abs().max(f64::EPSILON);
        let y = area.y;
        for (column, value) in visible.iter().enumerate() {
            buf.set_string(
                area.x + column as u16,
                y,
                Self::glyph(self.presentation, *value, low, range),
                CellStyle::default().fg(color),
            );
        }
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
