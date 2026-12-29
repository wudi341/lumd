"""Build locked release packages from a clean checkout, using native desktop runners."""
import argparse
from datetime import datetime, timezone
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
LINUX = "x86_64-unknown-linux-musl"
DESKTOP = (
    "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc",
    "x86_64-apple-darwin", "aarch64-apple-darwin",
)


def output(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, encoding="utf8").strip()


def build(root, target, version):
    if output("rustc", "--version").split()[1] != "1.101.0":
        raise SystemExit("Release notices target Rust 1.101.0. Set RUSTUP_TOOLCHAIN=1.101.0.")
    if target in DESKTOP and f"host: {target}" not in output("rustc", "-vV").splitlines():
        raise SystemExit(f"Use a native Rust toolchain for {target}")
    cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    rustup = Path(os.environ.get("RUSTUP_HOME", Path.home() / ".rustup")).resolve()
    paths = [(cargo, "/cargo"), (root, "/lumd"), (rustup, "/rustup")]
    flags = [f"--remap-path-prefix={source}={dest}" for source, dest in paths]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags),
               CARGO_TARGET_DIR=str(root / "target"))
    options = ["--release", "--locked", "--target", target]
    if target in DESKTOP:
        subprocess.run(["cargo", "test", *options], cwd=root, env=env, check=True)
    subprocess.run(["cargo", "build", *options], cwd=root, env=env, check=True)
    binary = root / "target" / target / "release" / ("lumd.exe" if "windows" in target else "lumd")
    if output(binary, "--version") != f"lumd {version}":
        raise SystemExit("Binary version does not match Cargo.toml")
    print(hashlib.sha256(binary.read_bytes()).hexdigest(), binary.relative_to(root))
    return binary


def notices(root, target):
    metadata = json.loads(output("cargo", "metadata", "--locked", "--offline",
                                 "--format-version", "1", "--filter-platform", target, cwd=root))
    files = {}
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        directory = Path(package["manifest_path"]).parent
        name = f"{package['name']}-{package['version']}"
        texts = [p for p in directory.iterdir() if p.is_file() and
                 p.name.upper().startswith(("LICENSE", "UNLICENSE", "COPYING", "COPYRIGHT", "NOTICE"))]
        if not texts:
            raise SystemExit(f"No bundled license found for {name}")
        for path in texts:
            files[f"licenses/crates/{name}/{path.name}"] = path
    rust = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust"
    files["licenses/rust/COPYRIGHT-library.html"] = rust / "COPYRIGHT-library.html"
    for path in (rust / "licenses").iterdir():
        files[f"licenses/rust/licenses/{path.name}"] = path
    return files


def archive(dist, folder, files, stamp, windows=False):
    for name, source in files.items():
        if source.is_symlink() or not source.is_file():
            raise SystemExit(f"Unexpected archive entry {name}")
    if windows:
        path = dist / f"{folder}.zip"
        when = datetime.fromtimestamp(stamp, timezone.utc).timetuple()[:6]
        with zipfile.ZipFile(path, "w") as package:
            for name, source in sorted(files.items()):
                info = zipfile.ZipInfo(f"{folder}/{name}", when)
                info.create_system = 3
                info.external_attr = 0o100644 << 16
                package.writestr(info, source.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    else:
        path = dist / f"{folder}.tar.gz"
        with path.open("wb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as gz:
            with tarfile.open(fileobj=gz, mode="w") as tar:
                for name, source in sorted(files.items()):
                    info = tarfile.TarInfo(f"{folder}/{name}")
                    info.mode = 0o755 if name == "lumd" else 0o644
                    info.size = source.stat().st_size
                    info.mtime = stamp
                    with source.open("rb") as data:
                        tar.addfile(info, data)
    return path


def smoke_test(path, folder, binary, version, root):
    # Exercise the actual extracted file in a path containing non-ASCII and spaces.
    with tempfile.TemporaryDirectory() as tmp:
        dest = Path(tmp) / "本地 test"
        shutil.unpack_archive(path, dest)
        unpacked = dest / folder
        exe = unpacked / binary.name
        if exe.read_bytes() != binary.read_bytes() or output(exe, "--version") != f"lumd {version}":
            raise SystemExit("Packaged program does not match the native build")
        for name in ["LICENSE", "LICENSE.glow", "Cargo.lock"]:
            if (unpacked / name).read_bytes() != (root / name).read_bytes():
                raise SystemExit(f"Incorrect archived {name}")
        sample = unpacked / "bench/sample.md"
        for width, snapshot in [(24, "grid"), (80, "wide")]:
            args = [exe, "-s", "plain", "-w", str(width)]
            expected = (root / f"tests/snapshots/{snapshot}.txt").read_bytes()
            file_output = subprocess.check_output([*args, sample], timeout=30)
            stdin_output = subprocess.check_output([*args, "-"], input=sample.read_bytes(), timeout=30)
            if file_output != expected or stdin_output != expected:
                raise SystemExit(f"Packaged CLI differs from the {snapshot} snapshot")
        print("Extracted package passed version, license, file and stdin checks:", path.name)


def package(root, target, version, binary):
    if output("git", "status", "--porcelain", cwd=root):
        raise SystemExit("Commit project changes before packaging")
    stamp = int(output("git", "log", "-1", "--format=%ct", cwd=root))
    names = output("git", "ls-files", "-z", cwd=root).split("\0")
    source = {name: root / name for name in names if name}
    dist = root / "target/dist"
    dist.mkdir(parents=True, exist_ok=True)
    archives = []
    if target == LINUX:
        archives.append(archive(dist, f"lumd-{version}-source", source, stamp))
    else:
        # The original tag predates desktop downloads. Only refresh install docs.
        for name in ("README.md", "docs/QUICKSTART.md", "licenses/README.md"):
            source[name] = ROOT / name
    folder = f"lumd-{version}-{target}"
    files = {**source, **notices(root, target), binary.name: binary}
    path = archive(dist, folder, files, stamp, windows="windows" in target)
    smoke_test(path, folder, binary, version, root)
    archives.append(path)
    sums = "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in archives)
    manifest = "SHA256SUMS" if target == LINUX else f"{path.name}.sha256"
    (dist / manifest).write_bytes(sums.encode("ascii"))
    print(sums, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build-only", action="store_true", help="prepare binary for benchmarking")
    parser.add_argument("--source", type=Path, default=ROOT, help="clean tagged checkout")
    parser.add_argument("--target", choices=(LINUX, *DESKTOP), default=LINUX)
    args = parser.parse_args()
    root = args.source.resolve()
    version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf8"))["package"]["version"]
    binary = build(root, args.target, version)
    if not args.build_only:
        package(root, args.target, version, binary)
