"""Linux process sampler. A workload reports ready, idle, active on stdout."""
import argparse
import os
from pathlib import Path
import selectors
import statistics
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from virtual import environment


def sample(proc):
    base = Path("/proc") / str(proc.pid)
    stat = (base / "stat").read_text().rsplit(")", 1)[1].split()
    ticks = int(stat[11]) + int(stat[12])
    sizes = {s.split(":")[0]: int(s.split()[1]) for s in
             (base / "smaps_rollup").read_text().splitlines() if s.startswith(("Pss:", "Rss:"))}
    return time.monotonic(), ticks, sizes["Pss"], sizes["Rss"]


def profile(proc, seconds):
    time.sleep(1)
    rows = [sample(proc)]
    while rows[-1][0] - rows[0][0] < seconds:
        time.sleep(0.25)
        rows.append(sample(proc))
    span = rows[-1][0] - rows[0][0]
    cpu = 100 * (rows[-1][1] - rows[0][1]) / os.sysconf("SC_CLK_TCK") / span
    pss, rss = (statistics.median(row[i] for row in rows) / 1024 for i in (2, 3))
    return [round(pss, 2), round(rss, 2), round(cpu, 2)]


def footprint(proc):
    paths = set()
    for line in Path(f"/proc/{proc.pid}/maps").read_text().splitlines():
        fields = line.split(maxsplit=5)
        if len(fields) == 6 and fields[5].startswith("/") and ".so" in Path(fields[5]).name:
            paths.add(Path(fields[5]).resolve())
    print("Mapped shared files:", len(paths), "bytes:", sum(p.stat().st_size for p in paths))
    return paths


def wait(proc, expected):
    with selectors.DefaultSelector() as selector:
        selector.register(proc.stdout, selectors.EVENT_READ)
        if not selector.select(90) or proc.stdout.readline().strip() != expected:
            raise RuntimeError(f"Missing {expected!r}, exit={proc.poll()}")


def guest_clock():
    # High hypervisor steal time makes wall-clock comparisons unreliable.
    fields = Path("/proc/stat").read_text().splitlines()[0].split()
    return sum(map(int, fields[1:9])), int(fields[8])


def run(build, env, count, seconds):
    initial, lost = guest_clock()
    starts = []
    for _ in range(count):
        start = time.monotonic()
        with subprocess.Popen([build / "workload"], env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, bufsize=0) as proc:
            try:
                wait(proc, b"ready")
                starts.append(round((time.monotonic() - start) * 1000, 1))
                if len(starts) == count:
                    print("First swap ms:", starts, "median:", statistics.median(starts))
                    for state in [b"idle", b"active"]:
                        proc.stdin.write(state[:1])
                        wait(proc, state)
                        print(state.decode(), "PSS MiB / RSS MiB / CPU %:", profile(proc, seconds))
                proc.stdin.write(b"q")
                if proc.wait(timeout=30) != 0:
                    raise RuntimeError("unclean shutdown")
            finally:
                if proc.poll() is None:
                    proc.kill()
    # Cross-check the shipping binary, with one visible Dashboard.
    binary = build / "omaasus-qt"
    print("Release bytes:", binary.stat().st_size)
    with subprocess.Popen([binary], env=env) as proc:
        try:
            time.sleep(max(starts) * 0.002)
            print("release main PSS MiB / RSS MiB / CPU %:", profile(proc, seconds))
            footprint(proc)
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
    total, stolen = guest_clock()
    if total > initial:
        print("System CPU steal %:", round(100 * (stolen - lost) / (total - initial), 1))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--seconds", type=int, default=10)
    args = parser.parse_args()
    if args.runs < 1 or args.seconds < 1:
        parser.error("runs and seconds must be positive")
    with tempfile.TemporaryDirectory(prefix="oma-measure-") as tmp:
        env = environment(Path(tmp))
        env.update(DBUS_SESSION_BUS_ADDRESS="disabled:", QT_SCALE_FACTOR="1")
        run(args.build.resolve(), env, args.runs, args.seconds)
