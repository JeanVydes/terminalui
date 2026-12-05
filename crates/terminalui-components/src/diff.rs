//! A code diff view: a model of numbered rows plus two layouts (unified and
//! side-by-side), a header and truncation.
//!
//! The model is built once from two texts ([`Diff::between`]) or from a
//! pre-computed list of lines ([`Diff::from_lines`]); rendering only reads it.
//! Hosts build and measure the diff, then paint it in whichever layout the
//! user prefers.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style as CellStyle};
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Outcome, View};

mod algorithm;

/// How a diff is laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DiffMode {
    /// Changed lines one after another, with context.
    #[default]
    Unified,
    /// Removed and added lines side by side, with context.
    Split,
}

impl DiffMode {
    /// The lowercase label used in config files.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unified => "unified",
            Self::Split => "split",
        }
    }

    /// Parse the label written by [`DiffMode::label`].
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "unified" => Some(Self::Unified),
            "split" => Some(Self::Split),
            _ => None,
        }
    }

    /// The other layout, for a toggle key.
    pub fn next(self) -> Self {
        match self {
            Self::Unified => Self::Split,
            Self::Split => Self::Unified,
        }
    }
}

/// What one row of the diff contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// A line around the change.
    Context,
    /// A line before the edit.
    Removed,
    /// A line after the edit.
    Added,
    /// A synthetic row: a hunk header or an elision marker, never a source
    /// line. It has no numbers and no sign.
    Marker,
}

/// One row of the diff.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Whether this line is context, removed, added or a marker.
    pub kind: LineKind,
    /// The text of the line, without its line terminator.
    pub text: String,
    /// One-based line number in the old text, when the row has one.
    pub old_number: Option<usize>,
    /// One-based line number in the new text, when the row has one.
    pub new_number: Option<usize>,
    /// Byte ranges inside `text` that changed, for word-level highlighting.
    /// Empty for whole-line changes and markers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<(usize, usize)>,
}

impl Line {
    /// A synthetic marker row with no numbers.
    pub fn marker(text: impl Into<String>) -> Self {
        Self {
            kind: LineKind::Marker,
            text: text.into(),
            old_number: None,
            new_number: None,
            changed: Vec::new(),
        }
    }

    /// Whether the row carries an old or new line number.
    pub fn numbered(&self) -> bool {
        self.old_number.is_some() || self.new_number.is_some()
    }
}

/// Builds the numbered rows of a diff from an edit script, grouping changes
/// into hunks with a configurable amount of context and a row budget.
struct Builder<'a> {
    old: &'a [&'a str],
    new: &'a [&'a str],
    context: usize,
    limit: usize,
    rows: Vec<Line>,
    pending: Vec<Line>,
    skipped: bool,
    following: usize,
}

impl<'a> Builder<'a> {
    fn new(old: &'a [&'a str], new: &'a [&'a str], context: usize, limit: usize) -> Self {
        Self {
            old,
            new,
            context,
            limit,
            rows: Vec::new(),
            pending: Vec::new(),
            skipped: false,
            following: 0,
        }
    }

    fn full(&self) -> bool {
        self.rows.len() >= self.limit
    }

    fn push(&mut self, row: Line) {
        if !self.full() {
            self.rows.push(row);
        }
    }

    /// A context row: shown right after a change, buffered before one.
    fn context(&mut self, old: usize, new: usize) {
        let row = Line {
            kind: LineKind::Context,
            text: self.old[old].to_string(),
            old_number: Some(old + 1),
            new_number: Some(new + 1),
            changed: Vec::new(),
        };
        if self.following > 0 {
            self.following -= 1;
            self.push(row);
        } else if self.context > 0 {
            if self.pending.len() >= self.context {
                if self.context == 0 {
                    self.pending.clear();
                } else {
                    self.pending.remove(0);
                }
                self.skipped = true;
            }
            self.pending.push(row);
        }
    }

    /// Flush buffered context and push a change block with word-level
    /// emphasis on the paired lines.
    fn change(&mut self, old: std::ops::Range<usize>, new: std::ops::Range<usize>) {
        if self.skipped && !self.rows.is_empty() {
            self.push(Line::marker("⋯"));
        }
        let mut pending = std::mem::take(&mut self.pending);
        for row in pending.drain(..) {
            self.push(row);
        }
        self.skipped = false;
        let paired = old.len().min(new.len());
        for slot in 0..old.len().max(new.len()) {
            if self.full() {
                break;
            }
            if slot < old.len() {
                let text = self.old[old.start + slot];
                let changed = if slot < paired {
                    changed_ranges(text, self.new[new.start + slot])
                } else {
                    Vec::new()
                };
                self.push(Line {
                    kind: LineKind::Removed,
                    text: text.to_string(),
                    old_number: Some(old.start + slot + 1),
                    new_number: None,
                    changed,
                });
            }
            if slot < new.len() {
                let text = self.new[new.start + slot];
                let changed = if slot < paired {
                    changed_ranges(self.old[old.start + slot], text)
                } else {
                    Vec::new()
                };
                self.push(Line {
                    kind: LineKind::Added,
                    text: text.to_string(),
                    old_number: None,
                    new_number: Some(new.start + slot + 1),
                    changed,
                });
            }
        }
        self.following = self.context;
    }

    fn finish(self) -> Vec<Line> {
        self.rows
    }
}

/// Byte ranges of `old` that differ from `new`, using a common-prefix and
/// common-suffix trim on characters. Empty when the whole line changed.
fn changed_ranges(old: &str, new: &str) -> Vec<(usize, usize)> {
    let old_chars: Vec<(usize, char)> = old.char_indices().collect();
    let new_chars: Vec<(usize, char)> = new.char_indices().collect();
    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix].1 == new_chars[prefix].1
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_chars.len() - prefix
        && suffix < new_chars.len() - prefix
        && old_chars[old_chars.len() - 1 - suffix].1 == new_chars[new_chars.len() - 1 - suffix].1
    {
        suffix += 1;
    }
    let start = old_chars
        .get(prefix)
        .map(|(byte, _)| *byte)
        .unwrap_or(old.len());
    let end = old_chars
        .get(old_chars.len() - suffix)
        .map(|(byte, _)| *byte)
        .unwrap_or(old.len());
    if start >= end || (prefix == 0 && suffix == 0) {
        Vec::new()
    } else {
        vec![(start, end)]
    }
}

/// A code diff: numbered rows plus the metadata a header needs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Diff {
    /// Lines in display order, including marker rows for elisions.
    pub lines: Vec<Line>,
    /// Whether the rows were cut short by the row budget.
    pub truncated: bool,
}

/// Default cap on rows, so a huge file cannot allocate an unbounded model.
pub const DEFAULT_MAX_LINES: usize = 400;
/// Default context rows kept around each change.
pub const DEFAULT_CONTEXT: usize = 3;

impl Diff {
    /// Build a diff between two texts. `context` rows around each change are
    /// kept, and the model stops after `max_lines` rows.
    pub fn between(old: &str, new: &str, context: usize, max_lines: usize) -> Self {
        let old_lines = split_lines(old);
        let new_lines = split_lines(new);
        let old_refs: Vec<&str> = old_lines.iter().map(String::as_str).collect();
        let new_refs: Vec<&str> = new_lines.iter().map(String::as_str).collect();
        let ops = algorithm::diff(&old_refs, &new_refs);
        let max_lines = max_lines.max(1);
        let mut builder = Builder::new(&old_refs, &new_refs, context, max_lines + 1);
        let mut index = 0;
        while index < ops.len() && !builder.full() {
            match ops[index] {
                algorithm::Op::Equal { old, new } => {
                    builder.context(old, new);
                    index += 1;
                }
                _ => {
                    let start = index;
                    let (mut old_start, mut new_start) = (usize::MAX, usize::MAX);
                    while index < ops.len() && !matches!(ops[index], algorithm::Op::Equal { .. }) {
                        match ops[index] {
                            algorithm::Op::Delete { old } => old_start = old_start.min(old),
                            algorithm::Op::Insert { new } => new_start = new_start.min(new),
                            _ => {}
                        }
                        index += 1;
                    }
                    let old_start = old_start.min(old_refs.len());
                    let new_start = new_start.min(new_refs.len());
                    let old_end = ops[start..index]
                        .iter()
                        .filter_map(|op| match op {
                            algorithm::Op::Delete { old } => Some(old + 1),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(old_start);
                    let new_end = ops[start..index]
                        .iter()
                        .filter_map(|op| match op {
                            algorithm::Op::Insert { new } => Some(new + 1),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(new_start);
                    builder.change(old_start..old_end, new_start..new_end);
                }
            }
        }
        let truncated = builder.full();
        let mut rows = builder.finish();
        if truncated {
            rows.truncate(max_lines.saturating_sub(1));
            rows.push(Line::marker("⋯ diff truncated"));
        }
        Self {
            lines: rows,
            truncated,
        }
    }

    /// Build a diff from rows the caller already produced (for example from
    /// a structured edit payload), applying the same row budget.
    pub fn from_lines(lines: Vec<Line>, max_lines: usize) -> Self {
        let max_lines = max_lines.max(1);
        let mut lines = lines;
        let truncated = lines.len() > max_lines;
        if truncated {
            lines.truncate(max_lines.saturating_sub(1));
            lines.push(Line::marker("⋯ diff truncated"));
        }
        Self { lines, truncated }
    }

    /// Rows the layout needs, counting a split layout pairwise.
    pub fn rows(&self, mode: DiffMode) -> usize {
        match mode {
            DiffMode::Unified => self.lines.len(),
            DiffMode::Split => self.split_rows().len(),
        }
    }

    /// Pair each old row with its new row for a side-by-side layout.
    /// Removed and added runs are zipped in order, so an unrelated removal
    /// never lands next to an unrelated addition from another hunk.
    pub fn split_rows(&self) -> Vec<SplitRow<'_>> {
        let mut rows = Vec::new();
        let mut index = 0;
        while index < self.lines.len() {
            let line = &self.lines[index];
            if line.kind != LineKind::Removed && line.kind != LineKind::Added {
                rows.push(SplitRow {
                    old: Some(line),
                    new: Some(line),
                });
                index += 1;
                continue;
            }
            let start = index;
            while index < self.lines.len()
                && matches!(self.lines[index].kind, LineKind::Removed | LineKind::Added)
            {
                index += 1;
            }
            let run = &self.lines[start..index];
            let removed: Vec<_> = run
                .iter()
                .filter(|line| line.kind == LineKind::Removed)
                .collect();
            let added: Vec<_> = run
                .iter()
                .filter(|line| line.kind == LineKind::Added)
                .collect();
            for slot in 0..removed.len().max(added.len()) {
                rows.push(SplitRow {
                    old: removed.get(slot).copied(),
                    new: added.get(slot).copied(),
                });
            }
        }
        rows
    }

    /// Widest line number, in digits. Zero when no row is numbered.
    pub fn number_width(&self) -> usize {
        self.lines
            .iter()
            .flat_map(|line| [line.old_number, line.new_number])
            .flatten()
            .max()
            .map_or(0, |n| n.ilog10() as usize + 1)
    }

    /// `(removed, added)` counts for the header.
    pub fn counts(&self) -> (usize, usize) {
        let mut removed = 0;
        let mut added = 0;
        for line in &self.lines {
            match line.kind {
                LineKind::Removed => removed += 1,
                LineKind::Added => added += 1,
                _ => {}
            }
        }
        (removed, added)
    }

    /// Whether the diff has no real change.
    pub fn is_empty(&self) -> bool {
        self.counts() == (0, 0)
    }
}

/// One row of a side-by-side layout: the old cell and the new cell.
#[derive(Debug, Clone, Copy)]
pub struct SplitRow<'a> {
    /// Left cell content.
    pub old: Option<&'a Line>,
    /// Right cell content.
    pub new: Option<&'a Line>,
}

/// Split into lines without terminators. A trailing newline does not create
/// an extra empty line, so numbers match editors.
fn split_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// Knobs for the view; the styles themselves come from the node's common
/// style rules.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiffOptions {
    /// How the diff is laid out. Default [`DiffMode::Unified`].
    pub mode: DiffMode,
    /// Context rows around each change. Default [`DEFAULT_CONTEXT`].
    pub context: usize,
    /// Row budget for the model. Default [`DEFAULT_MAX_LINES`].
    pub max_lines: usize,
    /// Label shown in the header, usually the file path.
    pub title: String,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            mode: DiffMode::Unified,
            context: DEFAULT_CONTEXT,
            max_lines: DEFAULT_MAX_LINES,
            title: String::new(),
        }
    }
}

/// Public state of the diff view: the scroll offset and the row count seen
/// at the last render.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiffState {
    /// Offset of the first visible row.
    pub offset: usize,
    /// Total rows at the last render, for host scrollbars.
    pub rows: usize,
}

/// A scrollable code diff view.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiffView {
    /// The diff model.
    pub diff: Diff,
    /// Layout and sizing knobs.
    pub options: DiffOptions,
    /// Public state: scroll offset and row count.
    pub state: DiffState,
}

impl DiffView {
    /// A view over an already-built diff.
    pub fn new(diff: Diff) -> Self {
        Self {
            diff,
            options: DiffOptions::default(),
            state: DiffState::default(),
        }
    }

    /// Build the model between two texts and wrap it in a view.
    pub fn between(old: &str, new: &str) -> Self {
        Self::new(Diff::between(old, new, DEFAULT_CONTEXT, DEFAULT_MAX_LINES))
    }

    /// Set the layout.
    pub fn with_mode(mut self, mode: DiffMode) -> Self {
        self.options.mode = mode;
        self
    }

    /// Set the header label.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.options.title = title.into();
        self
    }

    /// Set the row budget.
    pub fn with_max_lines(mut self, max_lines: usize) -> Self {
        self.options.max_lines = max_lines;
        self
    }

    /// Replace the model and reset the scroll.
    pub fn set_diff(&mut self, diff: Diff) {
        self.diff = diff;
        self.state.offset = 0;
    }

    /// Scroll by `delta` rows, clamped to the model.
    pub fn scroll(&mut self, delta: isize) {
        let rows = self.diff.rows(self.options.mode);
        let offset = self.state.offset.saturating_add_signed(delta);
        self.state.offset = offset.min(rows.saturating_sub(1));
    }

    /// Flip between unified and split.
    pub fn toggle_mode(&mut self) {
        self.options.mode = self.options.mode.next();
    }
}

terminalui_core::view_kind!(DiffView => "diff");
terminalui_core::impl_style_capabilities!(DiffView: Surface, Text, Scroll);

impl View for DiffView {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn outline(&self) -> Option<String> {
        let (removed, added) = self.diff.counts();
        Some(format!(
            "mode={}, removed={removed}, added={added}, rows={}",
            self.options.mode.label(),
            self.diff.lines.len()
        ))
    }

    fn measure(&self) -> Option<(u16, u16)> {
        let header = u16::from(!self.options.title.is_empty());
        Some((0, self.diff.rows(self.options.mode) as u16 + header))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        if area.width < 4 || area.height == 0 {
            return;
        }
        let rules = cx.resolved_styles();
        let color = |kind: fn(&terminalui_core::Style) -> Option<&terminalui_core::StyleColor>,
                     fallback: Color| {
            rules
                .iter()
                .rev()
                .find_map(|rule| kind(rule))
                .map(|color| color.resolve(theme))
                .unwrap_or(fallback)
        };
        let added = color(
            |rule| match rule {
                terminalui_core::Style::Positive(value) | terminalui_core::Style::Done(value) => {
                    Some(value)
                }
                _ => None,
            },
            theme.success,
        );
        let removed = color(
            |rule| match rule {
                terminalui_core::Style::Negative(value) | terminalui_core::Style::Failed(value) => {
                    Some(value)
                }
                _ => None,
            },
            theme.destructive,
        );
        let gutter = color(
            |rule| match rule {
                terminalui_core::Style::Muted(value) => Some(value),
                _ => None,
            },
            theme.muted,
        );
        let surface = color(
            |rule| match rule {
                terminalui_core::Style::Background(value) => Some(value),
                _ => None,
            },
            theme.background,
        );
        let marker = color(
            |rule| match rule {
                terminalui_core::Style::Accent(value) => Some(value),
                _ => None,
            },
            theme.accent,
        );

        let mut y = area.y;
        let bottom = area.y + area.height;
        if !self.options.title.is_empty() && y < bottom {
            paint_header(
                buf,
                Rect::new(area.x, y, area.width, 1),
                &self.options.title,
                self.diff.counts(),
                self.diff.truncated,
                removed,
                added,
                gutter,
            );
            y += 1;
        }
        let body = Rect::new(area.x, y, area.width, bottom.saturating_sub(y));
        if body.height == 0 {
            return;
        }
        let rows = self.diff.rows(self.options.mode);
        self.state.rows = rows;
        self.state.offset = self
            .state
            .offset
            .min(rows.saturating_sub(body.height as usize));
        let palette = Palette {
            added,
            removed,
            gutter,
            surface,
            marker,
        };
        match self.options.mode {
            DiffMode::Unified => paint_unified(buf, body, &self.diff, self.state.offset, &palette),
            DiffMode::Split => paint_split(buf, body, &self.diff, self.state.offset, &palette),
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let InputEvent::Key(key) = event else {
            return Outcome::Ignored;
        };
        if key.kind != crossterm::event::KeyEventKind::Press || !cx.is_focused() {
            return Outcome::Ignored;
        }
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Down => {
                self.scroll(1);
                Outcome::Consumed
            }
            KeyCode::Up => {
                self.scroll(-1);
                Outcome::Consumed
            }
            KeyCode::PageDown => {
                self.scroll(10);
                Outcome::Consumed
            }
            KeyCode::PageUp => {
                self.scroll(-10);
                Outcome::Consumed
            }
            KeyCode::Home => {
                self.state.offset = 0;
                Outcome::Consumed
            }
            KeyCode::End => {
                self.state.offset = self.diff.rows(self.options.mode).saturating_sub(1);
                Outcome::Consumed
            }
            KeyCode::Char('t') => {
                self.toggle_mode();
                Outcome::Consumed
            }
            _ => Outcome::Ignored,
        }
    }

    fn focusable(&self) -> bool {
        true
    }
}

struct Palette {
    added: Color,
    removed: Color,
    gutter: Color,
    surface: Color,
    marker: Color,
}

#[allow(clippy::too_many_arguments)]
fn paint_header(
    buf: &mut Buffer,
    area: Rect,
    title: &str,
    counts: (usize, usize),
    truncated: bool,
    removed: Color,
    added: Color,
    gutter: Color,
) {
    let (removed_count, added_count) = counts;
    let cut = if truncated { " · truncated" } else { "" };
    // The counts first, each in its own color, then the rest of the header:
    // writing the whole summary in the gutter color and painting the counts
    // over it left the title in the wrong color past the shorter count.
    let minus = format!("−{removed_count}");
    let plus = format!("+{added_count}");
    let tail = format!("{cut}  {title}");
    let bold = Modifier::BOLD;
    let mut x = area.x;
    for (text, color) in [
        (minus.as_str(), removed),
        (" ", gutter),
        (plus.as_str(), added),
        (tail.as_str(), gutter),
    ] {
        if x >= area.right() {
            break;
        }
        let room = usize::from(area.right() - x);
        buf.set_stringn(
            x,
            area.y,
            text,
            room,
            CellStyle::default().fg(color).add_modifier(bold),
        );
        x = x.saturating_add(u16::try_from(text.chars().count()).unwrap_or(u16::MAX));
    }
}

fn paint_unified(buf: &mut Buffer, area: Rect, diff: &Diff, offset: usize, palette: &Palette) {
    let digits = diff.number_width();
    let mut y = area.y;
    for line in diff.lines.iter().skip(offset) {
        if y >= area.y + area.height {
            return;
        }
        let row = Rect::new(area.x, y, area.width, 1);
        if line.kind == LineKind::Marker {
            buf.set_stringn(
                row.x,
                row.y,
                &line.text,
                row.width as usize,
                CellStyle::default()
                    .fg(palette.marker)
                    .add_modifier(Modifier::ITALIC),
            );
        } else {
            let numbers = format!(
                "{} {} ",
                number(line.old_number, digits),
                number(line.new_number, digits)
            );
            paint_line(buf, row, line, &numbers, palette);
        }
        y += 1;
    }
}

fn paint_split(buf: &mut Buffer, area: Rect, diff: &Diff, offset: usize, palette: &Palette) {
    let digits = diff.number_width();
    let half = area.width.saturating_sub(1) / 2;
    let right_width = area.width.saturating_sub(half + 1);
    let rows = diff.split_rows();
    let mut y = area.y;
    for row in rows.iter().skip(offset) {
        if y >= area.y + area.height {
            return;
        }
        let left = Rect::new(area.x, y, half, 1);
        let divider = Rect::new(area.x + half, y, 1, 1);
        let right = Rect::new(area.x + half + 1, y, right_width, 1);
        if let Some(line) = row.old {
            if line.kind == LineKind::Marker {
                buf.set_stringn(
                    left.x,
                    left.y,
                    &line.text,
                    left.width as usize,
                    CellStyle::default()
                        .fg(palette.marker)
                        .add_modifier(Modifier::ITALIC),
                );
            } else {
                let numbers = format!("{} ", number(line.old_number, digits));
                paint_line(buf, left, line, &numbers, palette);
            }
        }
        buf.set_stringn(
            divider.x,
            divider.y,
            "│",
            1,
            CellStyle::default().fg(palette.gutter),
        );
        if let Some(line) = row.new {
            if line.kind != LineKind::Marker {
                let numbers = format!("{} ", number(line.new_number, digits));
                paint_line(buf, right, line, &numbers, palette);
            }
        }
        y += 1;
    }
}

fn number(value: Option<usize>, digits: usize) -> String {
    match value {
        Some(value) => format!("{value:>digits$}"),
        None => " ".repeat(digits),
    }
}

fn kind_color(kind: LineKind, palette: &Palette) -> (char, Color) {
    match kind {
        LineKind::Context => (' ', palette.gutter),
        LineKind::Removed => ('−', palette.removed),
        LineKind::Added => ('+', palette.added),
        LineKind::Marker => ('⋯', palette.marker),
    }
}

/// Paint one numbered row: gutter, sign and text, with changed ranges
/// emphasized on top of the line color.
fn paint_line(buf: &mut Buffer, area: Rect, line: &Line, numbers: &str, palette: &Palette) {
    let (sign, color) = kind_color(line.kind, palette);
    let gutter_width = numbers.chars().count() as u16;
    let gutter = if gutter_width + 3 < area.width {
        gutter_width
    } else {
        0
    };
    let base = CellStyle::default().fg(color).bg(palette.surface);
    if gutter > 0 {
        buf.set_stringn(
            area.x,
            area.y,
            numbers,
            usize::from(gutter),
            CellStyle::default().fg(palette.gutter).bg(palette.surface),
        );
    }
    let sign_offset = if gutter == 0 { 0 } else { gutter + 1 };
    if sign_offset < area.width {
        buf.set_stringn(area.x + sign_offset, area.y, sign.to_string(), 1, base);
    }
    let text_offset = sign_offset + 2;
    if text_offset >= area.width {
        return;
    }
    let mut x = area.x + text_offset;
    let mut remaining = area.width.saturating_sub(text_offset);
    let mut byte = 0;
    for ch in line.text.chars() {
        if remaining == 0 {
            break;
        }
        let start = byte;
        byte += ch.len_utf8();
        let changed = line
            .changed
            .iter()
            .any(|(from, to)| start < *to && byte > *from);
        let (text, width) = if ch == '\t' {
            ("    ".to_string(), 4u16)
        } else if ch.is_control() {
            ("�".to_string(), 1)
        } else {
            (
                ch.to_string(),
                unicode_width::UnicodeWidthChar::width(ch)
                    .unwrap_or(0)
                    .max(1) as u16,
            )
        };
        let mut style = base;
        if changed {
            style = style.bg(palette.marker).add_modifier(Modifier::BOLD);
        }
        buf.set_stringn(x, area.y, &text, remaining as usize, style);
        x += width.min(remaining);
        remaining = remaining.saturating_sub(width);
    }
}

#[cfg(test)]
mod tests;
