#!/usr/bin/env python3
"""Does this terminal deliver key presses later than a browser does?

You tap the Right arrow 30 times, twice, in this terminal, then the same in
your browser. Both measure how long each tap was held (key down to key up).
Your fingers tap the same way in both, so if the terminal's taps come out
shorter, its key-down events arrive late: the game then sees your holds as
shorter than they are, and auto-repeat (DAS) seems to need a longer hold.

usage: python3 scripts/keytest.py        (run it in the terminal you play in)
"""
import http.server
import json
import os
import re
import select
import statistics
import subprocess
import sys
import termios
import time
import tty

TAPS = 30
KEY = re.compile(rb"\x1b\[(?:1;\d+(?::(\d))?)?C")  # Right arrow, Kitty keyboard protocol

PAGE = """<!doctype html><meta charset="utf-8"><title>key test</title>
<style>body{background:#0e0e12;color:#bebeca;font:20px/1.6 ui-monospace,Menlo,monospace;padding:12vh 8vw}
b{color:#fff}#n{font-size:96px;color:#3caff0;font-weight:800}</style>
<p>Click this page once, then tap <b>→ (Right arrow)</b> the way you tap when you play.</p>
<p id="what">Round 1 of 2</p><div id="n">0 / __TAPS__</div>
<script>
const TAPS = __TAPS__, rounds = [[], []]; let round = 0, down = null;
addEventListener("keydown", e => { if (e.key === "ArrowRight") { e.preventDefault(); if (!e.repeat && down === null) down = e.timeStamp; } });
addEventListener("keyup", e => {
  if (e.key !== "ArrowRight" || down === null || round > 1) return;
  rounds[round].push(e.timeStamp - down); down = null;
  document.getElementById("n").textContent = rounds[round].length + " / " + TAPS;
  if (rounds[round].length < TAPS) return;
  round++;
  if (round === 1) { document.getElementById("what").textContent = "Round 2 of 2: again"; document.getElementById("n").textContent = "0 / " + TAPS; return; }
  document.getElementById("what").textContent = "Done. Go back to the terminal."; document.getElementById("n").textContent = "✓";
  fetch("/result", { method: "POST", body: JSON.stringify(rounds) });
});
</script>""".replace("__TAPS__", str(TAPS))


def terminal_round(label):
    """Collects TAPS hold durations (ms) of the Right arrow. None if Esc is pressed."""
    sys.stdout.write(f"\r\n{label}: tap → (Right arrow) {TAPS} times, the way you tap when you play.\r\n")
    sys.stdout.flush()
    fd = sys.stdin.fileno()
    holds, down, buffer = [], None, b""
    while len(holds) < TAPS:
        if not select.select([fd], [], [], 0.5)[0]:
            continue
        now = time.monotonic()
        buffer += os.read(fd, 4096)
        if buffer in (b"\x1b", b"\x03") or b"\x1b[27u" in buffer or b"\x1b[27;" in buffer:
            return None
        for match in KEY.finditer(buffer):
            kind = match.group(1) or b"1"
            if kind == b"1" and down is None:
                down = now
            elif kind == b"3" and down is not None:
                holds.append((now - down) * 1000)
                down = None
                sys.stdout.write(f"\r  {len(holds):>2} / {TAPS}")
                sys.stdout.flush()
        # Keep only an unfinished escape sequence for the next read.
        cut = buffer.rfind(b"\x1b")
        buffer = buffer[cut:] if cut >= 0 and not KEY.fullmatch(buffer[cut:]) and len(buffer) - cut < 12 else b""
    return holds


def terminal_part():
    fd = sys.stdin.fileno()
    saved = termios.tcgetattr(fd)
    try:
        tty.setraw(fd)
        # The same keyboard mode the game asks for: press, repeat and release events.
        sys.stdout.write("\x1b[>15u")
        sys.stdout.flush()
        first = terminal_round("Terminal, round 1 of 2")
        second = terminal_round("Terminal, round 2 of 2") if first else None
        return first, second
    finally:
        sys.stdout.write("\x1b[<u\r\n")
        sys.stdout.flush()
        termios.tcsetattr(fd, termios.TCSADRAIN, saved)


def browser_part():
    result = {}

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            body = PAGE.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            result["rounds"] = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            self.send_response(204)
            self.end_headers()

        def log_message(self, *args):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    url = f"http://127.0.0.1:{server.server_address[1]}/"
    print(f"\nNow the same in your browser (use the one you play Jstris in):\n  {url}")
    if sys.platform == "darwin" and not os.environ.get("KEYTEST_NO_OPEN"):
        subprocess.run(["open", url], check=False)
    server.timeout = 1
    deadline = time.time() + 300
    while "rounds" not in result and time.time() < deadline:
        server.handle_request()
    server.server_close()
    return result.get("rounds")


def summary(name, holds):
    return f"  {name:<20} median {statistics.median(holds):6.1f} ms   (middle half {sorted(holds)[len(holds) // 4]:.0f} to {sorted(holds)[3 * len(holds) // 4]:.0f})"


def main():
    if not sys.stdin.isatty():
        sys.exit("Run this in a terminal.")
    first, second = terminal_part()
    if not first or not second:
        sys.exit("Cancelled, or this terminal sent no key-release events (the game would say LEGACY INPUT).")
    rounds = browser_part()
    if not rounds:
        sys.exit("No result came back from the browser.")
    terminal, browser = first + second, rounds[0] + rounds[1]
    gap = statistics.median(browser) - statistics.median(terminal)
    noise = max(
        abs(statistics.median(first) - statistics.median(second)),
        abs(statistics.median(rounds[0]) - statistics.median(rounds[1])),
    )
    print("\nHow long each tap was held:")
    for name, holds in (("terminal round 1", first), ("terminal round 2", second), ("browser round 1", rounds[0]), ("browser round 2", rounds[1])):
        print(summary(name, holds))
    limit = max(noise, 5)
    side = "shorter" if gap > 0 else "longer"
    print(f"\nTaps come out {abs(gap):.1f} ms {side} in the terminal than in the browser.")
    print(f"Your own round-to-round variation was {noise:.1f} ms, so differences below that mean nothing.")
    if gap > limit:
        print(f"=> Key presses reach the terminal about {gap:.0f} ms late compared with releases.")
        print("   The game sees your holds as shorter than they are, so auto-repeat seems to start late.")
        print(f"   Lowering DAS by about {gap:.0f} ms in the game's Settings makes a hold feel as it does in Jstris.")
    elif gap < -limit:
        print(f"=> Key releases reach the terminal about {-gap:.0f} ms late compared with presses.")
        print("   The piece keeps moving for that long after you let go.")
    else:
        print("=> The terminal delivers presses and releases as evenly as the browser does.")
        print("   A hold is seen at its true length; what remains is how late the picture is drawn.")
    folder = os.path.join(os.path.expanduser("~"), ".config", "tetris-io")
    os.makedirs(folder, exist_ok=True)
    out = os.path.join(folder, "keytest-result.json")
    with open(out, "w") as file:
        json.dump({"terminal": [first, second], "browser": rounds, "gap_ms": gap, "noise_ms": noise}, file)
    print(f"\nSaved to {out}")


if __name__ == "__main__":
    main()
