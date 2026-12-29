# Reading local Markdown with lumd

lumd is a read-only Markdown renderer, pager and file browser for a terminal. It uses a single layout engine for interactive reading and pipes. Wide tables wrap within each column. On very narrow screens each record becomes a list of fields. Long labels use a numbered legend.

## Install

The Linux x86-64 archive includes a static executable and matching source. Check the archive against the supplied `SHA256SUMS`, extract it and run `./lumd -p README.md`. To build from source, install Rust 1.89 or newer and a native linker, then run the following from the project directory.

```sh
cargo install --locked --path .
lumd --help
lumd -p README.md
lumd -w 24 bench/sample.md
lumd -w 12 bench/sample.md
printf '# Welcome\n\n> 你好 👩‍💻\n' | lumd -
lumd .
```

## Read and navigate

- A path opens a local UTF-8 file or browses a directory. With no path, lumd reads redirected stdin or opens the current directory in a terminal. Use `-` for explicit stdin. A named file takes precedence over piped input.
- `-p` enables the built-in pager. Piped input with paging requires a controlling terminal. Redirected output stays noninteractive.
- `-w N` limits width in display columns. The default is the terminal width, or 80 for redirected output. Choose `-s dark`, `-s light` or `-s plain`. Redirected output and nonempty `NO_COLOR` default to plain text. Explicit themes take precedence.
- Press Enter to open, arrows or `j/k` to scroll, Space or `b` to page, `g/G` for the top or end, Esc to go back, and `q` to quit. Resizing preserves an approximate position within the top block.

The browser skips dot entries and symlinks. It recognizes `.md`, `.markdown` and `.mdown` without regard to case. The reader shows link labels and image alt text without fetching anything. It never edits the source. Code spans and blocks use four-column tab stops. A code block with an unknown language or a line longer than 4,096 bytes uses a single color. A grapheme wider than the display is temporarily replaced with `�`. The full input and parsed document are kept in memory.

The interface was inspired by [Glow](https://github.com/charmbracelet/glow). See [MIT license](../LICENSE), [Glow notice](../LICENSE.glow) and [third-party notices](../licenses/README.md).
