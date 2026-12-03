//! Vertical and horizontal stacks.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Serialize, Serializer};

use crate::context::Context;
use crate::input::InputEvent;
use crate::node::Node;
use crate::outcome::Outcome;
use crate::outline::quoted;
use crate::theme::Theme;
use crate::view::View;

/// Direction the stack lays out its children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum StackDirection {
    /// Children stack top to bottom.
    Vertical,
    /// Children lay out left to right.
    Horizontal,
}

/// Stack is the primary container: it lays out composable children along
/// one axis with optional constraints and gap.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    children: Vec<Node>,
    direction: StackDirection,
    gap: u16,
    #[serde(
        serialize_with = "serialize_constraints",
        deserialize_with = "deserialize_constraints"
    )]
    constraints: Vec<Constraint>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum ConstraintView {
    Min(u16),
    Max(u16),
    Length(u16),
    Percentage(u16),
    Ratio(u32, u32),
    Fill(u16),
}

impl From<Constraint> for ConstraintView {
    fn from(constraint: Constraint) -> Self {
        match constraint {
            Constraint::Min(value) => Self::Min(value),
            Constraint::Max(value) => Self::Max(value),
            Constraint::Length(value) => Self::Length(value),
            Constraint::Percentage(value) => Self::Percentage(value),
            Constraint::Ratio(numerator, denominator) => Self::Ratio(numerator, denominator),
            Constraint::Fill(value) => Self::Fill(value),
        }
    }
}

fn serialize_constraints<S>(constraints: &[Constraint], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let mut sequence = serializer.serialize_seq(Some(constraints.len()))?;
    for constraint in constraints {
        sequence.serialize_element(&ConstraintView::from(*constraint))?;
    }
    sequence.end()
}

fn deserialize_constraints<'de, D>(deserializer: D) -> Result<Vec<Constraint>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let views = Vec::<ConstraintView>::deserialize(deserializer)?;
    views
        .into_iter()
        .map(Constraint::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(serde::de::Error::custom)
}

impl TryFrom<ConstraintView> for Constraint {
    type Error = String;

    fn try_from(constraint: ConstraintView) -> Result<Self, Self::Error> {
        match constraint {
            ConstraintView::Min(value) => Ok(Self::Min(value)),
            ConstraintView::Max(value) => Ok(Self::Max(value)),
            ConstraintView::Length(value) => Ok(Self::Length(value)),
            ConstraintView::Percentage(value) => Ok(Self::Percentage(value)),
            ConstraintView::Ratio(_, 0) => {
                Err("a ratio constraint denominator must be nonzero".to_owned())
            }
            ConstraintView::Ratio(numerator, denominator) => {
                Ok(Self::Ratio(numerator, denominator))
            }
            ConstraintView::Fill(value) => Ok(Self::Fill(value)),
        }
    }
}

impl Stack {
    /// A vertical stack.
    pub fn vertical() -> Self {
        Self::new(StackDirection::Vertical)
    }

    /// A horizontal stack.
    pub fn horizontal() -> Self {
        Self::new(StackDirection::Horizontal)
    }

    fn new(direction: StackDirection) -> Self {
        Self {
            children: Vec::new(),
            direction,
            gap: 0,
            constraints: Vec::new(),
        }
    }

    /// Sets the children; builder style (consumes and returns `self`).
    pub fn children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    /// Replace the children after construction.
    pub fn set_children(&mut self, children: Vec<Node>) {
        self.children = children;
    }

    /// Cells between children. Default `0`.
    pub fn gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    /// Change the gap between children after construction.
    pub fn set_gap(&mut self, gap: u16) {
        self.gap = gap;
    }

    /// Change the stack direction after construction.
    pub fn set_direction(&mut self, direction: StackDirection) {
        self.direction = direction;
    }

    /// Layout constraints, one per child. Children without a constraint
    /// share the remaining space with `Fill(1)`.
    pub fn constraints(mut self, constraints: Vec<Constraint>) -> Self {
        self.constraints = constraints;
        self
    }

    /// Replace layout constraints after construction.
    pub fn set_constraints(&mut self, constraints: Vec<Constraint>) {
        self.constraints = constraints;
    }

    fn child_areas(&self, area: Rect) -> Vec<Rect> {
        if self.children.is_empty() {
            return Vec::new();
        }
        let direction = match self.direction {
            StackDirection::Vertical => Direction::Vertical,
            StackDirection::Horizontal => Direction::Horizontal,
        };
        // Measured sizes along the stack axis become `Length`: `Fill(1)` for
        // every child makes the layout solver exponential in the child count.
        let constraints: Vec<Constraint> = (0..self.children.len())
            .map(|index| {
                self.constraints.get(index).copied().unwrap_or_else(|| {
                    let measured =
                        self.children[index].view.measure().map(
                            |(width, height)| match direction {
                                Direction::Horizontal => width,
                                Direction::Vertical => height,
                            },
                        );
                    measured
                        .map(Constraint::Length)
                        .unwrap_or(Constraint::Fill(1))
                })
            })
            .collect();
        Layout::default()
            .direction(direction)
            .margin(0)
            .spacing(self.gap)
            .constraints(constraints)
            .split(area)
            .to_vec()
    }
}

crate::view_kind!(Stack => "stack");

impl View for Stack {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn as_any_ref(&self) -> &dyn std::any::Any {
        self
    }

    fn outline(&self) -> Option<String> {
        let direction = match self.direction {
            StackDirection::Vertical => "vertical",
            StackDirection::Horizontal => "horizontal",
        };
        Some(format!("direction={}", quoted(direction)))
    }

    fn children(&self) -> &[Node] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let areas = self.child_areas(area);
        for (child, child_area) in self.children.iter_mut().zip(areas) {
            // `Layout` may return rects with y beyond the buffer when the
            // children do not fit; an empty child draws nothing but still
            // occupies a focus slot.
            if child_area.width == 0 || child_area.height == 0 {
                if child.view.focusable() {
                    cx.is_focused();
                }
                continue;
            }
            child.render(child_area, buf, cx, theme);
        }
    }

    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
}
