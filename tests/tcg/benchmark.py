"""Measure the simulation process inside the guest. No host or compositor counters."""
import base64
import hashlib
import json
import os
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


def run(binary, plan):
    env = dict(os.environ, QT_PLUGIN_PATH="/build", QSG_RENDER_LOOP="basic")
    launches = 5 if plan == "full" else 1
    print("clock ticks", os.sysconf("SC_CLK_TCK"), "plan", plan, flush=True)
    for index in range(launches):
        with tempfile.TemporaryDirectory() as work:
            log = Path(work) / "frames"
            with log.open("wb") as output:
                start = now()
                proc = sp.Popen([binary, "-plugin", "qhframe"], stdin=sp.PIPE, stdout=output, env=env)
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
                time.sleep(8 if plan == "gallery" else 4)
                send("?")
                state = wait("state "+cmd+" ")
                print(*state, flush=True)
                assert list(map(int, state[2:])) == [int(cmd not in "hq"), int(cmd not in "hm"),
                    1100, 700, 460, 510, int(cmd) if cmd.isdigit() else {"a": 1, "z": 5}.get(cmd, 2)]
            try:
                ready = wait("ready ")
                assert ready[2:] == ["1100","700"]
                print("startup", index+1, int(ready[1])-start, "us", flush=True)
                if plan == "gallery":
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
                elif index == launches-1:
                    if plan == "full":
                        for cmd in "hmqb":
                            switch(cmd)
                            profile(proc, cmd)
                    for cmd in "125apz":
                        switch(cmd)
                        print("begin", cmd, now(), flush=True)
                        time.sleep(15)
                        print("end", cmd, now(), flush=True)
                send("x")
                assert proc.wait(timeout=60) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                print(log.read_text(), flush=True)
    print("Measurement complete", flush=True)
