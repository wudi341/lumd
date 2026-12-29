use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Attribute, Print, SetAttribute, Stylize},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};

use crate::{Document, Row, Theme, layout::clip};

#[cfg(unix)]
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    iterator::Signals,
};

struct Terminal {
    #[cfg(unix)]
    watcher: Option<(signal_hook::iterator::Handle, std::thread::JoinHandle<()>)>,
}

// Keep an independent file description: cloning stdout would share its
// blocking mode, and its writer may be locked in an unfinished repaint.
#[cfg(unix)]
fn recovery_output() -> Option<fs::File> {
    use rustix::fs::{Mode, OFlags, open};
    let flags = OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
    rustix::termios::ttyname(io::stdout(), Vec::new())
        .and_then(|name| open(name.as_c_str(), flags, Mode::empty()))
        .or_else(|_| open("/dev/tty", flags, Mode::empty()))
        .ok()
        .map(fs::File::from)
}

impl Terminal {
    fn enter() -> io::Result<Self> {
        #[cfg(unix)]
        let mut signals = Signals::new([SIGTERM, SIGHUP, SIGINT])?;
        enable_raw_mode()?;
        #[cfg(unix)]
        let guard = {
            let mut guard = Self { watcher: None };
            let stop = signals.handle();
            let recovery = recovery_output();
            // A partial escape sequence or a closed PTY can keep crossterm
            // inside read(). Restore from a normal thread independent of it,
            // never from the async signal handler itself.
            let worker = std::thread::Builder::new().spawn(move || {
                if let Some(signal) = signals.forever().next() {
                    let _ = disable_raw_mode();
                    if let Some(tty) = recovery {
                        restore_screen(tty);
                    }
                    let _ = signal_hook::low_level::emulate_default_handler(signal);
                }
            })?;
            guard.watcher = Some((stop, worker));
            guard
        };
        #[cfg(not(unix))]
        let guard = Self {};
        event::poll(Duration::ZERO)?;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(guard)
    }
}

fn restore_screen(mut out: impl Write) {
    let _ = execute!(
        out,
        SetAttribute(Attribute::Reset),
        Show,
        LeaveAlternateScreen
    );
}

impl Drop for Terminal {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some((stop, worker)) = self.watcher.take() {
            stop.close();
            let _ = worker.join();
        }
        let _ = disable_raw_mode();
        restore_screen(io::stdout());
    }
}

struct View {
    width: usize,
    height: usize,
}

impl View {
    fn current() -> io::Result<Self> {
        let (w, h) = terminal::size()?;
        Ok(Self {
            width: w.max(1) as usize,
            height: h.max(1) as usize,
        })
    }

    fn lines(&self) -> usize {
        // In a single-row window content takes priority over the status bar.
        (self.height - 1).max(1)
    }

    fn draw(&self, rows: impl Iterator<Item = impl AsRef<str>>, status: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        queue!(out, Clear(ClearType::All))?;
        for (i, row) in rows.take(self.lines()).enumerate() {
            queue!(out, MoveTo(0, i as u16), Print(row.as_ref()))?;
        }
        if self.height > 1 {
            queue!(
                out,
                MoveTo(0, self.lines() as u16),
                SetAttribute(Attribute::Reverse),
                Print(clip(status, self.width)),
                SetAttribute(Attribute::Reset)
            )?;
        }
        out.flush()
    }
}

// None requests a fresh layout. Read the latest dimensions once per frame,
// since several resize events can be queued while rendering.
fn next_key() -> io::Result<Option<KeyCode>> {
    loop {
        match event::read()? {
            Event::Resize(..) => return Ok(None),
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                    return Ok(Some(KeyCode::Char('q')));
                }
                return Ok(Some(k.code));
            }
            _ => {}
        }
    }
}

fn navigate(key: KeyCode, pos: usize, page: usize, max: usize) -> usize {
    match key {
        KeyCode::Up | KeyCode::Char('k') => pos.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => pos + 1,
        KeyCode::PageUp | KeyCode::Char('b') => pos.saturating_sub(page),
        KeyCode::PageDown | KeyCode::Char(' ') => pos + page,
        KeyCode::Home | KeyCode::Char('g') => 0,
        KeyCode::End | KeyCode::Char('G') => max,
        _ => pos,
    }
    .min(max)
}

// Keep the same fraction of the top block through any number of reflows.
// Only a navigation key changes this anchor, so rounding errors cannot drift.
#[derive(Default)]
enum Anchor {
    #[default]
    Start,
    End,
    Block {
        id: usize,
        offset: usize,
        size: usize,
    },
}

fn block(rows: &[Row], id: usize) -> std::ops::Range<usize> {
    rows.partition_point(|r| r.block < id)..rows.partition_point(|r| r.block <= id)
}

impl Anchor {
    fn at(rows: &[Row], top: usize, max: usize) -> Self {
        if top == 0 {
            Self::Start
        } else if top == max {
            Self::End
        } else {
            let id = rows[top].block;
            let range = block(rows, id);
            Self::Block {
                id,
                offset: top - range.start,
                size: range.len(),
            }
        }
    }

    fn top(&self, rows: &[Row], max: usize) -> usize {
        match *self {
            Self::Start => 0,
            Self::End => max,
            Self::Block { id, offset, size } => {
                let range = block(rows, id);
                let line = (offset as u128 * range.len() as u128 / size as u128) as usize;
                (range.start + line).min(max)
            }
        }
    }
}

pub fn page(doc: Document, title: String, width: Option<usize>) -> io::Result<()> {
    let _terminal = Terminal::enter()?;
    read(doc, &title, width).map(|_| ())
}

enum Exit {
    Back,
    Quit,
}

fn read(doc: Document, title: &str, limit: Option<usize>) -> io::Result<Exit> {
    let mut anchor = Anchor::Start;
    let mut rows = Vec::new();
    let mut rendered_width = 0;
    loop {
        let view = View::current()?;
        let width = limit.unwrap_or(view.width).min(view.width).max(1);
        if width != rendered_width {
            rows = doc.render(width);
            rendered_width = width;
        }
        let max = rows.len().saturating_sub(view.lines());
        let top = anchor.top(&rows, max);
        let bottom = (top + view.lines()).min(rows.len());
        let status = format!(
            "{bottom}/{}  q quit  Space/b page  Esc back  {title}",
            rows.len()
        );
        view.draw(rows[top..].iter().map(|row| &row.text), &status)?;
        let Some(key) = next_key()? else {
            continue;
        };
        match key {
            KeyCode::Char('q') => return Ok(Exit::Quit),
            KeyCode::Esc | KeyCode::Backspace => return Ok(Exit::Back),
            // Even when the whole document fits, remember the user's intent
            // so the next resize doesn't resurrect the previous position.
            KeyCode::Home | KeyCode::Char('g') => anchor = Anchor::Start,
            KeyCode::End | KeyCode::Char('G') => anchor = Anchor::End,
            _ => {
                let next = navigate(key, top, view.lines(), max);
                if next != top {
                    anchor = Anchor::at(&rows, next, max);
                }
            }
        }
    }
}

struct Entry {
    path: PathBuf,
    directory: bool,
}

struct Directory {
    path: PathBuf,
    entries: Vec<Entry>,
    selected: usize,
}

fn markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            ["md", "markdown", "mdown"]
                .iter()
                .any(|s| ext.eq_ignore_ascii_case(s))
        })
}

impl Directory {
    fn load(path: &Path) -> io::Result<Self> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() || (kind.is_file() && markdown(&path)) {
                entries.push(Entry {
                    path,
                    directory: kind.is_dir(),
                });
            }
        }
        entries.sort_unstable_by(|a, b| {
            b.directory
                .cmp(&a.directory)
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(Self {
            path: path.to_owned(),
            entries,
            selected: 0,
        })
    }

    fn draw(&self, view: &View, error: Option<String>) -> io::Result<()> {
        let count = self.entries.len();
        let index = (self.selected + 1).min(count);
        let status = error.unwrap_or_else(|| {
            format!(
                "{index}/{count}  Enter open  Esc back  q quit  {}",
                self.path.display()
            )
        });
        if count == 0 {
            return view.draw(std::iter::once(clip("(empty)", view.width)), &status);
        }
        let first = self
            .selected
            .saturating_sub(view.lines() / 2)
            .min(count.saturating_sub(view.lines()));
        let rows = self
            .entries
            .iter()
            .enumerate()
            .skip(first)
            .map(|(i, entry)| {
                let suffix = if entry.directory { "/" } else { "" };
                let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
                let label = clip(&format!("{name}{suffix}"), view.width);
                if i == self.selected {
                    label.reverse().to_string()
                } else {
                    label
                }
            });
        view.draw(rows, &status)
    }
}

pub fn browse(root: &Path, theme: Theme, width: Option<usize>) -> io::Result<()> {
    let mut current = Directory::load(root)?;
    let mut parents = Vec::new();
    let mut error = None;
    let _terminal = Terminal::enter()?;
    loop {
        let view = View::current()?;
        current.draw(&view, error.take())?;
        let Some(key) = next_key()? else {
            continue;
        };
        match key {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Esc | KeyCode::Backspace => match parents.pop() {
                Some(parent) => current = parent,
                None => return Ok(()),
            },
            KeyCode::Enter => {
                let Some(entry) = current.entries.get(current.selected) else {
                    continue;
                };
                if entry.directory {
                    if !entry.path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                        error = Some("Directory removed or replaced".into());
                        continue;
                    }
                    match Directory::load(&entry.path) {
                        Ok(dir) => parents.push(std::mem::replace(&mut current, dir)),
                        Err(e) => error = Some(e.to_string()),
                    }
                } else {
                    match crate::read_file(&entry.path, false) {
                        Ok(text) => {
                            let doc = Document::parse(&text, theme);
                            drop(text);
                            if let Exit::Quit = read(doc, &entry.path.to_string_lossy(), width)? {
                                return Ok(());
                            }
                        }
                        Err(e) => error = Some(e.to_string()),
                    }
                }
            }
            _ => {
                let max = current.entries.len().saturating_sub(1);
                current.selected = navigate(key, current.selected, view.lines(), max);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paging_clamps_at_both_ends() {
        assert_eq!(navigate(KeyCode::PageDown, 3, 3, 4), 4);
        assert_eq!(navigate(KeyCode::Char('b'), 2, 3, 4), 0);
        assert_eq!(navigate(KeyCode::Down, 0, 1, 0), 0);
        assert_eq!(
            View {
                width: 1,
                height: 1
            }
            .lines(),
            1
        );
    }

    #[test]
    fn reflow_anchors_to_content_and_preserves_the_end() {
        let rows = |ids: &[usize]| {
            ids.iter()
                .map(|&block| Row {
                    block,
                    text: String::new(),
                })
                .collect::<Vec<_>>()
        };
        let wide = rows(&[0, 1, 1, 2, 3]);
        let narrow = rows(&[0, 0, 1, 1, 1, 1, 2, 3]);
        let anchor = Anchor::at(&wide, 2, 3);
        assert_eq!(anchor.top(&narrow, 6), 4);
        assert_eq!(anchor.top(&wide, 0), 0);
        assert_eq!(anchor.top(&wide, 3), 2);
        assert_eq!(Anchor::at(&wide, 3, 3).top(&narrow, 6), 6);
    }

    #[test]
    fn only_markdown_extensions_are_listed() {
        assert!(markdown(Path::new("说明.MD")));
        assert!(markdown(Path::new("doc.markdown")));
        assert!(markdown(Path::new("notes.mdown")));
        assert!(!markdown(Path::new("foo.md.tmp")));
    }
}
