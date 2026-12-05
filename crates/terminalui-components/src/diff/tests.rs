//! Diff model tests: line alignment, hunk context, layouts and budgets.

use super::{Diff, DiffMode, Line, LineKind};

fn text(diff: &Diff) -> Vec<String> {
    diff.lines
        .iter()
        .map(|line| match line.kind {
            LineKind::Context => format!(" {}", line.text),
            LineKind::Removed => format!("-{}", line.text),
            LineKind::Added => format!("+{}", line.text),
            LineKind::Marker => line.text.clone(),
        })
        .collect()
}

#[test]
fn identical_texts_produce_no_change() {
    let diff = Diff::between("a\nb\nc\n", "a\nb\nc\n", 3, 400);
    assert!(diff.is_empty());
    assert_eq!(diff.counts(), (0, 0));
}

#[test]
fn a_replaced_line_is_removed_then_added() {
    let diff = Diff::between("one\ntwo\nthree\n", "one\nTWO\nthree\n", 3, 400);
    assert_eq!(text(&diff), vec![" one", "-two", "+TWO", " three"]);
    assert_eq!(diff.counts(), (1, 1));
    let removed = diff
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Removed)
        .unwrap();
    assert_eq!((removed.old_number, removed.new_number), (Some(2), None));
    let added = diff
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Added)
        .unwrap();
    assert_eq!((added.old_number, added.new_number), (None, Some(2)));
}

#[test]
fn an_insertion_shifts_following_numbers_without_inventing_lines() {
    let diff = Diff::between("a\nb\n", "a\nx\nb\n", 3, 400);
    assert_eq!(text(&diff), vec![" a", "+x", " b"]);
    let last = diff.lines.last().unwrap();
    assert_eq!((last.old_number, last.new_number), (Some(2), Some(3)));
}

#[test]
fn a_deletion_keeps_the_old_number_on_the_removed_row() {
    let diff = Diff::between("a\nb\nc\n", "a\nc\n", 3, 400);
    assert_eq!(text(&diff), vec![" a", "-b", " c"]);
    assert_eq!(diff.lines[1].old_number, Some(2));
    assert_eq!(diff.lines[2].new_number, Some(2));
}

#[test]
fn distant_changes_elide_the_unchanged_gap() {
    let old: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    let new = old
        .replace("line 2\n", "line two\n")
        .replace("line 39\n", "line thirty-nine\n");
    let diff = Diff::between(&old, &new, 1, 400);
    let markers = diff
        .lines
        .iter()
        .filter(|line| line.kind == LineKind::Marker)
        .count();
    assert_eq!(markers, 1, "one elision between the two hunks");
    assert!(diff.lines.iter().any(|line| line.text == "⋯"));
}

#[test]
fn context_is_trimmed_to_the_requested_amount() {
    let old: String = (1..=20).map(|n| format!("{n}\n")).collect();
    let new = old.replace("10\n", "ten\n");
    let diff = Diff::between(&old, &new, 2, 400);
    let context = diff
        .lines
        .iter()
        .filter(|line| line.kind == LineKind::Context)
        .count();
    assert_eq!(context, 4, "two rows before and after the change");
}

#[test]
fn zero_context_keeps_only_the_change() {
    let old: String = (1..=10).map(|n| format!("{n}\n")).collect();
    let new = old.replace("5\n", "five\n");
    let diff = Diff::between(&old, &new, 0, 400);
    assert!(diff.lines.iter().all(|line| line.kind != LineKind::Context));
}

#[test]
fn the_row_budget_truncates_with_a_marker() {
    let old: String = (1..=500).map(|n| format!("old {n}\n")).collect();
    let new: String = (1..=500).map(|n| format!("new {n}\n")).collect();
    let diff = Diff::between(&old, &new, 3, 20);
    assert!(diff.truncated);
    assert_eq!(diff.lines.len(), 20);
    assert_eq!(diff.lines.last().unwrap().kind, LineKind::Marker);
}

#[test]
fn a_missing_final_newline_does_not_add_a_phantom_line() {
    let diff = Diff::between("a\nb", "a\nb\n", 3, 400);
    assert_eq!(diff.counts(), (0, 0), "only the terminator changed");
    let with_change = Diff::between("a\nb", "a\nB", 3, 400);
    assert_eq!(with_change.counts(), (1, 1));
    assert_eq!(with_change.lines.last().unwrap().text, "B");
}

#[test]
fn crlf_terminators_are_not_part_of_the_text() {
    let diff = Diff::between("a\r\nb\r\n", "a\r\nc\r\n", 3, 400);
    assert_eq!(text(&diff), vec![" a", "-b", "+c"]);
}

#[test]
fn unchanged_lines_match_even_when_repeated() {
    let old = "start\nrepeat\nrepeat\nend\n";
    let new = "start\nrepeat\nend\n";
    let diff = Diff::between(old, new, 3, 400);
    assert_eq!(diff.counts(), (1, 0));
    let removed = diff
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Removed)
        .unwrap();
    assert_eq!(removed.old_number, Some(3));
}

#[test]
fn word_level_ranges_mark_the_changed_part() {
    let diff = Diff::between("let value = 1;\n", "let value = 2;\n", 3, 400);
    let removed = diff
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Removed)
        .unwrap();
    assert_eq!(removed.changed, vec![(12, 13)]);
    let added = diff
        .lines
        .iter()
        .find(|line| line.kind == LineKind::Added)
        .unwrap();
    assert_eq!(added.changed, vec![(12, 13)]);
}

#[test]
fn a_whole_line_rewrite_has_no_word_ranges() {
    let diff = Diff::between("abc\n", "xyz\n", 3, 400);
    assert!(diff.lines.iter().all(|line| line.changed.is_empty()));
}

#[test]
fn split_rows_pair_removed_and_added_in_order() {
    let diff = Diff::between("a\nb\nc\n", "a\nB\nC\n", 3, 400);
    let rows = diff.split_rows();
    assert_eq!(diff.rows(DiffMode::Split), rows.len());
    assert_eq!(diff.rows(DiffMode::Unified), diff.lines.len());
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].old.unwrap().text, "a");
    assert_eq!(rows[1].old.unwrap().kind, LineKind::Removed);
    assert_eq!(rows[1].new.unwrap().kind, LineKind::Added);
    assert_eq!(rows[2].old.unwrap().text, "c");
}

#[test]
fn a_pure_insertion_pairs_against_empty_cells() {
    let diff = Diff::between("a\nc\n", "a\nb\nc\n", 3, 400);
    let rows = diff.split_rows();
    let inserted = rows
        .iter()
        .find(|row| row.new.is_some_and(|line| line.text == "b"))
        .unwrap();
    assert!(inserted.old.is_none());
}

#[test]
fn number_width_follows_the_largest_number() {
    let short = Diff::between("a\n", "b\n", 3, 400);
    assert_eq!(short.number_width(), 1);
    let long: String = (1..=120).map(|n| format!("{n}\n")).collect();
    let changed = long.replace("120\n", "end\n");
    let diff = Diff::between(&long, &changed, 350, 400);
    assert_eq!(diff.number_width(), 3);
}

#[test]
fn modes_round_trip_and_toggle() {
    for mode in [DiffMode::Unified, DiffMode::Split] {
        assert_eq!(DiffMode::from_label(mode.label()), Some(mode));
        assert_eq!(mode.next().next(), mode);
    }
    assert_eq!(DiffMode::from_label("side-by-side"), None);
}

#[test]
fn from_lines_applies_the_same_budget() {
    let lines: Vec<Line> = (0..10).map(|n| Line::marker(format!("row {n}"))).collect();
    let diff = Diff::from_lines(lines, 5);
    assert!(diff.truncated);
    assert_eq!(diff.lines.len(), 5);
    assert_eq!(diff.lines.last().unwrap().text, "⋯ diff truncated");
}

#[test]
fn the_model_round_trips_through_json() {
    let diff = Diff::between("a\nb\n", "a\nc\n", 3, 400);
    let json = serde_json::to_string(&diff).expect("serialize");
    let decoded: Diff = serde_json::from_str(&json).expect("decode");
    assert_eq!(decoded, diff);
}

#[test]
fn the_header_keeps_each_count_in_its_color_and_the_title_after_them() {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    use terminalui_core::theme::Theme;

    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 1));
    super::paint_header(
        &mut buffer,
        Rect::new(0, 0, 40, 1),
        "src/main.rs",
        (2, 12),
        false,
        ratatui::style::Color::Red,
        ratatui::style::Color::Green,
        ratatui::style::Color::Gray,
    );
    let row: String = (0..40).map(|x| buffer[(x, 0)].symbol()).collect();
    assert!(row.starts_with("−2 +12  src/main.rs"), "{row}");
    assert_eq!(buffer[(0, 0)].fg, ratatui::style::Color::Red);
    assert_eq!(buffer[(3, 0)].fg, ratatui::style::Color::Green);
    let title_at = row.find("src").expect("title");
    assert_eq!(
        buffer[(u16::try_from(title_at).unwrap(), 0)].fg,
        ratatui::style::Color::Gray
    );
    let _ = Theme::default();
}
