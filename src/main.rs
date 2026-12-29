mod layout;
mod markdown;
mod style;
mod table;
mod ui;

use std::io::{self, IsTerminal, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use markdown::{Document, Row};
use style::Theme;

/// Read local Markdown in the terminal.
#[derive(Parser)]
#[command(
    version,
    after_help = "With no path, browse the current directory or read piped input.\nPager: j/k scroll, Space/b page, g/G top/end, Esc back, q quit.\nInspired by Glow (MIT), Copyright (c) 2019-2024 Charmbracelet, Inc."
)]
struct Cli {
    /// Markdown file, directory, or - for stdin
    path: Option<PathBuf>,

    /// Maximum width in terminal columns (default: terminal width or 80)
    #[arg(short, long, value_name = "COLS")]
    width: Option<NonZeroU16>,

    /// Color theme (default: dark on a terminal, plain for pipes or NO_COLOR)
    #[arg(short = 's', long, alias = "style", value_enum)]
    theme: Option<Theme>,

    /// Use the built-in pager when stdout is a terminal
    #[arg(short, long)]
    pager: bool,
}

/// Explicit file arguments may be symlinks. Browser entries must still be
/// regular files when the user opens them, even if the directory changed.
fn read_file(path: &Path, follow_links: bool) -> io::Result<String> {
    let metadata = if follow_links {
        path.metadata()?
    } else {
        path.symlink_metadata()?
    };
    if !metadata.is_file() {
        return Err(io::Error::other(
            "expected a regular file (use - for stdin)",
        ));
    }
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};
        // A replacement FIFO must not block in open() while the TTY is raw.
        let mut flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
        if !follow_links {
            flags |= OFlags::NOFOLLOW;
        }
        std::fs::File::from(open(path, flags, Mode::empty())?)
    };
    #[cfg(not(unix))]
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("file changed during open"));
    }
    io::read_to_string(file)
}

fn run(cli: Cli) -> io::Result<()> {
    let tty = io::stdout().is_terminal();
    let theme = cli.theme.unwrap_or_else(|| {
        if tty && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()) {
            Theme::Dark
        } else {
            Theme::Plain
        }
    });
    let limit = cli.width.map(|n| usize::from(n.get()));
    let path = cli.path.unwrap_or_else(|| {
        if io::stdin().is_terminal() {
            ".".into()
        } else {
            "-".into()
        }
    });
    if path != Path::new("-") && path.is_dir() {
        if !tty || !io::stdin().is_terminal() {
            return Err(io::Error::other(
                "directory browsing requires an interactive terminal",
            ));
        }
        return ui::browse(&path, theme, limit);
    }

    let (title, source) = if path == Path::new("-") {
        ("stdin".to_owned(), io::read_to_string(io::stdin().lock())?)
    } else {
        let title = path.display().to_string();
        let source = read_file(&path, true)
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", layout::clip(&title, 240))))?;
        (title, source)
    };
    let doc = Document::parse(&source, theme);
    drop(source);
    if cli.pager && tty {
        return ui::page(doc, title, limit);
    }
    let width = if tty {
        let cols = crossterm::terminal::size().map_or(80, |(w, _)| usize::from(w.max(1)));
        limit.unwrap_or(cols).min(cols)
    } else {
        limit.unwrap_or(80)
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    for row in doc.rows(width) {
        writeln!(out, "{}", row.text)?;
    }
    out.flush()
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumd: {e}");
            ExitCode::FAILURE
        }
    }
}
