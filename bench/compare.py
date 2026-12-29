"""Linux: python3 bench/compare.py --glow /path/to/glow > report.json"""
import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import tempfile
from pathlib import Path

import wcwidth

HERE = Path(__file__).resolve().parent
SAMPLE = (HERE / "sample.md").read_bytes()
SGR = re.compile(r"\x1b\[[0-9;:]*m")
# Single characters also detect a truncated cell even if its text wraps.
MARKERS = "晨 翻 核 组 混 风 章 节 样 本 页 码 地 名 路 径 成 齐 7 3 厦 👩‍💻 é 🇨🇳".split()


def output(cmd, env, data=None):
    # Glow prioritizes piped stdin over an explicit filename.
    source = {"stdin": subprocess.DEVNULL} if data is None else {"input": data}
    return subprocess.check_output(cmd, env=env, timeout=60, **source)


def check(cmd, path, width, env):
    args = [*cmd, "-w", str(width)]
    raw = output([*args, path], env)
    text = raw.decode()
    plain = SGR.sub("", text)
    widths = [wcwidth.wcswidth(line) for line in plain.splitlines()]
    return dict(
        file_equals_stdin=raw == output([*args, "-"], env, SAMPLE),
        ansi=plain != text,
        max_columns=max(widths, default=0),
        invalid_lines=sum(n < 0 or n > width for n in widths),
        missing=[m for m in MARKERS if m not in plain],
    )


def measure(helper, cmd, env):
    result = subprocess.run(
        [helper, *cmd], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE, check=True, timeout=60, text=True,
    )
    elapsed, rss = result.stderr.split()
    return float(elapsed), int(rss)


def benchmark(programs, path, repeats, rounds, helper, env):
    samples = {}
    for name, cmd in programs.items():
        # Verify both programs consumed the complete file and prime their caches.
        rendered = output([*cmd, path], env)
        plain = SGR.sub("", rendered.decode())
        expected = ["晨"] if path.stem == "startup" else [*MARKERS, "Hello"]
        failures = [marker for marker in expected if plain.count(marker) != repeats]
        if failures:
            raise RuntimeError(f"{name}: marker counts for {failures} differ in {path.name}")
        samples[name] = dict(output_bytes=len(rendered), seconds=[], peak_kib=[])
    for i in range(rounds + 1):
        order = reversed(programs) if i % 2 else programs
        for name in order:
            sec, rss = measure(helper, [*programs[name], path], env)
            if i:  # discard one timed warmup per program
                samples[name]["seconds"].append(sec)
                samples[name]["peak_kib"].append(rss)
    size = path.stat().st_size
    for result in samples.values():
        times = result["seconds"]
        median = statistics.median(times)
        q1, _, q3 = statistics.quantiles(times, method="inclusive")
        result.update(
            median_ms=round(median * 1000, 3),
            iqr_ms=[round(n * 1000, 3) for n in (q1, q3)],
            median_peak_kib=statistics.median(result["peak_kib"]),
            input_mib_s=round(size / (2**20 * median), 3),
        )
    return dict(input_bytes=size, input_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                programs=samples)


def compare(args, work):
    helper = work / "measure"
    subprocess.run(["cc", "-O2", HERE / "measure.c", "-o", helper], check=True)
    env = dict(HOME=str(work), XDG_CONFIG_HOME=str(work / "config"), LANG="C.UTF-8",
               TERM="xterm-256color", PATH=os.defpath)
    paths = {"glow": args.glow.resolve(), "lumd": args.lumd.resolve()}
    versions = {name: output([path, "--version"], env).decode().strip()
                for name, path in paths.items()}
    report = dict(platform=platform.platform(), python=platform.python_version(),
                  versions=versions, wcwidth=wcwidth.__version__,
                  binary_sha256={name: hashlib.sha256(path.read_bytes()).hexdigest()
                                 for name, path in paths.items()},
                  sample_sha256=hashlib.sha256(SAMPLE).hexdigest(), checks=[], timings=[])
    sample = work / "sample.md"
    sample.write_bytes(SAMPLE)
    for style in ("plain", "dark"):
        cmds = {name: [path, "-s", "ascii" if (name, style) == ("glow", "plain") else style]
                for name, path in paths.items()}
        for width in (80, 24, 12):
            for name, cmd in cmds.items():
                report["checks"].append(dict(style=style, width=width, name=name,
                                             **check(cmd, sample, width, env)))
        programs = {name: [*cmd, "-w", "80"] for name, cmd in cmds.items()}
        for label, count in (("startup", 1), ("sample", 1), ("medium", 32), ("large", 256)):
            path = work / f"{label}.md"
            if label == "startup":
                path.write_bytes("# 晨\n".encode())
            elif count > 1:
                path.write_bytes((SAMPLE + b"\n") * count)
            rounds = args.rounds * (2 if label == "startup" else 1)
            report["timings"].append(dict(style=style, case=label, width=80,
                **benchmark(programs, path, count, rounds, helper, env)))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--glow", type=Path, default=os.getenv("GLOW") or shutil.which("glow"))
    parser.add_argument("--lumd", type=Path, default=HERE.parent / "target/x86_64-unknown-linux-musl/release/lumd")
    parser.add_argument("--rounds", type=int, default=10)
    args = parser.parse_args()
    if not args.glow or args.rounds < 2:
        parser.error("specify --glow and use at least 2 rounds")
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(compare(args, Path(tmp)), ensure_ascii=False, indent=2))
