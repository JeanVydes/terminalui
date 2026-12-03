//! A horizontal step indicator (wizard / deploy stages). Steps are
//! host-provided data with one status each; the component owns the glyphs,
//! colors and connectors.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, View};

use super::icons::Icon;

/// Where a step is in the flow. The host drives transitions; this component
/// only renders them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum StepStatus {
    /// The step has not run yet.
    #[default]
    Pending,
    /// The step is running.
    Active,
    /// The step finished successfully.
    Done,
    /// The step failed.
    Failed,
}

/// One step of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The label shown next to the step glyph.
    pub label: String,
    /// Where the step is in the flow.
    pub status: StepStatus,
}

impl Step {
    /// Creates a step with the given label, initially `Pending`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            status: StepStatus::Pending,
        }
    }

    /// Builder shorthand: set the status.
    pub fn with_status(mut self, status: StepStatus) -> Self {
        self.status = status;
        self
    }

    fn glyph(&self) -> &'static str {
        match self.status {
            StepStatus::Pending => Icon::Circle.glyph(),
            StepStatus::Active => Icon::CircleFilled.glyph(),
            StepStatus::Done => Icon::Check.glyph(),
            StepStatus::Failed => Icon::X.glyph(),
        }
    }
}

/// Public state of the stepper: the last rendered area.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StepperState {}

/// The steps for one flow, in order, one row high.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stepper {
    /// The steps, in order.
    pub steps: Vec<Step>,
    /// Public state: the last rendered area.
    pub state: StepperState,
}

impl Stepper {
    /// Creates a stepper with the given steps.
    pub fn new(steps: Vec<Step>) -> Self {
        Self {
            steps,
            state: StepperState {},
        }
    }

    /// Replace the steps wholesale.
    pub fn set_steps(&mut self, steps: Vec<Step>) {
        self.steps = steps;
    }

    /// Index of the first non-`Done` step, if any.
    pub fn current(&self) -> Option<usize> {
        self.steps
            .iter()
            .position(|step| step.status != StepStatus::Done)
    }
}

impl Default for Stepper {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

terminalui_core::view_kind!(Stepper => "stepper");
terminalui_core::impl_style_capabilities!(Stepper: Text);

impl View for Stepper {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        let active = self
            .current()
            .map(|index| index.to_string())
            .unwrap_or_else(|| "none".to_string());
        Some(format!("steps={}, current={}", self.steps.len(), active))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let width: u16 = self
            .steps
            .iter()
            .map(|step| 2 + step.label.chars().count() as u16 + 3)
            .sum();
        Some((width, 1))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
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
        let pending = color(
            |rule| {
                if let terminalui_core::Style::Pending(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.muted,
        );
        let active = color(
            |rule| {
                if let terminalui_core::Style::ActiveColor(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.accent,
        );
        let done = color(
            |rule| {
                if let terminalui_core::Style::Done(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.success,
        );
        let failed = color(
            |rule| {
                if let terminalui_core::Style::Failed(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.destructive,
        );
        let connector = color(
            |rule| {
                if let terminalui_core::Style::Connector(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.border,
        );
        let right = area.x + area.width;
        let mut x = area.x;
        let mut previous_status = StepStatus::Done;

        for (index, step) in self.steps.iter().enumerate() {
            let y = area.y;
            if index > 0 {
                let line_color = match previous_status {
                    StepStatus::Done => connector,
                    _ => theme.muted,
                };
                for _ in 0..3 {
                    if x >= right {
                        return;
                    }
                    buf.set_string(x, y, "─", Style::default().fg(line_color));
                    x += 1;
                }
                if x < right {
                    x += 1;
                }
            }
            let color = match step.status {
                StepStatus::Pending => pending,
                StepStatus::Active => active,
                StepStatus::Done => done,
                StepStatus::Failed => failed,
            };
            let mut style = Style::default().fg(color);
            if step.status == StepStatus::Active {
                style = style.add_modifier(Modifier::BOLD);
            }
            if x >= right {
                return;
            }
            buf.set_string(x, y, step.glyph(), style);
            if x + 1 < right {
                buf.set_string(x + 1, y, " ", style);
                x += 2;
            } else {
                return;
            }
            let remaining = right.saturating_sub(x) as usize;
            let (written, _) = buf.set_stringn(x, y, &step.label, remaining, style);
            x += written;
            if x < right {
                x += 1;
            }
            previous_status = step.status;
        }
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
