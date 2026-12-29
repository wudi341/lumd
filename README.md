# lumd

**在窄终端里读 Markdown。** lumd 是一个只读的 Rust 命令行工具，可以直接打印文件、从管道读取、分页，或逐层浏览本地目录。中文、组合重音和连字 emoji 在换行时按字素簇处理。无需外部分页器、专用图标字体或网络服务。

[English quick start](docs/QUICKSTART.md) · [选型与范围](docs/DECISIONS.md) · [与 Glow 的实测对比](docs/BENCHMARK.md) · [工程交接](HANDOFF.md)

## 开始使用

从 [v0.1.0 Release](https://github.com/wudi341/lumd/releases/tag/v0.1.0) 下载对应架构的压缩包和同一版本的 [SHA256SUMS](https://github.com/wudi341/lumd/releases/download/v0.1.0/SHA256SUMS)。把两个文件放进同一目录，在该目录执行以下命令。

| 平台 | 下载文件 |
| --- | --- |
| Windows x64 | [lumd-0.1.0-x86_64-pc-windows-msvc.zip](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-pc-windows-msvc.zip) |
| Windows ARM64 | [lumd-0.1.0-aarch64-pc-windows-msvc.zip](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-aarch64-pc-windows-msvc.zip) |
| macOS · Apple Silicon | [lumd-0.1.0-aarch64-apple-darwin.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-aarch64-apple-darwin.tar.gz) |
| macOS · Intel | [lumd-0.1.0-x86_64-apple-darwin.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-apple-darwin.tar.gz) |
| Linux x86-64 | [lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz](https://github.com/wudi341/lumd/releases/download/v0.1.0/lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz) |

### Windows

在 PowerShell 中运行。命令按系统架构选择文件，校验通过后解压并打开本文。以后可以在解压目录运行 `.\lumd.exe .` 浏览文件，也可将此目录加入用户 PATH。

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

Windows 版依赖 Microsoft Visual C++ v14 运行库。如果启动时提示缺少 `VCRUNTIME140.dll`，请从[微软官方下载页](https://learn.microsoft.com/zh-cn/cpp/windows/latest-supported-vc-redist?view=msvc-170)安装与程序架构匹配的可再发行程序包。

### macOS

在原生终端运行。Apple Silicon 对应 `arm64`，Intel 对应 `x86_64`。若使用 Rosetta 启动终端，`uname -m` 可能显示 `x86_64`。选用 Apple Silicon 包时将 `cpu` 设为 `aarch64`。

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

Windows 包未使用 Authenticode 签名，macOS 包未使用 Apple Developer ID 签名或公证。遇到系统拦截时，可选择下方的源码构建方式。无需关闭系统保护。

### Linux x86-64

```sh
sha256sum --check --ignore-missing SHA256SUMS &&
  tar -xzf lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz &&
  cd lumd-0.1.0-x86_64-unknown-linux-musl && ./lumd -p README.md
```

### 从源码构建

需要 Rust 1.89 或更新版本、Cargo 和本机链接器。运行时无需 Go、Glow 或独立语法文件。

```sh
cargo build --release --locked
./target/release/lumd -w 24 bench/sample.md
cargo install --locked --path .
```

安装后可直接使用 `lumd`。未安装时，把以下命令中的 `lumd` 替换成包内的 `./lumd` 或构建目录下的可执行路径。

```sh
lumd README.md
lumd -p -s light README.md
printf '# 早安\n\n> 中文和 👩‍💻\n' | lumd -
cat bench/sample.md | lumd -p -
lumd -w 40 -s plain README.md > readme.txt
lumd .
```

## 窗口变窄时

用 `lumd -w 24 bench/sample.md` 查看[示例](bench/sample.md)。短列只取所需空间，较长的单元格可以折行。

```text
章节 │ 样本       │ 页码
─────┼────────────┼─────
地名 │ 成都、杭州 │   17
     │ 与乌鲁木齐 │
```

再试 `lumd -w 12 bench/sample.md`。放不下网格时，阅读器为每条记录列出字段。

```text
章节: 地名
样本: 成都、
杭州与乌鲁木
齐
页码: 17
```

长表头、空表头或缺少尾部单元格的窄表使用一份编号表头，以列号对应各条记录。若宽列与高单元格组合会产生大量填充，也会切换到字段模式。

## 命令行

```text
lumd [OPTIONS] [PATH]
```

| 参数 | 行为 |
| --- | --- |
| 不传路径 | stdin 为终端时浏览当前目录。管道或重定向时读取 stdin。 |
| 文件路径 | 读取 UTF-8 普通文件，显式文件优先于同时传入的管道。可用 `--` 分隔以短横线开头的文件名。 |
| `-` | 从 stdin 读至 EOF。请将命名管道等流式输入通过 stdin 传入。 |
| 目录路径 | 要求 stdin 和 stdout 均为终端。列出非隐藏目录及 `.md`、`.markdown`、`.mdown` 文件，忽略扩展名大小写，跳过链接。 |
| `-w N`、`--width N` | 最大显示列数为 1–65535。终端中不超过实际宽度，重定向默认 80 列。 |
| `-s`、`--theme` | `dark`、`light` 或 `plain`。终端默认深色，重定向或非空 `NO_COLOR` 默认纯文本。显式主题优先。 |
| `-p`、`--pager` | 在终端使用内置分页器，重定向时直接输出。管道分页需要控制终端读取按键。 |
| `-h`、`-V` | 帮助与版本。 |

文件读取失败或输入不是 UTF-8 时返回非零状态。下游正常关闭管道时安静退出。

## 交互按键

| 按键 | 作用 |
| --- | --- |
| ↑ / ↓ 或 `k` / `j` | 移动一行 |
| 空格 / `b` 或 PageDown / PageUp | 下一页 / 上一页 |
| `g` / `G` 或 Home / End | 开头 / 末尾 |
| Enter | 打开所选文件或目录 |
| Esc / Backspace | 返回上一级。根目录或单独分页时退出。 |
| `q` / Ctrl-C | 退出整个阅读器 |

状态栏显示选中的序号或可见的最后一行。只有一行高时优先显示正文。窗口变宽或变窄时，以顶部内容块和块内相对位置重排。已选择末页时尽量保持在末尾。

## 排版与限制

- 支持标题、段落、嵌套列表、引用、表格、行内代码及围栏和缩进代码块。使用 syntect 内置语法，按围栏首个语言标签高亮。未知语言或任一行超过 4,096 字节时，整段回退到统一代码色，正文仍完整保留。纯文本模式不加载语法库。
- 普通文字优先按 Unicode 断行机会折行。代码保留空白，制表位按每 4 列展开，以行或行内代码片段的起点计算。
- 极窄时先压缩缩进。整屏放不下的单个字素以 `�` 占一列，放宽窗口后可恢复。采用 unicode-width 默认规则，终端对歧义宽度字符和 emoji 的处理可能不同。
- 输入整体读入内存。管道按块输出，分页时缓存排版行。长文档重排有额外开销。详见[已知限制](HANDOFF.md)。
- 链接只显示文字，图片只显示替代文字，HTML 按文本展示。文档中的终端控制字符经过过滤。无网络抓取、同步、编辑、插件、GUI 或配置文件。

## 验证与发布

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 tests/terminal.py -v
```

最后一项使用 Linux 伪终端和 Python 标准库。快照保存在 [tests/snapshots](tests/snapshots)，`<ESC>` 表示转义符，`␠` 表示代码行末空格。独立计宽、稳定性验证、交叉检查和打包见[构建与发布流程](docs/RELEASING.md)。

## 许可与署名

Copyright (c) 2026 [wudi341](https://github.com/wudi341) and lumd contributors。lumd 采用 [MIT 许可证](LICENSE)。部分命令和交互流程参考 [Glow](https://github.com/charmbracelet/glow)，由 Rust 独立实现，未移植 Go 源码。Glow 的署名为 Copyright (c) 2019-2024 Charmbracelet, Inc。分发时请保留 [Glow 的 MIT 全文](LICENSE.glow)及[所用资源和依赖的许可](licenses/README.md)。
