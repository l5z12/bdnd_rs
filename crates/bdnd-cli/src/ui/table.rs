//! Styled Unicode table builder backed by `comfy-table`.

use crate::ui::theme::colors_enabled;
use comfy_table::{Attribute, Cell, CellAlignment, Color, ContentArrangement, Table, presets};

/// Construct a styled table with rounded UTF-8 borders (or plain ASCII/clean style when
/// colors are disabled).
pub fn styled_table(headers: &[&str]) -> Table {
    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    table.load_style(presets::UTF8_FULL_CONDENSED.with_rounded_corners());
    if colors_enabled() {
        table.set_header(
            headers
                .iter()
                .map(|h| Cell::new(*h).fg(Color::Cyan).add_attribute(Attribute::Bold)),
        );
    } else {
        table.set_header(headers.iter().copied());
    }
    table
}

/// Create a right-aligned table cell for numeric/size columns.
pub fn right_cell(text: impl ToString) -> Cell {
    Cell::new(text).set_alignment(CellAlignment::Right)
}

fn styled_cell_with(text: impl ToString, color: Color, bold: bool, styled: bool) -> Cell {
    let mut cell = Cell::new(text);
    if styled {
        cell = cell.fg(color);
        if bold {
            cell = cell.add_attribute(Attribute::Bold);
        }
    }
    cell
}

/// Create a cyan bold cell when ANSI colors are enabled.
pub fn accent_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::Cyan, true, colors_enabled())
}

/// Create a muted (dark grey) cell when ANSI colors are enabled.
pub fn muted_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::DarkGrey, false, colors_enabled())
}

/// Create a right-aligned muted (dark grey) cell when ANSI colors are enabled.
pub fn right_muted_cell(text: impl ToString) -> Cell {
    muted_cell(text).set_alignment(CellAlignment::Right)
}

/// Create a green bold cell when ANSI colors are enabled.
pub fn success_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::Green, true, colors_enabled())
}

/// Create a red bold cell when ANSI colors are enabled.
pub fn error_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::Red, true, colors_enabled())
}

/// Create a yellow bold cell when ANSI colors are enabled.
pub fn warn_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::Yellow, true, colors_enabled())
}

/// Create a cyan cell when ANSI colors are enabled.
pub fn info_cell(text: impl ToString) -> Cell {
    styled_cell_with(text, Color::Cyan, false, colors_enabled())
}

/// Create a styled `"DIR"` badge cell.
pub fn dir_badge_cell() -> Cell {
    accent_cell("DIR")
}

/// Create a styled `"FILE"` badge cell.
pub fn file_badge_cell() -> Cell {
    muted_cell("FILE")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::visible_width;

    fn separator_columns(line: &str) -> Vec<usize> {
        let mut cols = Vec::new();
        let mut col = 0usize;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\x1b' && chars.peek() == Some(&'[') {
                chars.next();
                for esc in chars.by_ref() {
                    if ('@'..='~').contains(&esc) {
                        break;
                    }
                }
                continue;
            }
            if matches!(c, '│' | '┆' | '┼' | '┬' | '┴' | '├' | '┤' | '╪') {
                cols.push(col);
            }
            col += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        }
        cols
    }

    #[test]
    fn test_styled_table_aligns_with_colors_and_cjk() {
        let mut table = Table::new();
        table.set_content_arrangement(ContentArrangement::Dynamic);
        table.load_style(presets::UTF8_FULL_CONDENSED.with_rounded_corners());
        table.enforce_styling();
        table.set_header(
            ["TYPE", "NAME / PATH", "SIZE", "MODIFIED", "FS_ID"]
                .into_iter()
                .map(|h| Cell::new(h).fg(Color::Cyan).add_attribute(Attribute::Bold)),
        );
        table.add_row(vec![
            styled_cell_with("DIR", Color::Cyan, true, true),
            styled_cell_with("/易语言/", Color::Cyan, true, true),
            styled_cell_with("-", Color::DarkGrey, false, true).set_alignment(CellAlignment::Right),
            Cell::new("2024-07-20 18:03"),
            right_cell(877_331_419_598_592u64),
        ]);
        let rendered = table.to_string();
        let lines: Vec<&str> = rendered.lines().collect();
        let widths: Vec<usize> = lines.iter().map(|l| visible_width(l)).collect();
        assert!(
            widths.iter().all(|&w| w == widths[0]),
            "widths={widths:?}\n{rendered}"
        );
        let header_seps = separator_columns(lines[1]);
        let data_seps = separator_columns(lines[3]);
        assert_eq!(
            header_seps, data_seps,
            "header/data column separators mismatch:\n{rendered}"
        );
    }
}
