# Changelog

## 0.1.0

Initial release of lumd, an independent Rust terminal reader inspired by Glow.

- Read local UTF-8 files and stdin. Browse local Markdown files and page through a document using the keyboard.
- Render headings, lists, tables, code and quotes in plain text or one of two color themes. Language-tagged code uses bundled syntax highlighting.
- Wrap by Unicode grapheme cluster and terminal column. Show fields vertically when a table no longer fits and preserve an approximate reading position after resize.
- Limit repeated table labels and blank padding. On Unix, handle terminal disconnection and termination signals even during incomplete input or a blocked repaint.

The prebuilt archive targets x86-64 Linux and includes a static executable, matching source and notices. Verify both archives with the accompanying `SHA256SUMS` file. Other platforms can build from source. For usage and known limits, see README.md and HANDOFF.md.
