# Attribution and third-party notices

lumd is an independent Rust implementation maintained by [wudi341](https://github.com/wudi341) and contributors. Its source is covered by the [MIT license](../LICENSE). The CLI and terminal interaction were inspired by [Glow](https://github.com/charmbracelet/glow), Copyright (c) 2019-2024 Charmbracelet, Inc. Keep [Glow's complete MIT notice](../LICENSE.glow) with the project. No Glow binary, source code, logo or stylesheet is bundled.

## Embedded syntax and theme data

The enabled [syntect 5.3.0](https://github.com/trishume/syntect/tree/e4670846ecf16d8832db6c43d531bec466214e27) features load the built-in newline-aware syntax dump and theme dump. The following notices correspond to the [pinned source data](https://github.com/trishume/syntect/tree/e4670846ecf16d8832db6c43d531bec466214e27/testdata). C# and YAML include their own notices in the syntax files. The C# notice points to MIT and is reproduced with the MIT terms.

| Notice in this distribution | Upstream version |
| --- | --- |
| [Sublime-Packages](Sublime-Packages.txt) | [sublimehq/Packages · fa6b8629](https://github.com/sublimehq/Packages/blob/fa6b8629c95041bf262d4c1dab95c456a0530122/LICENSE) |
| [Sublime-Rust](Sublime-Rust.txt) | [sublimehq/Packages · fa6b8629](https://github.com/sublimehq/Packages/blob/fa6b8629c95041bf262d4c1dab95c456a0530122/Rust/LICENSE.txt) |
| [Sublime-CSharp](Sublime-CSharp.txt) | [sublimehq/Packages · fa6b8629](https://github.com/sublimehq/Packages/blob/fa6b8629c95041bf262d4c1dab95c456a0530122/C%23/C%23.sublime-syntax#L4-L6) |
| [Sublime-YAML](Sublime-YAML.txt) | [sublimehq/Packages · fa6b8629](https://github.com/sublimehq/Packages/blob/fa6b8629c95041bf262d4c1dab95c456a0530122/YAML/YAML.sublime-syntax#L2-L22) |
| [Spacegray](Spacegray.txt) | [SublimeText/Spacegray · 2703e93f](https://github.com/SublimeText/Spacegray/blob/2703e93f559e212ef3895edd10d861a4383ce93d/LICENSE) |
| [Solarized](Solarized.txt) | [braver/Solarized · bcd6234b](https://github.com/braver/Solarized/blob/bcd6234b4f5f96d3fd27db079268b5757053072a/LICENSE) |
| [InspiredGitHub](InspiredGitHub.txt) | [sethlopez/InspiredGitHub.tmtheme · 18ddb271](https://github.com/sethlopez/InspiredGitHub.tmtheme/blob/18ddb271179e118cfc2dd83abf88b915b7328a25/LICENSE) |

## Binary distributions

Each archive includes the MIT notices for lumd and Glow and the third-party notices for its target. Windows and macOS programs are built from the same release tag as the Linux program. Their bundled installation and attribution documents include the later desktop packaging instructions.

### Static Linux distribution

The x86-64 Linux build uses Rust 1.101.0 and its bundled musl 1.2.5 and LLVM libunwind. See [musl's COPYRIGHT](musl.txt) from the [1.2.5 source](https://musl.libc.org/releases/musl-1.2.5.tar.gz) and [libunwind's license](libunwind.txt) from [the LLVM revision used by Rust](https://github.com/rust-lang/llvm-project/blob/92e03afdfa564c44fe05fac9cc43180df9a9859d/libunwind/LICENSE.TXT).

### Cargo and runtime licenses

Each binary archive additionally contains Cargo dependency notices under `licenses/crates/` and Rust library notices under `licenses/rust/`. The build collects them from the selected toolchain and Cargo's resolved packages for the target. Dependency versions and source checksums are recorded in [Cargo.lock](../Cargo.lock). Review these notices again when updating the toolchain or bundled assets.
