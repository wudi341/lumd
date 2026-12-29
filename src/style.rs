//! Markdown palette and lazy, per-fence syntax highlighting.
use std::borrow::Cow;
use std::sync::LazyLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;
use unicode_width::UnicodeWidthStr;

use crate::layout::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Theme {
    Dark,
    Light,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ink {
    #[default]
    Body,
    Title,
    Marker,
    Strong,
    Emphasis,
    Link,
    Code,
    Syntax(u8, u8, u8),
}

impl Theme {
    pub fn paint(self, ink: Ink, value: &str) -> String {
        if self == Self::Plain || value.is_empty() || ink == Ink::Body {
            return value.to_owned();
        }
        let dark = self == Self::Dark;
        let style = match ink {
            Ink::Title if dark => "1;38;5;117",
            Ink::Title => "1;38;5;25",
            Ink::Marker if dark => "38;5;109",
            Ink::Marker => "38;5;30",
            Ink::Strong => "1",
            Ink::Emphasis => "3",
            Ink::Link => "4",
            Ink::Code if dark => "38;5;222",
            Ink::Code => "38;5;130",
            Ink::Syntax(r, g, b) => return format!("\x1b[38;2;{r};{g};{b}m{value}\x1b[0m"),
            Ink::Body => unreachable!(),
        };
        format!("\x1b[{style}m{value}\x1b[0m")
    }
}

// Keep the syntax state across physical lines, but never across fences.
// Plain output and unlabelled blocks don't load the bundled grammars.
pub fn code(source: &str, language: &str, theme: Theme) -> Vec<Text> {
    static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
    static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

    if source.is_empty() {
        return vec![Text::default()];
    }
    // Regex work can grow rapidly on minified code. Fall back for the
    // whole fence to avoid feeding the parser a broken multiline context.
    const MAX_LINE_BYTES: usize = 4096;
    let mut highlighter = if theme == Theme::Plain
        || language.is_empty()
        || source.lines().any(|line| line.len() > MAX_LINE_BYTES)
    {
        None
    } else {
        SYNTAXES.find_syntax_by_token(language).map(|syntax| {
            let name = if theme == Theme::Dark {
                "base16-ocean.dark"
            } else {
                "base16-ocean.light"
            };
            HighlightLines::new(syntax, &THEMES.themes[name])
        })
    };
    LinesWithEndings::from(source)
        .map(|line| {
            let expanded = expand_tabs(line);
            let mut text = Text::default();
            if let Some(spans) = highlighter
                .as_mut()
                .and_then(|h| h.highlight_line(&expanded, &SYNTAXES).ok())
            {
                for (style, slice) in spans {
                    let c = style.foreground;
                    text.push(slice.trim_end_matches('\n'), Ink::Syntax(c.r, c.g, c.b));
                }
            } else {
                text.push(expanded.trim_end_matches('\n'), Ink::Code);
            }
            text
        })
        .collect()
}

pub fn expand_tabs(line: &str) -> Cow<'_, str> {
    if !line.contains('\t') {
        return Cow::Borrowed(line);
    }
    let mut parts = line.split('\t');
    let mut result = parts.next().unwrap_or_default().to_owned();
    let mut column = result.width();
    for part in parts {
        let spaces = 4 - column % 4;
        result.push_str(&" ".repeat(spaces));
        result.push_str(part);
        column += spaces + part.width();
    }
    Cow::Owned(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_use_display_columns() {
        assert_eq!(expand_tabs("中\tx\t👩‍💻\t!"), "中  x   👩‍💻  !");
    }
}
