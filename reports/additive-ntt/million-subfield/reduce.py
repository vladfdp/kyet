"""Audit the two deterministic orders, then summarize their paired timings."""

import argparse
import csv
from collections import defaultdict
from statistics import median, quantiles


def methods(bits, group):
    """Return labels in the order used before rotation."""
    if group == "lanes":
        return ["legacy", "lazy", "fused", "library"]
    if group == "quadratic":
        return ["legacy", "public", "shuffle", "library"]
    if bits == 64:
        return ["legacy", "packed-flat", "packed-split", "library"]
    return ["legacy", "column-flat", "runtime-flat", "column-split", "runtime-split", "library"]


def cases(m, grid):
    """Reconstruct the selected groups independently of either capture."""
    if grid == "scan":
        tiles, splits = (4, 8, 10, 12, 14, 20), (1, 4, 6, 7, 8, 9, 10, 11, 12, 15, 17)
    elif grid == "tight":
        tiles, splits = (8, 10, 12, 14), (7, 8, 9, 10, 11)
    elif grid == "small":
        tiles, splits = (8, 10, 12), (8, 9, 10)
    elif grid == "all":
        tiles, splits = range(4, m + 1, 2), range(1, m - 2)
    else:
        tiles, splits = (), ()
    for bits in (64, 128):
        for tile in tiles:
            for split in splits:
                if tile <= m and split < m - 2:
                    yield bits, "tables", tile, split
    if grid in ("scan", "all", "others"):
        for tile in range(2, m + 1, 2):
            yield 64, "lanes", tile, 0
        for tile in (0, 8, 10, 12, 16, 20):
            if tile <= m:
                yield 128, "quadratic", tile, 0


def read(path, side, m, grid, rounds):
    """Require one checked timing per method, position and round."""
    times = defaultdict(dict)
    meta = {}
    seen = set()
    with open(path, newline="") as stream:
        for i, row in enumerate(csv.DictReader(stream, delimiter="\t"), 2):
            bits, group, name = int(row["bits"]), row["group"], row["method"]
            key = (bits, group, int(row["tile"]), int(row["low_bits"]))
            order = methods(bits, group)
            r, p = int(row["round"]), int(row["position"])
            position = p if not side else len(order) - 1 - p
            ns = int(row["ns"])
            token = key, r, name
            if (int(row["points"]) != (1 << m) or not 1 <= r <= rounds or
                    not 0 <= p < len(order) or order[(position + r) % len(order)] != name or
                    token in seen or ns <= 0):
                raise ValueError(f"{path} line {i} has a missing, invalid or duplicate sample")
            seen.add(token)
            info = (row["bytes"] if name=="library" else int(row["bytes"])), int(row["setup_ns"])
            if info != meta.setdefault((key, name), info):
                raise ValueError(f"Unstable cost in {path} line {i}")
            times[key].setdefault(name, {})[r] = ns
    expected = {(k, r, name) for k in cases(m, grid)
                for name in methods(*k[:2]) for r in range(1, rounds + 1)}
    if not expected or seen != expected:
        raise ValueError(f"{path} missing {len(expected-seen)}, extra {len(seen-expected)}")
    return times, meta


def summary(paths, m, grid, rounds):
    """Use raw nanoseconds and ratios of matching rounds without outlier filtering."""
    passes = [read(path, side, m, grid, rounds) for side, path in enumerate(paths)]
    print("bits", "points", "group", "tile", "low_bits", "method", "bytes", "setup_ns",
          "samples", "median_ns", "q25_ns", "q75_ns", "a_ns", "b_ns",
          "vs_legacy", "vs_legacy_a", "vs_legacy_b", "vs_library", "vs_flat", "vs_runtime", sep="\t")
    for key in cases(m, grid):
        bits, group, tile, split = key
        for name in methods(bits, group):
            info = [meta[key, name] for _, meta in passes]
            if info[0][0] != info[1][0]:
                raise ValueError(f"Payload mismatch at {key} {name}")
            samples = [[times[key][name][i] for i in range(1, rounds + 1)]
                       for times, _ in passes]
            combined = samples[0] + samples[1]
            q25, _, q75 = quantiles(combined, n=4, method="inclusive")

            def ratio(control, sides=(0, 1)):
                """Median per-round control time divided by time of this method."""
                return round(median(passes[j][0][key][control][i] / samples[j][i - 1]
                                    for j in sides for i in range(1, rounds + 1)), 6)

            flat = ratio(name.replace("-split", "-flat")) if name.endswith("-split") else "NA"
            runtime = ratio(name.replace("column", "runtime")) if name.startswith("column") else "NA"
            print(bits, 1 << m, group, tile, split, name, info[0][0],
                  median([v[1] for v in info]), len(combined), median(combined), q25, q75,
                  *[median(p) for p in samples], ratio("legacy"), ratio("legacy", [0]),
                  ratio("legacy", [1]), ratio("library"), flat, runtime, sep="\t")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--m", type=int, default=20)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--grid", default="scan", choices=["scan", "tight", "small", "others", "all"])
    parser.add_argument("paths", nargs=2)
    args = parser.parse_args()
    summary(args.paths, args.m, args.grid, args.rounds)
