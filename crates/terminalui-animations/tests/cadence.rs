use std::time::Duration;
use terminalui_animations::Cadence;

#[test]
fn long_suspensions_preserve_phase_without_replaying_missed_frames() {
    assert!(Cadence::sample(Duration::MAX, Duration::ZERO).is_none());
    let period = Duration::from_millis(90);
    let phase = Cadence::sample(Duration::MAX, period).unwrap();
    assert_eq!(
        phase.steps * period.as_nanos() + phase.remainder.as_nanos(),
        Duration::MAX.as_nanos()
    );
    assert_eq!(phase.remainder + phase.next, period);
    assert_eq!(
        Cadence::sample(Duration::ZERO, period).unwrap().next,
        period
    );
}
