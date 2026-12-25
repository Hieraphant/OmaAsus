"""Recompute the guest process and presentation tables from a TCG serial log."""
import argparse
import math
from pathlib import Path
from statistics import mean, median


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def spread(values):
    ordered = sorted(values)
    if not ordered:
        return "—"
    p95 = ordered[math.ceil(.95 * len(ordered)) - 1]
    return " / ".join(f"{v/1000:.1f}" for v in (median(ordered), p95, max(ordered)))


def report(path):
    lines = path.read_text().splitlines()
    require("OMAASUS_GUEST_EXIT=0" in lines and "Measurement complete" in lines, "Incomplete guest run")
    tokens = [s.split() for s in lines]

    def rows(*prefix):
        return [r[len(prefix):] for r in tokens if r[:len(prefix)] == list(prefix)]

    binary = rows("Guest", "verified", "omaasus-qt")
    require(len(binary) == 1 and binary == rows("Host", "omaasus-qt"), "Executable mismatch")
    print("Guest executable SHA-256", f"`{binary[0][0]}`\n")
    clock, _, plan = rows("clock", "ticks")[0]
    if plan == "full":
        startup = [int(us) / 1000 for i, us, unit in rows("startup") if unit == "us"]
        require(len(startup) == 5, "Five launches required")
        print("First frames in ms were", ", ".join(f"{x:.3f}" for x in startup)
              + f". Median startup was **{median(startup):.3f} ms**.\n")
        print("| 2 Hz state | Seconds | Mean CPU | Peak CPU | Mean PSS | Peak PSS |")
        print("|---|---:|---:|---:|---:|---:|")
        for phase, label in zip("hmqb", ("Hidden", "Main only", "Quick only", "Both")):
            state = [int(phase not in "hq"), int(phase not in "hm"), 1100, 700, 460, 510, 2]
            require(all(list(map(int, r)) == state for r in rows("state", phase))
                    and rows("state", phase), "Incorrect exposure or geometry")
            data = [list(map(int, r)) for r in rows("counter", phase)]
            require([r[0] for r in data] == list(range(61)), "Incomplete counters")

            def cpu(a, b):
                return (b[2] - a[2]) * 1e8 / (int(clock) * (b[1] - a[1]))

            seconds = (data[-1][1] - data[0][1]) / 1e6
            require(60 <= seconds < 62, "Unexpected interval")
            pss = [r[3]/1024 for r in data[1:]]
            peak = max(cpu(a, b) for a, b in zip(data, data[1:]))
            print(f"| {label} | {seconds:.3f} | {cpu(data[0], data[-1]):.2f}% | "
                  f"{peak:.2f}% | {mean(pss):.2f} MiB | {max(pss):.2f} MiB |")
        print()

    print("Times in milliseconds give median / p95 / maximum. Frames count first swaps for a published native sample.\n")
    print("| Page | Hz | Published | Main | Quick | Paired | Unequal | Acquisition to Main | Acquisition to Quick | Swap gap |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for tag, hz in zip("125apz", "125125"):
        # The historical QH-07 run measured Processor at 2 Hz only.
        if not rows("begin", tag) and plan == "sync" and tag in "az":
            continue
        page = int(tag in "apz")
        state = ["1", "1", "1100", "700", "460", "510", hz]
        require(rows("state", tag) and all(r == state for r in rows("state", tag)), "Geometry or rate mismatch")
        start, end = (int(rows(k, tag)[0][0]) for k in ("begin", "end"))
        require(end - start >= 15_000_000, "Short timing phase")
        samples = {int(seq): int(at) for seq, at, publish in rows("sample", tag) if start <= int(publish) < end}
        main, quick = {}, {}
        for window, tab, seq, at, swap, text in rows("frame", tag):
            n = int(seq)
            if n not in samples:
                continue
            require(int(tab) == page and samples[n] == int(at) <= int(swap), "Frame stamp mismatch")
            labels = [bytes.fromhex(label).decode() for label in text.split(",")]
            require(len(labels) == 2 and all(labels), "Two rendered labels required")
            (main, quick)[int(window)].setdefault(n, (int(swap), labels))
        ids = main.keys() & quick.keys()
        require(ids, "No paired frames")
        unequal = sum(main[i][1] != quick[i][1] for i in ids)
        gap = spread(abs(main[i][0] - quick[i][0]) for i in ids)
        first, second = [spread(w[i][0] - samples[i] for i in ids) for w in (main, quick)]
        name = "Processor" if page else "Dashboard"
        print(f"| {name} | {hz} | {len(samples)} | {len(main)} | {len(quick)} | {len(ids)} | "
              f"{unequal} | {first} | {second} | {gap} |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial_log", type=Path)
    report(parser.parse_args().serial_log)
