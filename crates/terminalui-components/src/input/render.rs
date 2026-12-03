//! Painting logic for the input: chrome, text, selection highlight and the
//! configurable caret.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use terminalui_animations::lerp_color;
use terminalui_core::theme::Theme;
use terminalui_core::Context;

use super::super::cursor::{Caret, CursorShape};
use super::Input;

use super::super::chrome::{draw_box, Border, Chrome, Padding};
use super::super::layout::{row, Align};
use super::super::scroll::{render_scrollbar, Scroll};

pub(super) fn paint(
    input: &mut Input,
    area: Rect,
    buf: &mut Buffer,
    cx: &mut Context,
    theme: &Theme,
) {
    let focused = cx.is_focused();
    if area.width == 0 || area.height == 0 {
        return;
    }
    let cursor_color = cx
        .resolved_styles()
        .iter()
        .rev()
        .find_map(|rule| match rule {
            terminalui_core::Style::Accent(color) => Some(color.resolve(theme)),
            _ => None,
        })
        .unwrap_or(theme.accent);
    let dimmed = cx.is_interaction_blocked();
    let default_fg = if dimmed {
        theme.muted
    } else {
        theme.foreground
    };
    let text_color = cx
        .resolved_styles()
        .iter()
        .rev()
        .find_map(|rule| match rule {
            terminalui_core::Style::Foreground(color) => Some(color.resolve(theme)),
            _ => None,
        })
        .unwrap_or(default_fg);

    let chrome = input_chrome(cx, theme, focused);
    let inner = draw_box(buf, area, &chrome, theme);
    input.state.view_height = inner.height.max(1) as usize;
    input.state.view_width = inner.width.max(1) as usize;

    let padding_x = 1u16;
    let text_y = inner.y + inner.height / 2;
    let max_text = inner.width.saturating_sub(padding_x + 1) as usize;
    let value = &input.state.value;
    let caret = Caret::resolve(cx);

    if value.is_empty() {
        let rect = Rect::new(inner.x + 1, text_y, inner.width.saturating_sub(2), 1);
        row(&mut input.placeholder, rect, Align::Left, 1, buf, cx, theme);
        if focused {
            let caret_y = if input.multiline { inner.y } else { text_y };
            draw_caret(
                input,
                buf,
                CaretArgs {
                    x: inner.x + 1,
                    y: caret_y,
                    cell_selected: false,
                    theme,
                    accent: cursor_color,
                    text_color,
                    caret: &caret,
                },
            );
        }
        return;
    }

    let selected_style = Style::default().bg(theme.primary).fg(theme.background);
    if input.multiline {
        paint_multiline(
            input,
            cx,
            inner,
            max_text,
            buf,
            theme,
            text_color,
            cursor_color,
            focused,
            selected_style,
            &caret,
        );
    } else {
        paint_single_line(
            input,
            inner,
            max_text,
            text_y,
            buf,
            theme,
            text_color,
            cursor_color,
            focused,
            selected_style,
            &caret,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_single_line(
    input: &mut Input,
    inner: Rect,
    max_text: usize,
    text_y: u16,
    buf: &mut Buffer,
    theme: &Theme,
    text_color: Color,
    cursor_color: Color,
    focused: bool,
    selected_style: Style,
    caret: &Caret,
) {
    let chars: Vec<char> = input.state.value.chars().collect();
    let cursor_col = input.cursor_line_col().1;
    let max_scroll = chars.len().saturating_sub(max_text);
    let scroll = if cursor_col >= max_text {
        cursor_col - max_text + 1
    } else if cursor_col < input.state.scroll_x {
        cursor_col
    } else {
        input.state.scroll_x.min(max_scroll)
    };
    input.state.scroll_x = scroll;
    let selection = input.selection();
    let padding_x = 1u16;
    for (visible, index) in (scroll..chars.len()).take(max_text).enumerate() {
        let x = inner.x + padding_x + visible as u16;
        let selected = selection.is_some_and(|(start, end)| start <= index && index < end);
        paint_cell(
            buf,
            x,
            text_y,
            chars[index],
            selected,
            text_color,
            selected_style,
        );
    }
    if !focused {
        return;
    }
    let max_cursor_x = inner.x + inner.width.saturating_sub(1);
    let visible_col = cursor_col.saturating_sub(scroll);
    let cursor_x = (inner.x + padding_x + visible_col as u16).min(max_cursor_x);
    let cell_selected =
        selection.is_some_and(|(start, end)| start <= cursor_col && cursor_col < end);
    draw_caret(
        input,
        buf,
        CaretArgs {
            x: cursor_x,
            y: text_y,
            cell_selected,
            theme,
            accent: cursor_color,
            text_color,
            caret,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_multiline(
    input: &mut Input,
    cx: &Context,
    inner: Rect,
    max_text: usize,
    buf: &mut Buffer,
    theme: &Theme,
    text_color: Color,
    cursor_color: Color,
    focused: bool,
    selected_style: Style,
    caret: &Caret,
) {
    let inner_height = inner.height as usize;
    let rows = super::wrap::visual_rows(&input.state.value, max_text);
    let start = input.state.scroll.min(rows.len().saturating_sub(1));
    let selection = input.selection();

    for (index, row) in rows.iter().enumerate().skip(start) {
        let y = inner.y + (index - start) as u16;
        if y >= inner.y + inner.height {
            break;
        }
        for (visible, ch) in row.text.chars().enumerate() {
            let x = inner.x + 1 + visible as u16;
            let global = row.global + visible;
            let selected = selection.is_some_and(|(from, to)| from <= global && global < to);
            paint_cell(buf, x, y, ch, selected, text_color, selected_style);
        }
    }
    let mut scrollbar = Scroll::new(inner_height, rows.len());
    scrollbar.offset = input.state.scroll;
    render_scrollbar(
        buf,
        inner,
        &super::super::scroll::ScrollbarStyle::from_styles(cx.styles(), theme),
        theme,
        &scrollbar,
    );

    if !focused {
        return;
    }
    let (row_index, column) = super::wrap::visual_cursor(&rows, max_text, input.state.cursor);
    if (start..start + inner_height).contains(&row_index) {
        let y = inner.y + (row_index - start) as u16;
        let cursor_x = (inner.x + 1 + u16::try_from(column).unwrap_or(u16::MAX))
            .min(inner.x + inner.width.saturating_sub(1));
        let global = rows[row_index].global + column;
        let cell_selected = selection.is_some_and(|(from, to)| from <= global && global < to);
        draw_caret(
            input,
            buf,
            CaretArgs {
                x: cursor_x,
                y,
                cell_selected,
                theme,
                accent: cursor_color,
                text_color,
                caret,
            },
        );
    }
}

// Resolve the box chrome from the common style rules: background, border
// (plain by default when a border is configured) and radius.
fn input_chrome(cx: &Context, theme: &Theme, focused: bool) -> Chrome {
    let rules = cx.resolved_styles();
    let mut chrome = Chrome::transparent();
    for rule in rules {
        match rule {
            terminalui_core::Style::Background(color) => {
                chrome.background = Some(color.resolve(theme));
            }
            terminalui_core::Style::Border {
                color,
                kind,
                radius,
            } => {
                chrome.border = match kind {
                    terminalui_core::BorderKind::None => None,
                    _ => Some(Border {
                        color: color
                            .as_ref()
                            .map(|color| color.resolve(theme))
                            .or(if focused { Some(theme.accent) } else { None }),
                        radius: match radius {
                            terminalui_core::CornerRadius::None => {
                                super::super::chrome::Radius::None
                            }
                            _ => super::super::chrome::Radius::Small,
                        },
                        ..Border::default()
                    }),
                };
            }
            terminalui_core::Style::Radius(radius) => {
                chrome.radius = match radius {
                    terminalui_core::CornerRadius::None => super::super::chrome::Radius::None,
                    _ => super::super::chrome::Radius::Small,
                };
            }
            terminalui_core::Style::Padding {
                horizontal,
                vertical,
            } => {
                chrome.padding = Padding {
                    horizontal: (*horizontal).clamp(0, u16::MAX as i64) as u16,
                    vertical: (*vertical).clamp(0, u16::MAX as i64) as u16,
                };
            }
            _ => {}
        }
    }
    chrome
}

fn paint_cell(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    character: char,
    selected: bool,
    text_color: Color,
    selected_style: Style,
) {
    if let Some(cell) = buf.cell_mut((x, y)) {
        cell.set_symbol(character.to_string().as_str());
        if selected {
            cell.set_style(selected_style);
        } else {
            cell.set_fg(text_color);
        }
    }
}

struct CaretArgs<'a> {
    x: u16,
    y: u16,
    cell_selected: bool,
    theme: &'a Theme,
    accent: Color,
    text_color: Color,
    caret: &'a Caret,
}

fn draw_caret(input: &Input, buf: &mut Buffer, args: CaretArgs<'_>) {
    let style = args.caret;
    let visibility = style.visibility(&input.blink, input.blink_on);
    let background = if args.cell_selected {
        args.theme.primary
    } else {
        args.theme.background
    };
    let Some(cell) = buf.cell_mut((args.x, args.y)) else {
        return;
    };
    match style.shape {
        CursorShape::Block => {
            cell.set_bg(lerp_color(background, args.accent, visibility));
        }
        CursorShape::Underline => {
            let underline = lerp_color(background, args.accent, visibility);
            cell.set_style(
                Style::default()
                    .underline_color(underline)
                    .add_modifier(Modifier::UNDERLINED),
            );
        }
        CursorShape::Line => {
            let fg = lerp_color(args.text_color, args.accent, visibility);
            cell.set_symbol("▏");
            cell.set_fg(fg);
        }
    }
}
