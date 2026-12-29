//! Parse once. A resize only changes layout, never parsing or syntax highlighting.
use std::mem;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use unicode_width::UnicodeWidthStr;

use crate::layout::Text;
use crate::style::{self, Ink, Theme};
use crate::table::Table;

pub struct Document {
    blocks: Vec<Block>,
    theme: Theme,
}

pub struct Row {
    pub text: String,
    pub block: usize,
}

struct Block {
    margins: Vec<Margin>,
    gap: bool,
    body: Body,
}

enum Body {
    Prose(Text),
    Code(Vec<Text>),
    Table(Table),
    Rule,
}

impl Document {
    pub fn parse(source: &str, theme: Theme) -> Self {
        let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
        let mut events = Parser::new_ext(source.trim_start_matches('\u{feff}'), options);
        let mut builder = Builder::default();
        let mut numbers = Vec::new();
        while let Some(event) = events.next() {
            match event {
                Event::Start(Tag::List(start)) => {
                    builder.flush();
                    builder.gap = numbers.is_empty();
                    numbers.push(start);
                }
                Event::End(TagEnd::List(_)) => {
                    numbers.pop();
                    builder.gap = numbers.is_empty();
                }
                Event::Start(Tag::Item) => {
                    let label = match numbers.last_mut() {
                        Some(Some(n)) => {
                            let label = format!("{n}. ");
                            *n += 1;
                            label
                        }
                        _ => "• ".into(),
                    };
                    builder.margins.push(Margin::Item(label));
                }
                Event::End(TagEnd::Item) => {
                    builder.flush();
                    if matches!(builder.margins.last(), Some(Margin::Item(_))) {
                        builder.add(Body::Prose(Text::default()));
                    }
                    builder.margins.pop();
                    builder.gap = false;
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    builder.flush();
                    builder.margins.push(Margin::Bar("│ "));
                }
                Event::End(TagEnd::BlockQuote(_)) => {
                    builder.flush();
                    builder.margins.pop();
                }
                Event::Start(Tag::HtmlBlock) => builder.flush(),
                Event::Start(Tag::Heading { level, .. }) => {
                    builder.flush();
                    builder.inline.styles.push(Ink::Title);
                    builder
                        .inline
                        .text
                        .push(&format!("{} ", "#".repeat(level as usize)), Ink::Title);
                }
                Event::End(TagEnd::Heading(_)) => {
                    builder.inline.styles.pop();
                    builder.flush();
                }
                Event::End(TagEnd::Paragraph | TagEnd::HtmlBlock) => builder.flush(),
                Event::Start(Tag::CodeBlock(kind)) => {
                    builder.flush();
                    let lang = match &kind {
                        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or(""),
                        _ => "",
                    };
                    let mut code = String::new();
                    for event in events.by_ref() {
                        match event {
                            Event::Text(value) => code.push_str(&value),
                            Event::End(TagEnd::CodeBlock) => break,
                            _ => {}
                        }
                    }
                    builder.add(Body::Code(style::code(&code, lang, theme)));
                }
                Event::Start(Tag::Table(align)) => {
                    builder.flush();
                    builder.add(Body::Table(parse_table(&mut events, align)));
                }
                Event::Rule => {
                    builder.flush();
                    builder.add(Body::Rule);
                }
                _ => builder.inline.feed(event),
            }
        }
        builder.flush();
        Self {
            blocks: builder.blocks,
            theme,
        }
    }

    // The pager needs random access. Pipes use rows() to avoid retaining
    // the entire formatted document or rendering after EPIPE.
    pub fn render(&self, width: usize) -> Vec<Row> {
        self.rows(width).collect()
    }

    pub fn rows(&self, width: usize) -> impl Iterator<Item = Row> + '_ {
        let width = width.max(1);
        let theme = self.theme;
        self.blocks
            .iter()
            .enumerate()
            .flat_map(move |(block, item)| {
                let gap = (block > 0 && item.gap).then(|| Row {
                    block: block - 1,
                    text: String::new(),
                });
                let (first, rest) = item.prefix(width);
                let available = width - first.width();
                let lines: Box<dyn Iterator<Item = String> + '_> = match &item.body {
                    Body::Table(table) => Box::new(table.lines(available, theme)),
                    Body::Rule => Box::new(std::iter::once(
                        theme.paint(Ink::Marker, &"─".repeat(available)),
                    )),
                    Body::Prose(text) => Box::new(
                        text.wrap(available, theme, false)
                            .into_iter()
                            .map(|line| line.text),
                    ),
                    Body::Code(code) => Box::new(
                        code.iter()
                            .flat_map(move |line| line.wrap(available, theme, true))
                            .map(|line| line.text),
                    ),
                };
                let first = theme.paint(Ink::Marker, &first);
                let rest = theme.paint(Ink::Marker, &rest);
                gap.into_iter()
                    .chain(lines.enumerate().map(move |(i, line)| {
                        let prefix = if i == 0 { &first } else { &rest };
                        let text = if prefix.is_empty() {
                            line
                        } else {
                            format!("{prefix}{line}")
                        };
                        Row { block, text }
                    }))
            })
    }
}

fn parse_table(events: &mut Parser<'_>, align: Vec<pulldown_cmark::Alignment>) -> Table {
    let mut table = Table {
        align,
        rows: vec![],
    };
    let mut cell = Inline::default();
    let mut row = Vec::new();
    for event in events.by_ref() {
        match event {
            Event::Start(Tag::TableHead) => cell.styles.push(Ink::Strong),
            Event::End(TagEnd::TableCell) => row.push(mem::take(&mut cell.text)),
            Event::End(TagEnd::TableHead) => {
                cell.styles.clear();
                table.rows.push(mem::take(&mut row));
            }
            Event::End(TagEnd::TableRow) => {
                // GFM pads short rows to the header width. Keep positions
                // of internal holes, but don't retain synthetic tail cells.
                while row.len() > 1 && row.last().is_some_and(Text::is_empty) {
                    row.pop();
                }
                row.shrink_to_fit();
                table.rows.push(mem::take(&mut row));
            }
            Event::End(TagEnd::Table) => break,
            _ => cell.feed(event),
        }
    }
    table
}

impl Block {
    fn prefix(&self, width: usize) -> (String, String) {
        if self.margins.is_empty() {
            return Default::default();
        }
        // Some graphemes (e.g. Devanagari conjuncts) can take over two cells.
        let widest = match &self.body {
            Body::Prose(text) => text.widest_glyph(),
            Body::Code(lines) => lines.iter().map(Text::widest_glyph).max().unwrap_or(0),
            Body::Table(table) => table
                .rows
                .iter()
                .flatten()
                .map(Text::widest_glyph)
                .max()
                .unwrap_or(0),
            Body::Rule => 1,
        };
        let budget = width.saturating_sub(widest.max(2));
        if budget == 0 {
            return Default::default();
        }
        // If the full margin doesn't fit, keep just the innermost marker.
        let mut margins = self.margins.as_slice();
        if margins.iter().map(Margin::width).sum::<usize>() > budget {
            margins = margins.last_chunk::<1>().unwrap();
        }
        let mut first = String::new();
        let mut rest = String::new();
        for margin in margins {
            match margin {
                Margin::Bar(bar) => {
                    let bar = if budget == 1 { bar.trim_end() } else { bar };
                    first.push_str(bar);
                    rest.push_str(bar);
                }
                Margin::Item(label) => {
                    let marker = if label.width() <= budget {
                        label
                    } else if label.trim_end().width() <= budget {
                        label.trim_end()
                    } else {
                        "•"
                    };
                    first.push_str(marker);
                    rest.push_str(&" ".repeat(marker.width()));
                }
                Margin::Indent(n) if *n <= budget => {
                    let spaces = " ".repeat(*n);
                    first.push_str(&spaces);
                    rest.push_str(&spaces);
                }
                Margin::Indent(_) => {}
            }
        }
        (first, rest)
    }
}

#[derive(Clone)]
enum Margin {
    Bar(&'static str),
    Item(String),
    Indent(usize),
}

impl Margin {
    fn width(&self) -> usize {
        match self {
            Self::Bar(bar) => bar.width(),
            Self::Item(label) => label.width(),
            Self::Indent(n) => *n,
        }
    }
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    margins: Vec<Margin>,
    inline: Inline,
    gap: bool,
}

impl Builder {
    fn flush(&mut self) {
        if !self.inline.text.is_empty() {
            let text = mem::take(&mut self.inline.text);
            self.add(Body::Prose(text));
        }
    }

    fn add(&mut self, body: Body) {
        let mut margins = self.margins.clone();
        for margin in &mut self.margins {
            if let Margin::Item(label) = margin {
                *margin = Margin::Indent(label.width());
            }
        }
        if matches!(body, Body::Code(_)) {
            margins.push(Margin::Bar("┃ "));
        }
        self.blocks.push(Block {
            margins,
            gap: self.gap,
            body,
        });
        self.gap = true;
    }
}

#[derive(Default)]
struct Inline {
    text: Text,
    styles: Vec<Ink>,
}

impl Inline {
    fn feed(&mut self, event: Event<'_>) {
        let ink = self.styles.last().copied().unwrap_or_default();
        match event {
            Event::Start(Tag::Emphasis) => self.styles.push(Ink::Emphasis),
            Event::Start(Tag::Strong) => self.styles.push(Ink::Strong),
            Event::Start(Tag::Link { .. }) => self.styles.push(Ink::Link),
            Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Link) => {
                self.styles.pop();
            }
            Event::Text(s) | Event::InlineHtml(s) => self.text.push(&s, ink),
            Event::Html(s) => self.text.push(&s, Ink::Code),
            Event::Code(s) => self.text.push(&style::expand_tabs(&s), Ink::Code),
            Event::SoftBreak => self.text.push(" ", ink),
            Event::HardBreak => self.text.push("\n", ink),
            Event::TaskListMarker(done) => self
                .text
                .push(if done { "[x] " } else { "[ ] " }, Ink::Marker),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
