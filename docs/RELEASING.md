# 验证、构建与发布

发行版以 `Cargo.toml` 为版本来源，Git 标签使用前缀 `v`。包内含当前项目源码、锁文件、许可证和基准数据。构建脚本只生成文件，常规 CI 只有读取权限。发布使用另一个手动触发的工作流。

## 1. 测试源码

在干净的 Git 检出目录中工作。首版最低 Rust 版本为 1.89。CI 使用标准 Linux、macOS 和 Windows 运行器测试稳定版 Rust，另有一个 Linux 最低版本任务。Linux 静态包在独立任务中构建。查看具体工作流时应区分配置、交叉检查和真正运行过的测试。

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo +1.89.0 test --locked
```

可在 Linux 上做额外的类型和依赖检查。这两个命令不执行目标系统的程序。

```sh
rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
cargo check --locked --all-targets --target x86_64-pc-windows-gnu
cargo check --locked --all-targets --target aarch64-apple-darwin
```

## 2. 构建并运行候选包

使用 Linux x86-64、Rust 1.101.0、Python 3.11+、cc 和 Git。使用 Rust 发行工具链的标准库及其许可文件。更新工具链或 syntect 时重新核对 [licenses](../licenses/README.md) 内记录的版本、语法和主题来源。

```sh
rustup toolchain install 1.101.0 --profile minimal --component rustfmt,clippy --target x86_64-unknown-linux-musl
export RUSTUP_TOOLCHAIN=1.101.0
python3 -m venv target/verification
target/verification/bin/python -m pip install wcwidth==0.9.4
python3 scripts/release.py --build-only
export LUMD_BIN=target/x86_64-unknown-linux-musl/release/lumd
cargo test --locked --release --target x86_64-unknown-linux-musl
python3 scripts/release.py --build-only
python3 tests/terminal.py -v
target/verification/bin/python tests/widths.py
LUMD_SOAK_CYCLES=1200 python3 tests/terminal.py -v Terminal.test_reopen_and_reflow
```

最后一次构建确保验收和打包使用相同的编译路径映射。PTY 长测每轮打开文档、收窄、跳转到末页、恢复窗口、返回目录，在 Linux `/proc` 中采集该进程的 RSS 和文件描述符数。描述符数量应稳定，轮间 RSS 波动应在 4 MiB 以内。它只验证该工作负载和采样时段。

## 3. 基准、依赖与隐私

在同一台空闲机器上运行[对比脚本](../bench/compare.py)。核对两个程序的路径、版本、输入和二进制摘要。先查看结果再更新 [原始数据](../bench/report.json) 和 [报告](BENCHMARK.md)。切勿把编译、其他压力测试或终端绘制时间混入结果。

```sh
target/verification/bin/python bench/compare.py --rounds 20 --glow /path/to/glow --lumd "$LUMD_BIN" > target/report.json
cargo audit --deny yanked --deny unsound
actionlint .github/workflows/ci.yml
gitleaks git --redact=100 --no-banner .
```

参考工具版本为 cargo-audit 0.23.0、actionlint 1.7.12 和 Gitleaks 8.30.1。逐条评估审计警告，检查依赖升级、许可与已知风险。核对作者与提交者使用可公开的名称和邮箱，检查 Git 历史、构建路径、忽略文件以及将要发布的完整内容。凭据、用户文档和本地工具目录不得进入仓库或交付包。

## 4. 从验收提交打包

更新 README、发布说明和 HANDOFF，提交代码、锁文件及报告，确保工作区干净。脚本使用 Git 跟踪的文件，归一化归档时间、属主与权限。二进制包额外包含由 Cargo 元数据解析出的依赖及 Rust 标准库许可。构建系统和工具链不同仍可能产生不同的可执行文件。

```sh
python3 scripts/release.py
(cd target/dist && sha256sum --check SHA256SUMS)
mkdir -p target/verify
tar -xzf target/dist/lumd-0.1.0-x86_64-unknown-linux-musl.tar.gz -C target/verify
cd target/verify/lumd-0.1.0-x86_64-unknown-linux-musl
./lumd --version
./lumd -w 24 bench/sample.md | diff - tests/snapshots/grid.txt
./lumd - < bench/sample.md | diff - tests/snapshots/wide.txt
gitleaks dir --redact=100 --no-banner .
```

解包测试应在新的空目录中运行。检查二进制 SHA-256 与基准报告一致，且归档无绝对路径、符号链接、构建机用户信息或敏感数据。源码包应能使用随附的锁文件重新构建。发现未解决的发布阻塞问题应停止发布。

## 5. 维护者发布

仅使用获授权的仓库及账号。首次发布需新建一个不重名的独立公开仓库，不能复用已有仓库。确认将要推送的提交与验收过的 Git 文件树相同，确认目标和标签没有冲突。只推送已验收的分支及对应标签，不强推。首次创建 Release 时，待所需 CI 完成后附上 Linux 和源码包、`SHA256SUMS` 以及发布说明。为 v0.1.0 添加其他平台的步骤见第 6 节。

[发布工作流](../.github/workflows/release.yml)只接受账号所有者在 `main` 上的手动触发。传入已有的版本标签、通过 CI 的完整提交 SHA、验收时的 `SHA256SUMS` 文件本身的 SHA-256 和 Markdown 版本说明。以下示例需从已有标签和对应验收包的检出目录运行，并将版本说明保存在仓库外。

```sh
tag=v0.1.0
gh workflow run release.yml --ref main \
  -f tag="$tag" \
  -f revision="$(git rev-parse "$tag^{commit}")" \
  -f checksums="$(sha256sum target/dist/SHA256SUMS | cut -d' ' -f1)" \
  -F notes=@../RELEASE-NOTES.md
```

构建任务以只读权限核对标签及 CI，使用指定提交重新生成归档，验证摘要。发布任务在独立运行器上再次核验两个文件及标签，仅为创建 Release 使用仓库内容写权限。已有同名草稿或正式版本时会停止。常规推送、标签推送和 PR 都不会触发发布。

发布后从公开地址回读仓库、提交、标签、Release、资产名与校验和，确认标签对应通过验收的提交。若授权不足、CI 失败或链接无法核实，按实际完成的步骤记录状态，不将本地标签视作已发布。

## 6. 为现有 v0.1.0 补充 Windows 与 macOS 包

[原生打包工作流](../.github/workflows/desktop.yml)由仓库所有者在主分支手动运行，限定 v0.1.0、原提交和已有 Release ID。不能用它创建其他版本。Linux、源码包及标签保持不变。现有 v0.1.0 已执行过本节流程，不要重复上传。复核历史产物时使用打包工具提交 `0fa3937` 及程序提交 `70973ef`。

1. 不填输入运行构建。四个原生运行器各自检出同一标签，使用 Rust 1.101.0 和锁文件运行 release 测试，生成 ZIP 或 tar.gz。程序源码来自原标签，安装和署名说明来自打包脚本所在的主分支提交。
2. 各运行器验证架构与编译器、程序版本、许可文件、两种宽度的文件和管道输出，并执行独立计宽。Windows 使用 PowerShell 复验解压，macOS 使用 shasum、tar 和 lipo。
3. 核对四个任务成功，下载并检查工作流产物。保留原校验文件的两条记录，依次追加 macOS ARM64、macOS Intel、Windows ARM64、Windows x64 的摘要和文件名。计算合并后的 `SHA256SUMS` 文件自身的 SHA-256。
4. 在相同主分支提交上再次手动运行，输入已核验的构建运行 ID 与合并文件摘要。独立发布任务不执行程序或检出工程源码，核对成功的构建、未变动的标签、原文件及校验值，只增加新包。新清单上传并校验后才替换旧清单。
5. 回读正式 Release，核实两个原压缩包未被替换。下载六份归档和校验文件，确认清单完整、内容逐字节一致，并同步 Release 页面上的安装说明。
