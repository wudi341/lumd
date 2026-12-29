"""Linux PTY integration tests. Run after cargo build --release."""
import fcntl
import os
from pathlib import Path
import re
import select
import signal
import struct
import subprocess
import tempfile
import termios
import time
import unittest


BINARY = Path(os.environ.get("LUMD_BIN", Path(__file__).resolve().parents[1] / "target/release/lumd")).resolve()
SOURCE = "# 初页\n\n正文一\n\n定位 👩‍💻 café 这是缩放时应该保留的段落\n\n" + "翻页内容\n\n" * 8 + "最后"
SGR = re.compile(r"\x1b\[[0-9;]*m")


class Terminal(unittest.TestCase):
    def resize(self, width, height):
        size = struct.pack("HHHH", height, width, 0, 0)
        fcntl.ioctl(self.master, termios.TIOCSWINSZ, size)

    def start(self, directory, *args, pipe=False, controlling=True):
        self.master, slave = os.openpty()
        self.addCleanup(os.close, slave)
        self.addCleanup(lambda: self.master is not None and os.close(self.master))
        self.resize(48, 5)
        self.original = termios.tcgetattr(self.master)

        def controlling_tty():
            os.setsid()
            if controlling:
                fcntl.ioctl(1, termios.TIOCSCTTY, 0)

        self.child = subprocess.Popen(
            [BINARY, "-s", "plain", *args], cwd=directory,
            stdin=subprocess.PIPE if pipe else slave, stdout=slave, stderr=slave,
            preexec_fn=controlling_tty,
        )
        self.addCleanup(self.child.wait)
        self.addCleanup(self.child.kill)
        if pipe:
            self.child.stdin.write(SOURCE.encode())
            self.child.stdin.close()

    def frame(self, key=None):
        if key:
            os.write(self.master, key)
        self.assertTrue(select.select([self.master], [], [], 3)[0], "no repaint")
        raw = os.read(self.master, 65536)
        while select.select([self.master], [], [], 0.05)[0]:
            raw += os.read(self.master, 65536)
        self.assertIn(b"\x1b[2J", raw)
        screen = SGR.sub("", raw.decode().rsplit("\x1b[2J", 1)[-1])
        return re.split(r"\x1b\[\d+;1H", screen)[1:]

    def quit(self, key):
        os.write(self.master, key)
        self.check_exit(0)

    def check_exit(self, status):
        self.assertEqual(self.child.wait(timeout=3), status)
        self.assertEqual(termios.tcgetattr(self.master), self.original)
        self.assertTrue(select.select([self.master], [], [], 1)[0])
        tail = os.read(self.master, 65536)
        self.assertIn(b"\x1b[?25h", tail)
        self.assertIn(b"\x1b[?1049l", tail)

    def test_browse_and_resize(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "资料").mkdir()
            (root / "资料/晨读.MD").write_text(SOURCE, encoding="utf8")
            (root / "ignored.txt").touch()
            (root / ".hidden.md").touch()
            (root / "link.md").symlink_to(root / "资料/晨读.MD")
            (root / "notes.md").touch()
            self.start(root)
            self.assertEqual(self.frame()[:-1], ["资料/", "notes.md"])
            self.assertIn("晨读.MD", self.frame(b"\r"))
            self.assertEqual(self.frame(b"\r")[0], "# 初页")
            anchor = self.frame(b" ")[0]
            self.assertTrue(anchor.startswith("定位 👩‍💻"))
            self.resize(12, 4)
            narrow = self.frame()
            self.assertTrue(narrow[0].startswith("定位 👩‍💻"))
            self.assertGreater(len(narrow), 2)
            self.resize(48, 5)
            self.assertEqual(self.frame()[0], anchor)
            self.assertEqual(self.frame(b"b")[0], "# 初页")
            self.assertEqual(self.frame(b"G")[-2], "最后")
            self.resize(48, 3)
            self.assertEqual(self.frame()[-2], "最后")
            self.resize(1, 1)
            self.assertEqual(self.frame(), ["�"])
            self.resize(48, 5)
            self.assertEqual(self.frame()[-2], "最后")
            self.assertIn("晨读.MD", self.frame(b"\x7f"))
            self.assertIn("资料/", self.frame(b"\x7f"))
            self.assertTrue(self.frame(b"j")[-1].startswith("2/2"))
            self.quit(b"q")

    def test_signal_in_pager(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.assertEqual(self.frame()[0], "# 初页")
        self.child.send_signal(signal.SIGTERM)
        self.check_exit(-signal.SIGTERM)

    def test_shutdown_without_controlling_terminal(self):
        # A PTY can supply stdin/out even when the session has no /dev/tty.
        sample = Path(__file__).resolve().parents[1] / "bench/sample.md"
        self.start(BINARY.parent, "-p", sample, controlling=False)
        self.assertEqual(self.frame()[0], "# 晨读笔记")
        self.child.send_signal(signal.SIGTERM)
        self.check_exit(-signal.SIGTERM)

    def test_terminal_disconnect(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.frame()
        os.close(self.master)
        self.master = None
        self.assertEqual(self.child.wait(timeout=3), -signal.SIGHUP)

    def test_shutdown_during_partial_escape_sequence(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.frame()
        os.write(self.master, b"\x1b[")
        self.assertFalse(select.select([self.master], [], [], 0.15)[0])
        self.child.send_signal(signal.SIGTERM)
        self.check_exit(-signal.SIGTERM)

    def test_shutdown_with_blocked_output(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "full.md"
            path.write_text(("a" * 175 + "  \n") * 220, encoding="utf8")
            self.start(directory, "-p", path)
            self.frame()
            self.resize(180, 160)
            # Leave the master unread until the large repaint fills the PTY.
            self.assertTrue(select.select([self.master], [], [], 3)[0])
            with self.assertRaises(subprocess.TimeoutExpired):
                self.child.wait(timeout=0.15)
            self.child.send_signal(signal.SIGTERM)
            self.assertEqual(self.child.wait(timeout=3), -signal.SIGTERM)
            self.assertEqual(termios.tcgetattr(self.master), self.original)

    def test_signal_in_browser(self):
        with tempfile.TemporaryDirectory() as directory:
            self.start(directory)
            self.assertIn("(empty)", self.frame())
            self.child.send_signal(signal.SIGHUP)
            self.check_exit(-signal.SIGHUP)

    def test_navigation_while_whole_document_fits(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.frame()
        self.assertEqual(self.frame(b"G")[-2], "最后")
        for key, ref, index in [(b"g", "# 初页", 0), (b"G", "最后", -2),
                                (b"\x1b[H", "# 初页", 0), (b"\x1b[F", "最后", -2)]:
            self.resize(48, 60)
            self.frame()
            self.frame(key)
            self.resize(48, 5)
            self.assertEqual(self.frame()[index], ref, key)
        self.quit(b"q")

    def test_changed_entries_and_bad_input_allow_return(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            entry = root / "a.md"
            entry.write_bytes(b"\xff")
            (root / "b.md").write_text("second document")
            self.start(root)
            self.frame()
            for change in ("invalid", "removed", "symlink", "fifo"):
                if change == "removed":
                    entry.unlink()
                elif change == "symlink":
                    entry.symlink_to(root / "b.md")
                elif change == "fifo":
                    entry.unlink()
                    os.mkfifo(entry)
                frame = self.frame(b"\r")
                self.assertEqual(frame[:-1], ["a.md", "b.md"], change)
                self.assertNotIn("Enter open", frame[-1], change)
            self.frame(b"j")
            self.assertEqual(self.frame(b"\r")[0], "second document")
            self.quit(b"q")

    def test_reopen_and_reflow(self):
        """Set LUMD_SOAK_CYCLES to run a longer Linux resource check."""
        cycles = int(os.environ.get("LUMD_SOAK_CYCLES", 4))
        self.assertGreaterEqual(cycles, 2)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "文档.md").write_text("\n\n".join([SOURCE] * 8), encoding="utf8")
            self.start(root)
            self.frame()
            info = Path("/proc") / str(self.child.pid)
            usage = []
            start = time.monotonic()
            for _ in range(cycles):
                self.assertEqual(self.frame(b"\r")[0], "# 初页")
                self.resize(12, 4)
                self.assertEqual(self.frame()[0], "# 初页")
                self.assertEqual(self.frame(b"G")[-2], "最后")
                self.resize(48, 5)
                self.assertEqual(self.frame()[-2], "最后")
                self.assertEqual(self.frame(b"\x7f")[0], "文档.md")
                status = (info / "status").read_text()
                rss = int(re.search(r"VmRSS:\s+(\d+)", status).group(1))
                usage.append((len(list((info / "fd").iterdir())), rss))
            self.quit(b"q")
            fds, memory = zip(*usage)
            self.assertEqual(min(fds), max(fds))
            self.assertLessEqual(max(memory) - min(memory), 4096)
            if cycles > 4:
                print(f"{cycles} cycles in {time.monotonic()-start:.1f}s, "
                      f"FDs {max(fds)}, RSS {min(memory)}–{max(memory)} KiB")

    def test_external_interrupt(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.frame()
        self.child.send_signal(signal.SIGINT)
        self.check_exit(-signal.SIGINT)

    def test_stdin_pager_reads_keys_from_terminal(self):
        self.start(BINARY.parent, "-p", "-", pipe=True)
        self.assertEqual(self.frame()[0], "# 初页")
        self.assertEqual(self.frame(b"G")[-2], "最后")
        self.quit(b"\x03")


if __name__ == "__main__":
    unittest.main()
