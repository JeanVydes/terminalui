use ratatui::{buffer::Buffer, layout::Rect};
use terminalui_components::scroll::{
    clamp_view, render_scrollbar, Scroll, ScrollbarStyle, ScrollbarVisibility,
};
use terminalui_core::Theme;

#[test]
fn logical_history_reaches_both_ends_without_wrapping() {
    for (total, window, height) in [
        (usize::MAX, 40, 9),
        (100, 3, 400),
        (65537, 65536, u16::MAX),
        (10, 1, 2),
    ] {
        let max = total - window;
        let start = Scroll::new(window, total).rail(height);
        let end = Scroll::new(window, total).with_offset(max).rail(height);
        let (top, size) = end.thumb();
        assert_eq!(start.thumb().0, 0);
        assert!(size > 0);
        assert_eq!(top + size, height);
        assert_eq!(end.offset_for_top(0), 0);
        assert_eq!(end.offset_for_top(height), max);
        assert_eq!(end.offset_for_drag(height - 1, size - 1), max);
        assert_eq!(end.offset_for_drag(0, size - 1), 0);
        let last = Scroll::scaled(usize::from(height), max, window, total).thumb();
        assert_eq!(last.0 + last.1, height);
    }
    assert_eq!(
        clamp_view(usize::MAX - 1, usize::MAX - 2, 8, usize::MAX),
        (usize::MAX - 1, usize::MAX - 2)
    );
}
#[test]
fn grip_preserves_window_and_inverse_is_monotonic() {
    let base = Scroll::new(20, 100).with_offset(40);
    let rail = base.rail(15);
    let (top, size) = rail.thumb();
    assert!(size > 1);
    assert_eq!(rail.offset_for_drag(top + 1, 1), 40);
    for y in 0..15 {
        assert!(rail.offset_for_top(y) <= rail.offset_for_top(y + 1));
    }
    for h in [0, 1] {
        assert_eq!(base.rail(h).offset_for_drag(10, 0), 40);
    }
    assert_eq!(base.rail(0).thumb(), (0, 0));
    assert_eq!(Scroll::new(0, 20).rail(10).thumb(), (0, 0));
    assert_eq!(Scroll::scaled(0, 10, 2, 20).thumb(), (0, 0));
}
#[test]
fn painting_clips_to_the_buffer_without_relocating_the_rail() {
    let actual = Rect::new(4, 7, 3, 3);
    let mut buf = Buffer::empty(actual);
    let s = Scroll::new(2, 100).with_offset(98);
    let style = ScrollbarStyle {
        visible: ScrollbarVisibility::Always,
        ..Default::default()
    };
    let theme = Theme::default();
    for a in [Rect::new(3, 6, 0, 50), Rect::new(10, 6, 40, 10)] {
        render_scrollbar(&mut buf, a, &style, &theme, &s);
    }
    assert_eq!(buf, Buffer::empty(actual));
    render_scrollbar(&mut buf, Rect::new(2, 5, 5, 5), &style, &theme, &s);
    assert_ne!(buf, Buffer::empty(actual));
}
