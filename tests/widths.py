"""Independent display-width and color-invariance checks (requires wcwidth)."""
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import random
import re
import subprocess
import unittest

import wcwidth


ROOT = Path(__file__).resolve().parents[1]
BINARY = Path(os.environ.get("LUMD_BIN", ROOT / "target/release/lumd")).resolve()
SGR = re.compile(r"\x1b\[[0-9;:]*m")
TOKENS = [
    "界", "，", "。", "全角Ａ", "（", "“", "”", "）", "\u3000", "👩‍💻", "🇨🇳",
    "👍🏽", "1️⃣", "e\u0301", "café", "x", "Z9", "•", "क्षि", "\t", "\r\n",
    "\0", "\x1b[2J", "\n", "\\", "<", ">", '"', "|", "   ", "_", ":-", "[",
    "]", "`", "*", "#", "---", "~~", "&#10;", "👨‍👩‍👧‍👦",
]


class Widths(unittest.TestCase):
    def check_document(self, case):
        number, source, width = case
        context = f"sample {number}, width {width}"
        results = []
        for theme in ("plain", "light"):
            run = subprocess.run(
                [BINARY, "-s", theme, "-w", str(width), "-"],
                input=source, capture_output=True, check=True, timeout=10,
            )
            self.assertEqual(run.stderr, b"", context)
            text = run.stdout.decode("utf8")
            if theme != "plain":
                text = SGR.sub("", text)
            self.assertNotRegex(text, r"[\x00-\x09\x0b-\x1f\x7f-\x9f]", context)
            results.append(text)
        self.assertEqual(*results, msg=context)
        lines = results[0].split("\n")
        for line in lines:
            cells = wcwidth.wcswidth(line)
            self.assertTrue(0 <= cells <= width, f"{context}, {cells} cells: {line!r}")
        return len(lines)

    def test_mixed_input(self):
        rng = random.Random(119)
        inputs = ["".join(rng.choices(TOKENS, k=768)).encode() for _ in range(12)]
        widths = [1, 2, 3, 4, 5, 8, 11, 12, 23, 24, 42, 80, 120]
        cases = [(n, source, w) for n, source in enumerate(inputs) for w in widths]
        with ThreadPoolExecutor(max_workers=4) as pool:
            lines = sum(pool.map(self.check_document, cases))
        print(f"{len(cases) * 2} invocations, {lines} lines checked")


if __name__ == "__main__":
    unittest.main()
