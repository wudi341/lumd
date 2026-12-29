# Changelog

## 0.1.0

Initial release of lumd, an independent Rust terminal reader inspired by Glow.

- Read local UTF-8 files and stdin. Browse local Markdown files and page through a document using the keyboard.
- Render headings, lists, tables, code and quotes in plain text or one of two color themes. Language-tagged code uses bundled syntax highlighting.
- Wrap by Unicode grapheme cluster and terminal column. Show fields vertically when a table no longer fits and preserve an approximate reading position after resize.
- Limit repeated table labels and blank padding. On Unix, handle terminal disconnection and termination signals even during incomplete input or a blocked repaint.

### Distribution update for v0.1.0

The [existing release](https://github.com/wudi341/lumd/releases/tag/v0.1.0) now includes Windows x64 and ARM64 ZIPs and macOS Intel and Apple Silicon tarballs. Each program was built and tested on its native GitHub runner using the original tag. The Linux x86-64 static archive, source archive and tag are unchanged.

Use the updated [SHA256SUMS](https://github.com/wudi341/lumd/releases/download/v0.1.0/SHA256SUMS) to verify any of the six archives. See [installation instructions](docs/QUICKSTART.md#install) and [verification details](HANDOFF.md).
