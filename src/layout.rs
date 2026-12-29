//! Measure text before applying ANSI. Marks are byte offsets, widths are cells.
use unicode_linebreak::linebreaks;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::style::{Ink, Theme};

#[derive(Debug, Default)]
pub struct Text {
    raw: String,
    marks: Vec<(usize, Ink)>,
}

#[derive(Debug, Default)]
pub struct Line {
    pub text: String,
    pub width: usize,
}

fn clean(c: char) -> char {
    if c.is_control() { '�' } else { c }
}

/// Used only for plain terminal labels (including untrusted file names).
pub fn clip(label: &str, width: usize) -> String {
    let safe: String = label.chars().map(clean).collect();
    let mut used = 0;
    let result: String = safe
        .graphemes(true)
        .take_while(|g| {
            used += g.width();
            used <= width
        })
        .collect();
    if result.is_empty() && width > 0 && !label.is_empty() {
        return "�".into();
    }
    result
}

impl Text {
    pub fn push(&mut self, value: &str, ink: Ink) {
        if value.is_empty() {
            return;
        }
        if self
            .marks
            .last()
            .is_none_or(|&(_, previous)| previous != ink)
        {
            self.marks.push((self.raw.len(), ink));
        }
        // Entities decoded by the Markdown parser can also contain controls.
        self.raw.extend(value.chars().map(|c| match c {
            '\n' => '\n',
            '\t' => ' ',
            _ => clean(c),
        }));
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    pub fn byte_len(&self) -> usize {
        self.raw.len()
    }

    pub fn estimated_rows(&self, width: usize) -> usize {
        self.raw
            .split('\n')
            .map(|line| line.len().div_ceil(width).max(1))
            .sum()
    }

    pub fn widest_glyph(&self) -> usize {
        self.raw
            .graphemes(true)
            .map(UnicodeWidthStr::width)
            .max()
            .unwrap_or(0)
    }

    pub fn width(&self) -> usize {
        self.raw
            .lines()
            .map(UnicodeWidthStr::width)
            .max()
            .unwrap_or(0)
    }

    pub fn append(&mut self, other: &Text) {
        let start = self.raw.len();
        self.raw.push_str(&other.raw);
        self.marks
            .extend(other.marks.iter().map(|&(i, ink)| (start + i, ink)));
    }

    pub fn wrap(&self, width: usize, theme: Theme, verbatim: bool) -> Vec<Line> {
        let width = width.max(1);
        let mut rows = Vec::new();
        let mut offset = 0;
        let mut marks = self.marks.iter().peekable();
        let mut ink = Ink::Body;
        for physical in self.raw.split('\n') {
            let mut breaks = linebreaks(physical).peekable();
            let mut pending = Vec::new();
            let mut used = 0;
            let mut split = 0;
            let before = rows.len();
            for (index, grapheme) in physical.grapheme_indices(true) {
                while let Some(&(_, next)) = marks.next_if(|&&(pos, _)| pos <= offset + index) {
                    ink = next;
                }
                if !verbatim {
                    while let Some((end, _)) = breaks.next_if(|&(end, _)| end <= index) {
                        if end == index {
                            split = pending.len();
                        }
                    }
                }
                let cells = grapheme.width();
                let (glyph, cells) = if cells > width {
                    ("�", 1)
                } else {
                    (grapheme, cells)
                };
                if used + cells > width {
                    // A space just beyond the edge belongs to the previous word.
                    if !verbatim && discardable(&(glyph, ink)) {
                        emit(&mut rows, &pending, theme, false);
                        pending.clear();
                        used = 0;
                        split = 0;
                        continue;
                    }
                    if split == 0 {
                        split = pending.len();
                    }
                    emit(&mut rows, &pending[..split], theme, verbatim);
                    pending.drain(..split);
                    used = pending.iter().map(|&(g, _)| g.width()).sum();
                    split = 0;
                    // The word kept after a soft break may itself be too wide.
                    if used + cells > width {
                        emit(&mut rows, &pending, theme, verbatim);
                        pending.clear();
                        used = 0;
                    }
                }
                pending.push((glyph, ink));
                used += cells;
            }
            emit(&mut rows, &pending, theme, verbatim);
            if rows.len() == before {
                rows.push(Line::default());
            }
            offset += physical.len() + 1;
        }
        rows
    }
}

// Spaces inside a code span are content, even on a line boundary.
fn discardable(&(glyph, ink): &(&str, Ink)) -> bool {
    glyph == " " && ink != Ink::Code
}

fn emit(rows: &mut Vec<Line>, glyphs: &[(&str, Ink)], theme: Theme, verbatim: bool) {
    let glyphs = if verbatim {
        glyphs
    } else {
        let mut kept = glyphs;
        while kept.first().is_some_and(discardable) {
            kept = &kept[1..];
        }
        while kept.last().is_some_and(discardable) {
            kept = &kept[..kept.len() - 1];
        }
        kept
    };
    if glyphs.is_empty() {
        return;
    }
    let mut line = Line::default();
    for run in glyphs.chunk_by(|a, b| a.1 == b.1) {
        let value: String = run.iter().map(|&(g, _)| g).collect();
        line.width += value.width();
        line.text.push_str(&theme.paint(run[0].1, &value));
    }
    rows.push(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(s: &str, width: usize, code: bool) -> Vec<String> {
        let mut text = Text::default();
        text.push(s, Ink::Body);
        text.wrap(width, Theme::Plain, code)
            .into_iter()
            .map(|l| l.text)
            .collect()
    }

    #[test]
    fn unicode_and_overlong_tokens() {
        assert_eq!(wrap("字e\u{301}👩‍💻🇨🇳", 3, false), ["字e\u{301}", "👩‍💻", "🇨🇳"]);
        assert_eq!(wrap("a abcdefgh", 4, false), ["a", "abcd", "efgh"]);
        assert_eq!(wrap("一a", 1, false), ["�", "a"]);
        assert_eq!(wrap("aa bb cc", 5, false), ["aa bb", "cc"]);
    }

    #[test]
    fn controls_and_labels() {
        assert_eq!(clip("中", 1), "�");
        assert_eq!(clip("中e\u{301}👩‍💻", 4), "中e\u{301}");
        assert_eq!(clip("\x1b\r\n\u{9b}", 5), "����");
        assert_eq!(wrap("   中\n\n x ", 3, true), ["   ", "中", "", " x "]);
    }

    #[test]
    fn style_change_inside_a_cluster_cannot_split_it() {
        let mut text = Text::default();
        text.push("e", Ink::Strong);
        text.push("\u{301}好", Ink::Body);
        let rows = text.wrap(2, Theme::Dark, false);
        assert!(rows[0].text.contains("e\u{301}"));
        assert_eq!(rows[1].text, "好");
    }
}
