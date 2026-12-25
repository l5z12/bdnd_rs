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
