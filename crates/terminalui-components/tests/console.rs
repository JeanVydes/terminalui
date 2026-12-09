//! Tests for the console shell log.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use terminalui_components::console::{Console, ConsoleStatus};
use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{node, Outcome, Stack, Tree, View};

fn single(child: terminalui_core::Node) -> Tree {
    Tree::new(node("root", Stack::vertical().children(vec![child])))
}

fn paint(tree: &mut Tree, area: Rect) -> String {
    let theme = Theme::default();
    let mut buffer = Buffer::empty(area);
    tree.render(area, &mut buffer, &theme);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn console_measures_header_plus_visible_rows() {
    let console = Console::new("cargo test");
    assert_eq!(console.measure(), Some((0, 2)));
    let console = console.set_lines(vec![
        "line one".into(),
        "line two".into(),
        "line three".into(),
    ]);
    assert_eq!(console.measure(), Some((0, 4)));
    let mut console = console.with_max_visible(2);
    assert_eq!(console.measure(), Some((0, 3)));
    console.push_line("line four");
    assert_eq!(console.measure(), Some((0, 3)));
}

#[test]
fn console_renders_command_and_waiting_placeholder() {
    let mut tree = single(node("shell", Console::new("cargo test")));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 2));
    assert!(out.contains("cargo test"), "got: {out}");
    assert!(out.contains("waiting for output..."), "got: {out}");
    assert!(out.contains('⠋'), "got: {out}");
}

#[test]
fn labeled_console_separates_output_from_the_command() {
    let mut tree = single(node(
        "shell",
        Console::new("echo hello")
            .with_header_label("stdout")
            .set_lines(vec!["hello".into()]),
    ));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 3));
    let header = out.lines().next().expect("console header");
    assert!(header.contains("stdout"));
    assert!(!header.contains("echo hello"));
    assert!(out.contains("hello"));
}

#[test]
fn console_reports_exit_status_in_the_header() {
    let console = Console::new("cargo test").set_lines(vec!["ok".into()]);
    assert_eq!(console.status, ConsoleStatus::Running);
    let mut console = console;
    console.set_exit(Some(0));
    assert_eq!(console.status, ConsoleStatus::Exited { code: Some(0) });
    let mut tree = single(node("shell", console));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 2));
    assert!(out.contains("done"), "got: {out}");

    let mut console = Console::new("cargo test").set_lines(vec!["failed".into()]);
    console.set_exit(Some(3));
    let mut tree = single(node("shell", console));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 2));
    assert!(out.contains("exit 3"), "got: {out}");
}

#[test]
fn exited_console_without_output_says_so() {
    let mut console = Console::new("true");
    console.set_exit(Some(0));
    let mut tree = single(node("shell", console));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 4));
    assert!(out.contains("no output"), "got: {out}");
    assert!(!out.contains("waiting for output"), "got: {out}");
}

#[test]
fn standard_error_lines_use_the_theme_error_color() {
    let mut console = Console::new("cargo check");
    console.push_line("stdout line");
    console.push_error_line("stderr line");
    assert!(!console.line_is_error(0));
    assert!(console.line_is_error(1));

    let area = Rect::new(0, 0, 40, 5);
    let mut tree = single(node("shell", console));
    let mut buffer = Buffer::empty(area);
    let theme = Theme::default();
    tree.render(area, &mut buffer, &theme);
    let has_error_colored_cell = (0..area.height).any(|y| {
        (0..area.width).any(|x| {
            let cell = &buffer[(x, y)];
            cell.symbol() == "s" && cell.fg == theme.destructive
        })
    });
    assert!(has_error_colored_cell);
}

#[test]
fn streaming_chunks_join_partial_lines() {
    let mut console = Console::new("command");
    console.push_chunk("first ", false);
    console.push_chunk("line\nsecond", false);
    console.push_chunk(" line\n", false);

    assert_eq!(console.lines(), ["first line", "second line"]);
}

#[test]
fn streaming_chunks_keep_standard_error_style() {
    let mut console = Console::new("command");
    console.push_chunk("out\n", false);
    console.push_chunk("err", true);
    console.push_chunk("or\n", true);

    assert_eq!(console.lines(), ["out", "error"]);
    assert!(!console.line_is_error(0));
    assert!(console.line_is_error(1));
}

#[test]
fn console_scrolls_output_with_overflow() {
    let lines: Vec<String> = (0..12).map(|n| format!("row {n}")).collect();
    let console = Console::new("yes").with_max_visible(4).set_lines(lines);
    assert_eq!(console.state.offset, 0);
    let mut tree = single(node("shell", console));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 6));
    assert!(out.contains("row 11"), "got: {out}");
    assert!(!out.contains("row 0"), "got: {out}");
}

#[test]
fn long_output_wraps_to_the_rendered_width() {
    let line = "abcdefghijklmnopqrstuvwxyz";
    let console = Console::new("yes").set_lines(vec![line.to_string()]);
    let mut tree = Tree::new(node("shell", console));
    // The box pads two cells on each side, so 18 columns leave 14 for text.
    let out = paint(&mut tree, Rect::new(0, 0, 18, 4));
    let rows: Vec<&str> = out.lines().collect();
    assert!(rows[1].contains("abcdefghijklmn"), "got: {out}");
    assert!(rows[2].contains("opqrstuvwxyz"), "got: {out}");
}

#[test]
fn wrapped_height_counts_wrapped_rows() {
    let console = Console::new("yes").set_lines(vec!["abcdefghijklmnopqrstuvwxyz".into()]);
    // One header row plus the wrapped output rows at each width.
    assert_eq!(console.wrapped_height(10), 4);
    assert_eq!(console.wrapped_height(26), 2);
}

#[test]
fn console_outline_reports_running_state() {
    let console = Console::new("cargo build").set_lines(vec!["one".into(), "two".into()]);
    assert_eq!(
        console.outline().as_deref(),
        Some("command='cargo build' status=running rows=2")
    );
}

#[test]
fn expanded_console_measures_every_retained_line() {
    let lines: Vec<String> = (0..5).map(|n| format!("row {n}")).collect();
    let console = Console::new("yes")
        .with_max_visible(2)
        .set_lines(lines)
        .with_expanded(true);
    assert!(console.is_expanded());
    assert_eq!(console.measure(), Some((0, 6)));
    assert_eq!(console.state.offset, 0);
}

#[test]
fn expanded_console_renders_every_line_and_the_live_count() {
    let lines: Vec<String> = (0..12).map(|n| format!("row {n}")).collect();
    let console = Console::new("yes")
        .with_max_visible(4)
        .set_lines(lines)
        .with_expanded(true);
    let mut tree = single(node("shell", console));
    let out = paint(&mut tree, Rect::new(0, 0, 40, 13));
    assert!(out.contains("row 0"), "got: {out}");
    assert!(out.contains("row 11"), "got: {out}");
    assert!(out.contains("12 lines"), "got: {out}");
    assert!(out.contains("[-]"), "got: {out}");
}

#[test]
fn the_header_line_count_follows_new_output() {
    let mut tree = single(node("shell", Console::new("cargo test")));
    let area = Rect::new(0, 0, 40, 3);

    tree.find_mut::<Console>("shell")
        .expect("console")
        .push_line("one");
    let text = paint(&mut tree, area);
    assert!(text.contains("1 lines"), "got: {text}");

    tree.find_mut::<Console>("shell")
        .expect("console")
        .push_line("two");
    let text = paint(&mut tree, area);
    assert!(text.contains("2 lines"), "got: {text}");
    assert!(text.contains("[-]"), "got: {text}");
}

#[test]
fn clicking_the_header_hides_and_shows_output() {
    let mut tree = single(node("shell", Console::new("yes")));
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 3));
    tree.render(Rect::new(0, 0, 40, 3), &mut buffer, &Theme::default());
    let click = InputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 2,
        row: 0,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(tree.handle_event(&click), Outcome::Consumed);
    assert!(!tree
        .find::<Console>("shell")
        .expect("console")
        .is_output_visible());

    assert_eq!(tree.handle_event(&click), Outcome::Consumed);
    assert!(tree
        .find::<Console>("shell")
        .expect("console")
        .is_output_visible());
}

#[test]
fn enter_toggles_expansion() {
    let mut tree = single(node("shell", Console::new("yes")));
    let enter = InputEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(tree.handle_event(&enter), Outcome::Consumed);
    assert!(tree
        .find::<Console>("shell")
        .expect("console")
        .is_expanded());
}

#[test]
fn wheel_bubbles_at_the_edge_of_a_real_scrollable_console() {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
    let mut tree = single(node(
        "output",
        Console::new("status")
            .set_lines(vec!["one".into(), "two".into(), "three".into()])
            .with_max_visible(1),
    ));
    paint(&mut tree, Rect::new(0, 0, 40, 8));
    let wheel = |kind| {
        InputEvent::Mouse(MouseEvent {
            kind,
            column: 2,
            row: 1,
            modifiers: KeyModifiers::NONE,
        })
    };
    assert_eq!(
        tree.handle_event_at(&wheel(MouseEventKind::ScrollUp)),
        Outcome::Ignored
    );
    assert_eq!(
        tree.handle_event_at(&wheel(MouseEventKind::ScrollDown)),
        Outcome::Consumed
    );
    assert_eq!(
        tree.handle_event_at(&wheel(MouseEventKind::ScrollDown)),
        Outcome::Ignored
    );
}
