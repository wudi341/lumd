//! Prefer a grid, falling back to labelled fields when columns would be too small.
use pulldown_cmark::Alignment;

use crate::layout::{Line, Text};
use crate::style::{Ink, Theme};

pub struct Table {
    pub align: Vec<Alignment>,
    pub rows: Vec<Vec<Text>>, // first row contains headings
}

impl Table {
    pub fn lines(&self, width: usize, theme: Theme) -> impl Iterator<Item = String> + '_ {
        let widths = self.grid_widths(width);
        let header = self.rows.first().map_or(&[][..], Vec::as_slice);
        // Don't expand a long, possibly zero-width label for every record.
        // A single numbered legend keeps the cost linear in the input size.
        let numbered = widths.is_none()
            && (self.rows.iter().any(|row| row.len() < header.len())
                || header
                    .iter()
                    .any(|name| name.is_empty() || name.byte_len() > 64 || name.width() > width));
        self.rows.iter().enumerate().flat_map(move |(index, row)| {
            if let Some(widths) = &widths {
                self.grid_row(index, row, widths, theme)
            } else if self.rows.len() == 1 {
                row.iter()
                    .flat_map(|cell| cell.wrap(width, theme, false))
                    .map(|line| line.text)
                    .collect()
            } else if numbered {
                fields(row, None, index > 0, width, theme)
            } else if index == 0 {
                Vec::new()
            } else {
                fields(row, Some(header), index > 1, width, theme)
            }
        })
    }

    fn grid_widths(&self, width: usize) -> Option<Vec<usize>> {
        let columns = self.align.len();
        let separators = 3 * columns.saturating_sub(1);
        if columns == 0 || width < columns * 4 + separators {
            return None;
        }
        let mut budget = width - separators;
        let mut widths = vec![2; columns];
        for row in &self.rows {
            for (w, cell) in widths.iter_mut().zip(row) {
                *w = (*w).max(cell.width());
            }
        }
        // Short columns take only what they need. Share the rest among longer ones.
        let mut indices: Vec<_> = (0..columns).collect();
        indices.sort_by_key(|&i| widths[i]);
        for (n, i) in indices.into_iter().enumerate() {
            widths[i] = widths[i].min(budget / (columns - n));
            budget -= widths[i];
        }
        // A tall cell beside a very wide one can generate megabytes of
        // padding from a tiny input. Prefer fields for disproportionate grids.
        let mut content = 0usize;
        let mut height = 0usize;
        for row in &self.rows {
            let mut tallest = 1;
            for (cell, &w) in row.iter().zip(&widths) {
                if cell.widest_glyph() > w {
                    return None;
                }
                content += cell.byte_len() + 1;
                tallest = tallest.max(cell.estimated_rows(w));
            }
            height += tallest;
        }
        if height.saturating_mul(width - budget) > content.saturating_mul(32) {
            return None;
        }
        Some(widths)
    }

    fn grid_row(&self, index: usize, row: &[Text], widths: &[usize], theme: Theme) -> Vec<String> {
        let cells: Vec<_> = row
            .iter()
            .zip(widths)
            .map(|(text, &w)| text.wrap(w, theme, false))
            .collect();
        let height = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut result = Vec::with_capacity(height + 1);
        let separator = theme.paint(Ink::Marker, "│");
        for i in 0..height {
            let mut line = String::new();
            for (j, &w) in widths.iter().enumerate() {
                let empty = Line::default();
                let cell = cells.get(j).and_then(|c| c.get(i)).unwrap_or(&empty);
                let last = j + 1 == widths.len();
                if j > 0 {
                    line.push(' ');
                    line.push_str(&separator);
                    if last && cell.text.is_empty() {
                        break;
                    }
                    line.push(' ');
                }
                let padding = w.saturating_sub(cell.width);
                let left = match self.align[j] {
                    Alignment::Right => padding,
                    Alignment::Center => padding / 2,
                    _ => 0,
                };
                line.push_str(&" ".repeat(left));
                line.push_str(&cell.text);
                if !last {
                    line.push_str(&" ".repeat(padding - left));
                }
            }
            result.push(line);
        }
        if index == 0 {
            let rule = widths
                .iter()
                .map(|&w| "─".repeat(w))
                .collect::<Vec<_>>()
                .join("─┼─");
            result.push(theme.paint(Ink::Marker, &rule));
        }
        result
    }
}

fn fields(
    row: &[Text],
    header: Option<&[Text]>,
    separator: bool,
    width: usize,
    theme: Theme,
) -> Vec<String> {
    let mut result = Vec::new();
    if separator {
        result.push(theme.paint(Ink::Marker, &"─".repeat(width.min(80))));
    }
    for (column, value) in row.iter().enumerate() {
        let mut field = Text::default();
        match header {
            Some(names) => {
                field.append(&names[column]);
                field.push(": ", Ink::Marker);
            }
            None => field.push(&format!("{}: ", column + 1), Ink::Marker),
        }
        field.append(value);
        result.extend(
            field
                .wrap(width, theme, false)
                .into_iter()
                .map(|line| line.text),
        );
    }
    result
}
