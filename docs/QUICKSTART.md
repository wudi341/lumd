# Reading local Markdown with lumd

lumd is a read-only Markdown renderer, pager and file browser for a terminal. It uses a single layout engine for interactive reading and pipes. Wide tables wrap within each column. On very narrow screens each record becomes a list of fields. Long labels use a numbered legend.

## Install

Download the archive for your machine and [SHA256SUMS](https://github.com/wudi341/lumd/releases/download/v0.1.0/SHA256SUMS) from the [v0.1.0 release](https://github.com/wudi341/lumd/releases/tag/v0.1.0). Put them in the same directory and run the commands for your OS there.

| System | Archive |
| --- | --- |
| Windows x64 | [lumd-0.1.0-x86_64-pc-windows-msvc.zip](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-pc-windows-msvc.zip) |
| Windows ARM64 | [lumd-0.1.0-aarch64-pc-windows-msvc.zip](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-aarch64-pc-windows-msvc.zip) |
| macOS · Apple Silicon | [lumd-0.1.0-aarch64-apple-darwin.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-aarch64-apple-darwin.tar.gz) |
| macOS · Intel | [lumd-0.1.0-x86_64-apple-darwin.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-apple-darwin.tar.gz) |
| Linux x86-64 | [lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz) |

### Windows PowerShell

```powershell
$cpu = switch ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()) {
    'X64'   { 'x86_64' }
    'Arm64' { 'aarch64' }
    default { throw 'Unsupported architecture' }
}
$file = "lumd-0.1.0-$cpu-pc-windows-msvc.zip"
$entry = Get-Content -LiteralPath .\SHA256SUMS | Where-Object { $_.EndsWith("  $file") }
if (!$entry -or (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -ne $entry.Substring(0,64)) {
    throw 'SHA-256 mismatch'
}
Expand-Archive -LiteralPath $file -DestinationPath .
Set-Location ([IO.Path]::GetFileNameWithoutExtension($file))
.\lumd.exe -p README.md
```

After extraction, you can add the folder containing `lumd.exe` to your user PATH.

If Windows reports a missing `VCRUNTIME140.dll`, install the [Microsoft Visual C++ v14 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170) for your application architecture.

### macOS

Use a native terminal so `uname -m` reports the hardware architecture. When running under Rosetta on Apple Silicon, set `cpu=aarch64` to select the ARM64 package.

```sh
case "$(uname -m)" in
  arm64)  cpu=aarch64 ;;
  x86_64) cpu=x86_64 ;;
esac
dir="lumd-0.1.0-$cpu-apple-darwin"
file="$dir.tar.gz"
grep -F "  $file" SHA256SUMS | shasum -a 256 -c - &&
  tar -xzf "$file" && cd "$dir" && ./lumd -p README.md
```

There is no Windows Authenticode signature or Apple Developer ID signature or notarization. If your system blocks the downloaded binary, use the source build below and keep your security settings enabled.

### Linux x86-64

```sh
sha256sum --check --ignore-missing SHA256SUMS &&
  tar -xzf lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz &&
  cd lumd-0.1.0-x86_64-unknown-linux-musl && ./lumd -p README.md
```

### Build from source

Install Rust 1.89 or newer and a native linker, then run the following from the project directory.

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
