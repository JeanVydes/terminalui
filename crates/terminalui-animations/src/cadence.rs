//! Exact animation phase even when a host wakes up several periods late.
use std::time::Duration;

/// Complete periods and the remainder within the current period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cadence {
    /// Number of completed steps.
    pub steps: u128,
    /// Time since the last step boundary.
    pub remainder: Duration,
    /// Time until the next step boundary.
    pub next: Duration,
}
impl Cadence {
    /// Sample elapsed time without replaying one tick per missed step. A zero period is inactive.
    #[must_use]
    pub fn sample(elapsed: Duration, period: Duration) -> Option<Self> {
        let nanos = period.as_nanos();
        let steps = elapsed.as_nanos().checked_div(nanos)?;
        let rem = elapsed.as_nanos().checked_rem(nanos)?;
        let remainder = Duration::new(
            u64::try_from(rem / 1_000_000_000).ok()?,
            u32::try_from(rem % 1_000_000_000).ok()?,
        );
        Some(Self {
            steps,
            remainder,
            next: period.saturating_sub(remainder),
        })
    }
}
