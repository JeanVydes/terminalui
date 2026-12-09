//! Progress: a horizontal value meter with configurable presentations and smooth animation.
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Context, Node, Outcome, Text, View};

use super::layout::{row, Align};
use super::presentation::{RenderStyle, StyleTuning};

/// Public state of the bar: area, eased value and elapsed time.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressState {
    /// Eased value in 0.0..=1.0 for smooth rendering.
    pub value: f64,
    /// Milliseconds elapsed since the bar was created.
    pub elapsed: Duration,
}

/// A progress bar: determinate fill or an indeterminate sweeping band.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    /// Target value in 0.0..=1.0. The bar animates toward this smoothly.
    pub value: f64,
    /// Indeterminate mode: a sweeping band instead of a fill.
    pub indeterminate: bool,
    /// Which glyph set draws the track. Defaults to [`RenderStyle::Native`].
    pub presentation: RenderStyle,
    /// Shading knobs for non-`Native` presentations. Defaults to a 4-level
    /// halftone ramp at neutral contrast.
    pub tuning: StyleTuning,
    /// Public state: area, eased value and elapsed time.
    pub state: ProgressState,
    children: Vec<Node>,
}

impl Progress {
    /// Convenience constructor: the label is a single [`Text`] view.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.children = vec![node("label", Text::new(label))];
        self
    }
}
impl Progress {
    /// A determinate progress bar. `value` is in 0.0..=1.0.
    pub fn new(value: f64) -> Self {
        Self::bar(value, false)
    }

    /// An indeterminate (sweeping) progress bar.
    pub fn indeterminate_bar() -> Self {
        Self::bar(0.0, true)
    }

    fn bar(value: f64, indeterminate: bool) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            indeterminate,
            presentation: RenderStyle::Native,
            tuning: StyleTuning::default(),
            state: ProgressState {
                value: value.clamp(0.0, 1.0),
                elapsed: Duration::ZERO,
            },
            children: Vec::new(),
        }
    }

    /// Builder shorthand: set the target value; clamped to `0.0..=1.0`.
    pub fn with_value(mut self, value: f64) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    /// Compose a progress bar with an arbitrary view rendered before the bar.
    pub fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    /// Builder shorthand: pick the glyph set that draws the track.
    pub fn with_presentation(mut self, presentation: RenderStyle) -> Self {
        self.presentation = presentation;
        self
    }

    /// Builder shorthand: set the shading knobs for non-`Native` presentations.
    pub fn with_tuning(mut self, tuning: StyleTuning) -> Self {
        self.tuning = tuning;
        self
    }

    fn sweep_window(&self, width: u16, interval_ms: u64) -> (u16, u16) {
        let interval = interval_ms as u128;
        let phase = (self.state.elapsed.as_millis() / interval.max(1)) % (width as u128 + 8);
        let center = u16::try_from(phase).unwrap_or(u16::MAX);
        let half = (width / 6).max(1);
        let start = center.saturating_sub(half);
        let end = center.saturating_add(half).min(width);
        if start >= end {
            (0, 0)
        } else {
            (start, end)
        }
    }

    fn interval_ms(rules: &[&terminalui_core::Style]) -> u64 {
        rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::IntervalMilliseconds(value) => Some((*value).max(1) as u64),
                _ => None,
            })
            .unwrap_or(60)
    }
    fn appearance(&self, value: f64, width: u16) -> (u16, Option<&'static str>) {
        let slots = value * f64::from(width);
        if self.presentation == RenderStyle::Native {
            return (slots.round() as u16, None);
        }
        let full = slots.floor() as u16;
        let fraction = slots.fract() as f32;
        if fraction <= 0.0 {
            return (full, None);
        }
        let edge = self.presentation.shade(fraction, &self.tuning);
        if edge == self.presentation.shade(1.0, &self.tuning) {
            (full.saturating_add(1), None)
        } else {
            (full, Some(edge))
        }
    }

    fn children_width(&self) -> u16 {
        let measured: u16 = self
            .children
            .iter()
            .filter_map(|child| child.view.measure().map(|(width, _)| width))
            .fold(0u16, u16::saturating_add);
        if self.children.is_empty() {
            0
        } else {
            measured.saturating_add(2)
        }
    }
}

terminalui_core::view_kind!(Progress => "progress");
terminalui_core::impl_style_capabilities!(Progress: Surface, Text);

impl View for Progress {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        if self.indeterminate {
            Some("indeterminate=true".to_string())
        } else {
            Some(format!("value={}", self.value))
        }
    }

    fn children(&self) -> &[Node] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let rules = cx.resolved_styles();
        let fill = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Fill(value) => Some(value.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.primary);
        let track = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Track(value) => Some(value.resolve(theme)),
                _ => None,
            })
            .unwrap_or(theme.muted);
        let interval_ms = Self::interval_ms(&rules);
        let full = self.presentation.filled();
        let empty = self.presentation.empty();
        let shaded = self.presentation != RenderStyle::Native;
        let tuning = self.tuning;
        let y = area.y;

        let label_width = self.children_width().min(area.width);
        if !self.children.is_empty() {
            let label_area = Rect::new(area.x, y, label_width.saturating_sub(2), 1);
            row(
                &mut self.children,
                label_area,
                Align::Left,
                1,
                buf,
                cx,
                theme,
            );
        }

        let bar_x = area.x + label_width;
        let bar_width = area.width.saturating_sub(label_width);
        if bar_width == 0 {
            return;
        }
        let filled = (self.state.value * bar_width as f64).round() as u16;
        let (start, end) = self.sweep_window(bar_width, interval_ms);
        for offset in 0..bar_width {
            let x = bar_x + offset;
            let is_filled = if self.indeterminate {
                offset >= start && offset < end
            } else {
                offset < filled
            };
            if shaded {
                let frac = if self.indeterminate {
                    if is_filled {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    (self.state.value * bar_width as f64) - offset as f64
                }
                .clamp(0.0, 1.0) as f32;
                if frac <= 0.0 {
                    buf.set_string(x, y, empty, Style::default().fg(track));
                } else {
                    let glyph = self.presentation.shade(frac, &tuning);
                    buf.set_string(x, y, glyph, Style::default().fg(fill));
                }
            } else {
                let style = if is_filled {
                    Style::default().fg(fill).bg(fill)
                } else {
                    Style::default().fg(track).bg(track)
                };
                buf.set_string(x, y, if is_filled { full } else { empty }, style);
            }
        }
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }

    fn tick(&mut self, delta: Duration, cx: &mut Context) {
        let width = cx.area().width.saturating_sub(self.children_width());
        let interval = Self::interval_ms(&cx.resolved_styles());
        let before = self.sweep_window(width, interval);
        let old = self.state.value;
        if self.indeterminate {
            self.state.elapsed = self.state.elapsed.saturating_add(delta);
        }
        let target = self.value.clamp(0.0, 1.0);
        if (self.state.value - target).abs() > 0.0001 {
            let easing = 0.18;
            if !delta.is_zero() {
                self.state.value += (target - self.state.value) * easing;
            }
        } else {
            self.state.value = target;
        }
        if width > 0 && self.indeterminate {
            if before != self.sweep_window(width, interval) {
                cx.request_redraw();
            }
            if let Some(timing) = terminalui_animations::Cadence::sample(
                self.state.elapsed,
                Duration::from_millis(interval),
            ) {
                cx.wake_after(timing.next);
            }
        } else if width > 0 {
            let visible = self.appearance(old, width) != self.appearance(self.state.value, width);
            if visible {
                cx.request_redraw();
            }
            if self.state.value != target {
                cx.wake_after(Duration::from_millis(16));
            }
        }
        for child in &mut self.children {
            child.tick(delta, cx);
        }
    }
}
