//! Waiting hosts render only reported visual changes, not every passage of time.
use ratatui::{buffer::Buffer, layout::Rect};
use std::time::Duration;
use terminalui_components::{
    progress::Progress,
    spinner::Spinner,
    toast::{Toast, ToastKind},
};
use terminalui_core::{node, Node, Stack, Theme, TickReport, Tree};
fn draw(t: &mut Tree) -> Buffer {
    let a = Rect::new(0, 0, 15, 5);
    let mut b = Buffer::empty(a);
    t.render(a, &mut b, &Theme::default());
    b
}
fn tree(n: Node) -> Tree {
    let mut t = Tree::new(n);
    draw(&mut t);
    t
}
#[test]
fn settled_progress_and_hidden_spinners_never_request_idle_frames() {
    let mut spinner = node("hidden", Spinner::new());
    spinner.set_hidden(true);
    let mut t = tree(node(
        "root",
        Stack::vertical().children(vec![node("steady", Progress::new(0.5)), spinner]),
    ));
    for elapsed in [
        Duration::ZERO,
        Duration::from_millis(16),
        Duration::from_secs(3600),
    ] {
        assert_eq!(t.tick_report(elapsed), TickReport::default());
    }
}
#[test]
fn spinner_wakes_at_the_frame_boundary_and_changes_actual_glyphs() {
    let mut t = tree(node("wait", Spinner::new()));
    let before = draw(&mut t);
    let a = t.tick_report(Duration::from_millis(89));
    assert_eq!(
        a,
        TickReport {
            redraw: false,
            wake_after: Some(Duration::from_millis(1))
        }
    );
    assert_eq!(draw(&mut t), before);
    let b = t.tick_report(Duration::from_millis(1));
    assert!(b.redraw);
    assert_eq!(b.wake_after, Some(Duration::from_millis(90)));
    assert_ne!(draw(&mut t), before);
}
#[test]
fn toast_expiry_notifies_once_then_returns_to_idle() {
    let mut t = tree(node(
        "toast",
        Toast::new(ToastKind::Info, "hello").with_ttl(Duration::from_millis(500)),
    ));
    assert_eq!(
        t.tick_report(Duration::from_millis(300)),
        TickReport {
            redraw: false,
            wake_after: Some(Duration::from_millis(200))
        }
    );
    assert_eq!(
        t.tick_report(Duration::from_millis(200)),
        TickReport {
            redraw: true,
            wake_after: None
        }
    );
    assert_eq!(
        t.tick_report(Duration::from_secs(30)),
        TickReport::default()
    );
}
