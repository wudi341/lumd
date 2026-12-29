use super::*;

fn plain(line: &str) -> String {
    let mut parts = line.split("\x1b[");
    let mut text = parts.next().unwrap().to_owned();
    for part in parts {
        let (sgr, value) = part.split_once('m').unwrap();
        assert!(sgr.chars().all(|c| c.is_ascii_digit() || c == ';'));
        text.push_str(value);
    }
    text
}

#[test]
fn inline_code_preserves_spaces_and_relative_tab_stops() {
    for theme in [Theme::Plain, Theme::Dark, Theme::Light] {
        for (input, expected) in [
            ("`a    b`", "a    b"),
            ("`中\tx`", "中  x"),
            ("`   `", "   "),
            ("hi`x    y`!", "hix    y!"),
        ] {
            let doc = Document::parse(input, theme);
            for width in 4..=16 {
                let rows = doc.render(width);
                let value: String = rows.iter().map(|r| plain(&r.text)).collect();
                assert_eq!(value, expected, "{width} {input:?}");
            }
        }
    }
}

#[test]
fn last_table_cell_preserves_code_whitespace() {
    let source = "|key|value|\n|---|---|\n|x|`a   `|";
    for theme in [Theme::Plain, Theme::Light] {
        for width in [10, 32] {
            let rows = Document::parse(source, theme).render(width);
            assert!(plain(&rows.last().unwrap().text).ends_with("a   "));
        }
    }
}

#[test]
fn narrow_table_does_not_multiply_long_headers_by_row_count() {
    let source = format!(
        "|{}|B|\n|---|---|\n{}",
        "A".repeat(512),
        "|x|y|\n".repeat(512)
    );
    let doc = Document::parse(&source, Theme::Plain);
    let rows = doc.render(1);
    assert!(rows.len() <= 2 * source.len(), "{} rows", rows.len());
    let all: String = rows.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(all.matches('A').count(), 512);
    assert_eq!(all.matches('x').count(), 512);
    assert_eq!(all.matches('y').count(), 512);
}

#[test]
fn sparse_table_does_not_repeat_missing_cells() {
    let source = format!(
        "|{}\n|{}\n{}",
        "a|".repeat(400),
        "---|".repeat(400),
        "|x|\n".repeat(400)
    );
    let doc = Document::parse(&source, Theme::Plain);
    let lines = doc.render(1);
    assert!(lines.len() <= source.len() * 2);
    let all: String = lines.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(all.matches('a').count(), 400);
    assert_eq!(all.matches('x').count(), 400);

    let doc = Document::parse("|a|b|c|\n|-|-|-|\n|x||z|\n|y|\n||||", Theme::Plain);
    let output = doc.rows(10).map(|r| r.text).collect::<Vec<_>>();
    assert_eq!(
        output,
        [
            "1: a",
            "2: b",
            "3: c",
            "──────────",
            "1: x",
            "2:",
            "3: z",
            "──────────",
            "1: y",
            "──────────",
            "1:"
        ]
    );
}

#[test]
fn large_grid_does_not_multiply_padding_by_cell_height() {
    let source = format!(
        "|a|b|\n|---|---|\n|{}|{}|",
        "V".repeat(2048),
        "a&#10;".repeat(2048)
    );
    let output: String = Document::parse(&source, Theme::Plain)
        .rows(4096)
        .map(|r| r.text)
        .collect();
    assert!(output.len() < 3 * source.len());
    assert_eq!(output.matches('V').count(), 2048);
}

#[test]
fn reflow_preserves_glyphs_with_and_without_color() {
    let source = concat!(
        include_str!("../../bench/sample.md"),
        "\n> 9. **全角Ａ**\n>    - 👨‍👩‍👧‍👦 e\u{301} 界 👍🏽\n\n---\n",
        "\n| 一 | 二 |\n| :-: | --: |\n| **猫** | `z` |\n"
    );
    let reference = Document::parse(source, Theme::Plain);
    for theme in [Theme::Light, Theme::Dark] {
        let doc = Document::parse(source, theme);
        for width in (1..=100).chain([1, 34, 5, 80]) {
            let output = doc.render(width);
            assert!(output.windows(2).all(|pair| pair[0].block <= pair[1].block));
            let lines: Vec<_> = output.iter().map(|row| plain(&row.text)).collect();
            assert_eq!(
                lines,
                reference
                    .render(width)
                    .iter()
                    .map(|r| r.text.as_str())
                    .collect::<Vec<_>>()
            );
            for line in &lines {
                assert!(line.width() <= width, "width {width}: {line:?}");
            }
            let all = lines.join("\n");
            if width > 1 {
                for original in ["👨‍👩‍👧‍👦", "👩‍💻", "👍🏽", "🇨🇳", "Ａ", "猫", "界", "e\u{301}"]
                {
                    assert!(all.contains(original), "width {width}: missing {original}");
                }
                assert!(!all.contains('�'));
            }
        }
    }
}

#[test]
fn code_syntax_and_unknown_language_fallback() {
    let source = "```rust ignore\nfn main() {}\n```\n\n```unknown-lumd\nfn main() {}\n```";
    let dark = Document::parse(source, Theme::Dark).render(80);
    let light = Document::parse(source, Theme::Light).render(80);
    for rows in [&dark, &light] {
        let mut colors: Vec<_> = rows[0]
            .text
            .split("\x1b[38;2;")
            .skip(1)
            .map(|span| span.split_once('m').unwrap().0)
            .collect();
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() >= 2);
        assert!(!rows[2].text.contains("38;2;"));
        assert_eq!(plain(&rows[0].text), plain(&rows[2].text));
    }
    assert_ne!(dark[0].text, light[0].text);
}

#[test]
fn control_sequences_cannot_pass_through_markdown() {
    let text = "&#27;[2J \x1b]0;title\x07\n\n```\n\x1b[0m\n```\n\n|head|\n|---|\n|\u{009b}abc|";
    let rows = Document::parse(text, Theme::Plain).render(80);
    assert!(rows.iter().all(|r| !r.text.chars().any(char::is_control)));
}

#[test]
fn narrow_margins_preserve_wide_clusters_and_inner_numbers() {
    let doc = Document::parse(
        "> क्षि\n\n- hi\n  1. one\n     1. two\n     2. three",
        Theme::Plain,
    );
    assert!(doc.render(4)[0].text.contains("क्षि"));
    let rows = doc.render(7);
    assert!(rows.iter().any(|r| r.text.trim_start() == "1. two"));
    assert!(rows.iter().any(|r| r.text.trim_start() == "2. thre"));
}

#[test]
fn tight_list_blocks_and_empty_items_are_distinct() {
    let doc = Document::parse("- 1\n  # 标题\n- 2\n-\n- 4", Theme::Plain);
    let rows = doc.render(24);
    assert_eq!(
        rows.iter().map(|r| r.text.trim_end()).collect::<Vec<_>>(),
        ["• 1", "", "  # 标题", "• 2", "•", "• 4"]
    );
}

#[test]
fn nested_ordered_lists_and_hard_breaks() {
    let doc = Document::parse("> 9. 甲  \n>    乙\n>    - 丙\n> 10. 丁", Theme::Plain);
    let rows = doc.render(24);
    assert_eq!(
        rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["│ 9. 甲", "│    乙", "│    • 丙", "│ 10. 丁"]
    );
}

#[test]
fn very_long_lines_keep_all_text_without_per_token_highlighting() {
    let line = "x=123;".repeat(12000);
    let source = format!("```python\n{line}\n```");
    let doc = Document::parse(&source, Theme::Dark);
    let mut actual = String::new();
    for row in doc.rows(66) {
        assert!(!row.text.contains("38;2;"));
        actual.push_str(plain(&row.text).strip_prefix("┃ ").unwrap());
    }
    assert_eq!(actual, line);
}

#[test]
fn repeated_concurrent_reflow_is_deterministic() {
    let input = include_str!("../../bench/sample.md");
    let doc = Document::parse(input, Theme::Dark);
    std::thread::scope(|scope| {
        for width in [1, 12, 24, 80] {
            let reference: Vec<_> = doc.rows(width).map(|r| r.text).collect();
            scope.spawn(move || {
                for _ in 0..3 {
                    let fresh = Document::parse(input, Theme::Dark);
                    assert!(
                        fresh
                            .rows(width)
                            .map(|r| r.text)
                            .eq(reference.iter().cloned())
                    );
                }
            });
        }
    });
}
