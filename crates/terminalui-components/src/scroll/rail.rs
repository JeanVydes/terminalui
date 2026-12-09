//! Proportional mapping between logical rows and physical cells.

use super::Scroll;

/// A snapshot of a physical rail for one logical content window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollRail {
    top: u16,
    size: u16,
    travel: u16,
    logical_max: usize,
    current: usize,
}

impl ScrollRail {
    pub(super) fn new(scroll: Scroll, cells: u16) -> Self {
        let logical_max = scroll.max_offset();
        let current = scroll.offset.min(logical_max);
        let size = match (cells, scroll.viewport, logical_max) {
            (0, _, _) | (_, 0, _) => 0,
            (_, _, 0) => cells,
            _ => {
                // Leave a distinct last stop whenever the rail has two cells.
                let proportional = ratio(usize::from(cells), scroll.viewport, scroll.total);
                u16::try_from(proportional)
                    .unwrap_or(cells)
                    .clamp(1, cells.saturating_sub(1).max(1))
            }
        };
        let travel = if size == 0 {
            0
        } else {
            cells.saturating_sub(size)
        };
        let top = u16::try_from(ratio(usize::from(travel), current, logical_max)).unwrap_or(travel);
        Self {
            top,
            size,
            travel,
            logical_max,
            current,
        }
    }

    /// Top and length of the thumb in cells relative to the physical track.
    #[must_use]
    pub const fn thumb(self) -> (u16, u16) {
        (self.top, self.size)
    }

    /// Map a physical thumb position to the nearest logical offset. A rail
    /// without travel preserves the current offset instead of jumping to zero.
    #[must_use]
    pub fn offset_for_top(self, top: u16) -> usize {
        if self.travel == 0 {
            return self.current;
        }
        ratio(
            self.logical_max,
            usize::from(top.min(self.travel)),
            usize::from(self.travel),
        )
    }

    /// Map the pointer cell while retaining the grab position inside the thumb.
    /// Dragging outside the track clamps to its nearest endpoint.
    #[must_use]
    pub fn offset_for_drag(self, pointer: u16, grab: u16) -> usize {
        let top = pointer.saturating_sub(grab.min(self.size.saturating_sub(1)));
        if top == self.top {
            self.current
        } else {
            self.offset_for_top(top)
        }
    }
}

/// Round span times a bounded fraction without truncating 64-bit history indices.
pub(super) fn ratio(span: usize, value: usize, whole: usize) -> usize {
    if whole == 0 {
        return 0;
    }
    let whole = whole as u128;
    let numerator = (span as u128) * (value as u128).min(whole);
    usize::try_from((numerator + whole / 2) / whole).unwrap_or(span)
}
