"""Measure the simulation process inside the guest. No host or compositor counters."""
import base64
import hashlib
import json
import os
import mmap
import struct
from pathlib import Path
import subprocess as sp
import tempfile
import time


def now():
    return time.monotonic_ns() // 1000


def sample(proc):
    base = Path("/proc") / str(proc.pid)
    fields = (base / "stat").read_text().rsplit(")", 1)[1].split()
    ticks = int(fields[11]) + int(fields[12])
    stamp = now()
    pss = next(int(s.split()[1]) for s in (base / "smaps_rollup").read_text().splitlines()
               if s.startswith("Pss:"))
    return stamp, ticks, pss


def profile(proc, state):
    rows = [sample(proc)]
    for index in range(1, 61):
        due = rows[0][0] + index * 1_000_000
        time.sleep(max(0, (due - now()) / 1e6))
        rows.append(sample(proc))
    for i, row in enumerate(rows):
        print("counter", state, i, *row)
    scale = 1e8 / os.sysconf("SC_CLK_TCK")
    def cpu(a, b):
        return (b[1] - a[1]) * scale / (b[0] - a[0])
    values = [row[2] / 1024 for row in rows[1:]]
    print("metrics", state, json.dumps(dict(seconds=(rows[-1][0]-rows[0][0])/1e6,
          cpu=cpu(rows[0], rows[-1]), peak=max(cpu(a,b) for a,b in zip(rows,rows[1:])),
          pss=sum(values)/len(values), peak_pss=max(values))), flush=True)


class Display:
    """Read KWin's XWD output in this independent guest process."""
    def __init__(self):
        with open("Xvfb_screen0", "rb") as file:
            self.fb = mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ)
        h = struct.unpack_from(">25I", self.fb)
        assert h[1:6] == (7, 2, 24, 1800, 1080) and h[7] == 0 and h[11:13] == (32, 7200)
        self.start = h[0] + 12 * h[19]
        # KWin places Main at 16,16 plus the client's 3,30 border.
        self.stamps = [self.at(x+33, y+3) for x, y in ((19, 46), (1324, 16))]
        self.logos = [self.at(x+34, y+56) for x,y in ((16,16), (347,173), (16,173))]

    def at(self, x, y):
        return self.start + 7200*y + x*4

    def await_logo(self, visible):
        # First Main mint logo on the dark client, even during placement.
        deadline = now() + 25_000_000
        while now() < deadline:
            seen = any(self.fb[i:i+3] == b"\xbd\xe5\x85" and
                       self.fb[i-48:i-45] == b"\x14\x15\x0e" for i in self.logos)
            if seen == visible:
                return now()
            time.sleep(.004)
        raise RuntimeError(f"Logo visibility never reached {visible}")

    def observe(self, phase, seconds):
        logs, gaps = [], []
        previous = [None, None]
        last = now()
        start = last + 500_000
        end = start + seconds*1_000_000
        while last < end + 1_000_000:
            # Both windows in the same poll. Do not print on the sampling path.
            pair = [self.fb[pos:pos+52] for pos in self.stamps]
            stamp = now()
            gaps.append(stamp-last)
            last = stamp
            for index, raw in enumerate(pair):
                if raw[:3] != b"\xaf\x9b\x31" or raw[48:51] != b"\xbd\x35\xae":
                    continue
                value = int.from_bytes(raw[16:19], "little")
                if value ^ int.from_bytes(raw[32:35], "little") != 0xffffff:
                    continue
                if previous[index] != value:
                    previous[index] = value
                    logs.append((index, value >> 8, value & 255, stamp))
            time.sleep(.004)
        print("begin", phase, start)
        print("end", phase, end)
        gaps.sort()
        print("poll", phase, len(gaps), gaps[len(gaps)//2], gaps[len(gaps)*95//100], gaps[-1])
        for row in logs:
            print("pixel", phase, *row)
        print("observed", phase, len(logs), flush=True)
        if not all(any(r[0] == i for r in logs) for i in range(2)):
            raise RuntimeError(f"Missing composited markers {previous}")


def run(binary, plan):
    env = dict(os.environ, QT_PLUGIN_PATH="/build", QSG_RENDER_LOOP="basic")
    display = Display()
    # The comparison boot uses the identical visible-frame boundary.
    # Warm each version once, then reverse the order on alternate pairs.
    order = ["current"] * (5 if plan == "full" else 1)
    if plan == "compare":
        pair = ["baseline", "current"]
        order = pair + (pair + pair[::-1]) * 2 + pair
    print("clock ticks", os.sysconf("SC_CLK_TCK"), "plan", plan, flush=True)
    for index, version in enumerate(order):
        executable = binary if version == "current" else "/build/baseline/omaasus-qt"
        with tempfile.TemporaryDirectory() as work:
            log = Path(work) / "frames"
            with log.open("wb") as output:
                display.await_logo(False)
                start = now()
                args = [executable, "-plugin", "qhframe"]
                if plan == "mock-gallery":
                    args.append("--mock")
                proc = sp.Popen(args, stdin=sp.PIPE, stdout=output, env=env)
            def send(cmd):
                proc.stdin.write(cmd.encode())
                proc.stdin.flush()
            def wait(prefix):
                deadline = now() + 100_000_000
                while now() < deadline and proc.poll() is None:
                    for line in reversed(log.read_text().splitlines()):
                        if line.startswith(prefix):
                            return line.split()
                    time.sleep(.05)
                raise RuntimeError(f"No {prefix}, status {proc.poll()}")
            def switch(cmd):
                send(cmd)
                time.sleep(8 if plan in ("gallery", "mock-gallery") else 4)
                send("?")
                state = wait("state "+cmd+" ")
                print(*state, flush=True)
                assert list(map(int, state[2:])) == [int(cmd not in "hq"), int(cmd not in "hm"),
                    1100, 700, 460, 510, int(cmd) if cmd.isdigit() else {"a": 1, "z": 5}.get(cmd, 2)]
            try:
                visible = display.await_logo(True)
                ready = wait("ready ")
                assert ready[2:] == ["1100","700"]
                print("swapStartup", index+1, int(ready[1])-start, "us")
                print("startup", index+1, visible-start, "us", flush=True)
                if plan == "compare":
                    print("comparison", index//2, version, int(ready[1])-start, visible-start, flush=True)
                elif plan in ("gallery", "mock-gallery"):
                    from screen import png_from_xwd
                    for i, cmd in enumerate("DPGCASFRV"):
                        switch(cmd)
                        if cmd == "F":
                            send("E")
                            time.sleep(3)
                        time.sleep(2)
                        assert proc.poll() is None
                        result = png_from_xwd(Path("Xvfb_screen0"))
                        print("QHFRAME", hashlib.sha256(result).hexdigest(), i, flush=True)
                        encoded = base64.b64encode(result)
                        for offset in range(0, len(encoded), 1024):
                            print("QHPNG", encoded[offset:offset+1024].decode("ascii"))
                        print("Frame complete", i, flush=True)
                elif index == len(order)-1:
                    if plan == "full":
                        for cmd in "hmqb":
                            switch(cmd)
                            profile(proc, cmd)
                    for cmd in ("5z" if plan == "probe" else "125apz"):
                        switch(cmd)
                        display.observe(cmd, 6 if plan == "probe" else 60)
                send("x")
                assert proc.wait(timeout=60) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                print(log.read_text(), flush=True)
    print("Measurement complete", flush=True)
