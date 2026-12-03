//! Cursor presentation for text inputs: shape, visibility mode, opacity and
//! animation curve. The presentation is resolved from the node's common
//! style rules; the defaults match the classic steady block cursor.

use serde::{Deserialize, Serialize};
use terminalui_animations::{Animation, Easing};
use terminalui_core::styles::{
    CursorMode as CommonMode, CursorShape as CommonShape, Style, StyleEasing,
};
use terminalui_core::Context;

/// Shape of the caret cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    /// Inverted cell over the character (classic block).
    #[default]
    Block,
    /// Underline drawn on the cell, keeping the character visible.
    Underline,
    /// Vertical bar (left eighth-block) before the character.
    Line,
}

/// Blink behavior of the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CursorMode {
    /// No cycling: always fully visible.
    Off,
    /// Hard blink, alternating visible/invisible every half period.
    #[default]
    Blink,
    /// Smooth breathing fade through the configured easing curve.
    Pulse,
}

/// Caret presentation resolved from the common style rules for one render
/// or tick pass. Not stored on the input: the node's rules are the source of
/// truth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caret {
    /// Shape of the caret cell.
    pub shape: CursorShape,
    /// Visibility behavior of the caret.
    pub mode: CursorMode,
    /// Half-period of the blink in milliseconds.
    pub blink_ms: u64,
    /// Caret opacity in `0..=1`. `1.0` fully opaque, `0.0` invisible.
    pub opacity: f64,
    /// Curve used by [`CursorMode::Pulse`]; ignored otherwise.
    pub easing: Easing,
}

impl Default for Caret {
    fn default() -> Self {
        Self {
            shape: CursorShape::Block,
            mode: CursorMode::Off,
            blink_ms: 530,
            opacity: 1.0,
            easing: Easing::EaseInOutSine,
        }
    }
}

impl Caret {
    /// Resolve the caret presentation from the style rules visible to this node.
    pub(crate) fn resolve(cx: &Context) -> Self {
        let rules = cx.resolved_styles();
        let mut caret = Self::default();
        for rule in rules {
            match rule {
                Style::Cursor {
                    shape,
                    mode,
                    blink_ms,
                } => {
                    caret.shape = shape_from(*shape);
                    caret.mode = mode_from(*mode);
                    caret.blink_ms = (*blink_ms).max(1) as u64;
                }
                Style::CursorShape(shape) => caret.shape = shape_from(*shape),
                Style::CursorMode(mode) => caret.mode = mode_from(*mode),
                Style::BlinkMilliseconds(value) => caret.blink_ms = (*value).max(1) as u64,
                Style::Opacity(value) => caret.opacity = value.clamp(0.0, 1.0),
                Style::Easing(easing) => caret.easing = easing_from(*easing),
                _ => {}
            }
        }
        caret
    }

    /// Caret visibility in `0..=1`: mode visibility (with blink phase) times
    /// the configured opacity.
    pub(crate) fn visibility(&self, blink: &Animation, blink_on: bool) -> f64 {
        let phase = match self.mode {
            CursorMode::Off => 1.0,
            CursorMode::Blink => {
                if blink_on {
                    1.0
                } else {
                    0.0
                }
            }
            CursorMode::Pulse => {
                let progress = blink.progress();
                if blink_on {
                    1.0 - progress
                } else {
                    progress
                }
            }
        };
        phase * self.opacity
    }

    /// Keep the blink animation in sync with the resolved timing.
    pub(crate) fn sync_animation(&self, blink: &mut Animation) {
        let duration = std::time::Duration::from_millis(self.blink_ms);
        if blink.duration() != duration || blink.easing() != self.easing {
            *blink = Animation::new(duration, self.easing);
        }
    }
}

fn shape_from(shape: CommonShape) -> CursorShape {
    match shape {
        CommonShape::Block => CursorShape::Block,
        CommonShape::Underline => CursorShape::Underline,
        CommonShape::Bar => CursorShape::Line,
    }
}

fn mode_from(mode: CommonMode) -> CursorMode {
    match mode {
        CommonMode::Steady | CommonMode::Hidden => CursorMode::Off,
        CommonMode::Blinking => CursorMode::Blink,
    }
}

fn easing_from(easing: StyleEasing) -> Easing {
    match easing {
        StyleEasing::Linear => Easing::Linear,
        StyleEasing::EaseIn => Easing::EaseIn,
        StyleEasing::EaseOut => Easing::EaseOut,
        StyleEasing::EaseInOut => Easing::EaseInOut,
    }
}
