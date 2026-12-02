"""Drives the real tetris-io binary through a pseudo-terminal, for end-to-end checks.

It is a tiny terminal: it answers the questions the game asks at startup, keeps
the characters and colours of every cell, and sends keys the way a terminal
with the Kitty keyboard protocol does (press and release events).

    from harness import App
    game = App("target/release/tetris-io", workdir="/tmp/some-empty-folder")
    game.goto("CHEESE RACE"); game.key(13)        # Enter
    assert game.wait_for("READY")

Settings and scores live in `tetris.db` in the working directory, so give each
run its own folder. `save_cast` writes an asciinema recording of the session.
"""
import codecs
import fcntl
import json
import os
import pty
import re
import select
import struct
import subprocess
import termios
import time
from pathlib import Path

CSI = re.compile(r"\x1b\[([0-9;:?<>=]*)([ -/]*)([@-~])")
UNFINISHED = re.compile(r"\x1b(\[[0-9;:?<>=]*[ -/]*)?")
GARBAGE = (153, 153, 153)


class App:
    def __init__(self, binary, workdir, rows=30, cols=100, args=(), fresh=True):
        self.rows, self.cols = rows, cols
        self.ch = [[" "] * cols for _ in range(rows)]
        self.fg = [[None] * cols for _ in range(rows)]
        self.bg = [[None] * cols for _ in range(rows)]
        self.pos, self.cur_fg, self.cur_bg, self.pending = [0, 0], None, None, ""
        self.decoder = codecs.getincrementaldecoder("utf-8")("replace")
        self.cast, self.t0 = [], time.monotonic()
        workdir = Path(workdir)
        workdir.mkdir(parents=True, exist_ok=True)
        if fresh:
            for file in workdir.glob("tetris.db*"):
                file.unlink()
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        env = {k: v for k, v in os.environ.items() if not k.startswith(("HERDR", "TERM_PROGRAM"))}
        env["TERM"] = "xterm-256color"
        self.process = subprocess.Popen(
            [str(binary), *args], stdin=slave, stdout=slave, stderr=slave,
            cwd=str(workdir), env=env, close_fds=True, start_new_session=True,
        )
        os.close(slave)
        self.master = master
        assert self.wait_for("SOLO", 5), "the menu never appeared:\n" + self.text()

    # ---- the terminal side -------------------------------------------------
    def read(self, timeout):
        """Feeds whatever the game writes for `timeout` seconds into the screen."""
        end = time.monotonic() + timeout
        while True:
            left = end - time.monotonic()
            if left <= 0:
                return
            if not select.select([self.master], [], [], min(left, 0.01))[0]:
                continue
            try:
                data = os.read(self.master, 65536)
            except OSError:
                return
            if not data:
                return
            self.cast.append((time.monotonic() - self.t0, data))
            if b"\x1b[?u" in data:
                os.write(self.master, b"\x1b[?0u")
            if b"\x1b[c" in data:
                os.write(self.master, b"\x1b[?62;c")
            if b"\x1b[6n" in data:
                os.write(self.master, b"\x1b[1;1R")
            self._feed(data)

    def _sgr(self, params):
        p = [int(x) if x.isdigit() else 0 for x in re.split("[;:]", params)] if params else [0]
        i = 0
        while i < len(p):
            c = p[i]
            if c == 0:
                self.cur_fg = self.cur_bg = None
            elif c == 39:
                self.cur_fg = None
            elif c == 49:
                self.cur_bg = None
            elif c in (38, 48) and i + 4 < len(p) and p[i + 1] == 2:
                rgb = tuple(p[i + 2:i + 5])
                if c == 38:
                    self.cur_fg = rgb
                else:
                    self.cur_bg = rgb
                i += 4
            elif c in (38, 48) and i + 2 < len(p) and p[i + 1] == 5:
                i += 2
            i += 1

    def _feed(self, raw):
        s = self.pending + self.decoder.decode(raw)
        self.pending, i = "", 0
        while i < len(s):
            c = s[i]
            if c == "\x1b":
                m = CSI.match(s, i)
                if not m:
                    # Cut off by the end of this read (colour sequences run to 40
                    # characters): keep it for the next one.
                    if UNFINISHED.fullmatch(s, i):
                        self.pending = s[i:]
                        return
                    i += 2
                    continue
                params, _, cmd = m.groups()
                if cmd in "Hf" and not params.startswith("?"):
                    a = [int(x) if x.isdigit() else 1 for x in params.split(";")] if params else [1, 1]
                    self.pos = [min(a[0], self.rows) - 1, min(a[1] if len(a) > 1 else 1, self.cols) - 1]
                elif cmd == "m":
                    self._sgr(params)
                elif cmd == "J":
                    for y in range(self.rows):
                        for x in range(self.cols):
                            self.ch[y][x], self.fg[y][x], self.bg[y][x] = " ", None, None
                elif cmd == "K":
                    y = self.pos[0]
                    for x in range(self.pos[1], self.cols):
                        self.ch[y][x], self.fg[y][x], self.bg[y][x] = " ", None, None
                i = m.end()
            elif c == "\r":
                self.pos[1] = 0
                i += 1
            elif c == "\n":
                self.pos[0] = min(self.pos[0] + 1, self.rows - 1)
                i += 1
            elif c < " ":
                i += 1
            else:
                y, x = self.pos
                if x < self.cols:
                    self.ch[y][x], self.fg[y][x], self.bg[y][x] = c, self.cur_fg, self.cur_bg
                    self.pos[1] = x + 1
                i += 1

    def lines(self):
        return ["".join(row).rstrip() for row in self.ch]

    def text(self):
        return "\n".join(self.lines())

    def wait_for(self, needle, timeout=4.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if needle in self.text():
                return True
            self.read(0.03)
        return needle in self.text()

    # ---- the keyboard side -------------------------------------------------
    def key(self, code, wait=0.05, shifted=None):
        """One key by its Unicode code point: 13 Enter, 27 Esc, 32 Space, 127 Backspace."""
        if shifted is None:
            seq = f"\x1b[{code};1:1u\x1b[{code};1:3u"
        else:
            seq = f"\x1b[{code}:{shifted};2:1u\x1b[{code}:{shifted};2:3u"
        os.write(self.master, seq.encode())
        self.read(wait)

    def press(self, code):
        os.write(self.master, f"\x1b[{code};1:1u".encode())

    def release(self, code):
        os.write(self.master, f"\x1b[{code};1:3u".encode())

    def arrow(self, letter, times=1, wait=0.05):
        """Arrow keys: A up, B down, C right, D left."""
        for _ in range(times):
            os.write(self.master, f"\x1b[1;1:1{letter}\x1b[1;1:3{letter}".encode())
            self.read(wait)

    def type(self, text, wait=0.03):
        shifted = {":": ";", "_": "-", "?": "/", "!": "1"}
        for c in text:
            if c in shifted:
                self.key(ord(shifted[c]), wait, ord(c))
            elif c.isupper():
                self.key(ord(c.lower()), wait, ord(c))
            else:
                self.key(ord(c), wait)

    # ---- reading the game --------------------------------------------------
    def selected(self):
        """The title of the open menu slab."""
        for y, line in enumerate(self.lines()):
            if "↑↓" in line or y < 2:
                continue
            m = re.search(r"[◂▸] .*⏎ (play|set)|⏎ select", line)
            if m:
                return "".join(self.ch[y - 2][m.start():]).strip().split("  ")[0]
        return None

    def goto(self, title):
        """Moves the menu selection to the entry with this title."""
        for _ in range(12):
            self.read(0.25)
            if self.selected() == title:
                return
            self.arrow("B")
        raise AssertionError(f"no menu entry {title!r}; on {self.selected()!r}\n{self.text()}")

    def board(self):
        """The player's field: 20 rows of 10 cell colours, None where empty."""
        for y, line in enumerate(self.lines()):
            x = line.find("┏")
            if x >= 0:
                return [
                    [self.fg[y + 1 + r][x + 1 + 2 * c] if self.ch[y + 1 + r][x + 1 + 2 * c] == "█" else None
                     for c in range(10)]
                    for r in range(20)
                ]
        raise AssertionError("no board on screen:\n" + self.text())

    def stat(self, label):
        """A number from the stats beside the board, e.g. stat("Pieces")."""
        m = re.search(rf"{label}\s+([\d,]+)", self.text())
        return int(m.group(1).replace(",", "")) if m else None

    # ---- ending ------------------------------------------------------------
    def alive(self):
        return self.process.poll() is None

    def quit(self):
        """Ctrl+C, then closes the terminal. Returns the exit code."""
        os.write(self.master, b"\x1b[99;5:1u")
        self.read(0.3)
        try:
            code = self.process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            self.process.kill()
            code = self.process.wait()
        os.close(self.master)
        return code

    def save_cast(self, path):
        """Writes the session as an asciinema v2 recording (`agg` turns it into a GIF)."""
        decoder = codecs.getincrementaldecoder("utf-8")("replace")
        with open(path, "w") as out:
            out.write(json.dumps({"version": 2, "width": self.cols, "height": self.rows,
                                  "env": {"TERM": "xterm-256color"}}) + "\n")
            for at, data in self.cast:
                out.write(json.dumps([round(at, 4), "o", decoder.decode(data)]) + "\n")
