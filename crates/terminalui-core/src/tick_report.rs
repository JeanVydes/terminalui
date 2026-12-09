//! Render demand produced by visible time-based views in one update.
use std::time::Duration;

/// A tick can advance internal time without changing any visible cells.
/// With no deadline, a host can block on input and its own external updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TickReport {
    /// A time-driven view reports that its appearance or presentation state changed.
    pub redraw: bool,
    /// Earliest next time a visible view wants a tick, relative to this update.
    pub wake_after: Option<Duration>,
}
