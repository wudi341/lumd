"""Build the Linux release binary and package the committed project."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tomllib


ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-unknown-linux-musl"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
BINARY = ROOT / "target" / TARGET / "release/lumd"
DIST = ROOT / "target/dist"


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def build():
    if output("rustc", "--version").split()[1] != "1.101.0":
        raise SystemExit("Release notices target Rust 1.101.0. Set RUSTUP_TOOLCHAIN=1.101.0.")
    # Remap absolute build paths in diagnostics embedded by Rust.
    cargo = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    rustup = Path(os.environ.get("RUSTUP_HOME", Path.home() / ".rustup")).resolve()
    paths = [(cargo, "/cargo"), (ROOT, "/lumd"), (rustup, "/rustup")]
    flags = [f"--remap-path-prefix={source}={dest}" for source, dest in paths]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags),
               CARGO_TARGET_DIR=str(ROOT / "target"))
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET],
                   cwd=ROOT, env=env, check=True)
    if output(BINARY, "--version") != f"lumd {VERSION}":
        raise SystemExit("Binary version does not match Cargo.toml")
    print(hashlib.sha256(BINARY.read_bytes()).hexdigest(), BINARY.relative_to(ROOT))


def notices():
    metadata = json.loads(output("cargo", "metadata", "--locked", "--offline",
                                 "--format-version", "1", "--filter-platform", TARGET))
    files = {}
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        directory = Path(package["manifest_path"]).parent
        name = f"{package['name']}-{package['version']}"
        texts = [p for p in directory.iterdir() if p.is_file() and
                 p.name.startswith(("LICENSE", "UNLICENSE", "COPYING", "COPYRIGHT", "NOTICE"))]
        if not texts:
            raise SystemExit(f"No bundled license found for {name}")
        for path in texts:
            files[f"licenses/crates/{name}/{path.name}"] = path
    rust = Path(output("rustc", "--print", "sysroot")) / "share/doc/rust"
    files["licenses/rust/COPYRIGHT-library.html"] = rust / "COPYRIGHT-library.html"
    for path in (rust / "licenses").iterdir():
        files[f"licenses/rust/licenses/{path.name}"] = path
    return files


def archive(folder, files, stamp):
    path = DIST / f"{folder}.tar.gz"
    with path.open("wb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w") as tar:
            for name, source in sorted(files.items()):
                if source.is_symlink() or not source.is_file():
                    raise SystemExit(f"Unexpected archive entry {name}")
                info = tarfile.TarInfo(f"{folder}/{name}")
                info.mode = 0o755 if name == "lumd" else 0o644
                info.size = source.stat().st_size
                info.mtime = stamp
                with source.open("rb") as data:
                    tar.addfile(info, data)
    return f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n"


def package():
    if output("git", "status", "--porcelain"):
        raise SystemExit("Commit project changes before packaging")
    stamp = int(output("git", "log", "-1", "--format=%ct"))
    names = output("git", "ls-files", "-z").split("\0")
    source = {name: ROOT / name for name in names if name}
    DIST.mkdir(parents=True, exist_ok=True)
    sums = archive(f"lumd-{VERSION}-source", source, stamp)
    binary = {**source, **notices(), "lumd": BINARY}
    sums += archive(f"lumd-{VERSION}-{TARGET}", binary, stamp)
    (DIST / "SHA256SUMS").write_text(sums, encoding="ascii")
    print(sums, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build-only", action="store_true", help="prepare binary for benchmarking")
    args = parser.parse_args()
    build()
    if not args.build_only:
        package()
