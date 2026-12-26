"""Recompute paired medians and validate the captured additive NTT search tables."""

import csv
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

from flags import BUILDS, CANDIDATES
from run import select


def checked(path, samples):
    """Check all medians, including the integer truncation used by the executable."""
    with path.open() as handle:
        rows = list(csv.DictReader(handle, delimiter="\t"))
    for row in rows:
        ns = [int(row[f"ns_{i}"]) for i in range(1, samples + 1)]
        control = [int(row[f"control_{i}"]) for i in range(1, samples + 1)]
        assert median(ns) == int(row["median_ns"])
        assert median(control) == int(row["control_ns"])
        ratios = [b * 1_000_000 // t for b, t in zip(control, ns, strict=True)]
        assert median(ratios) / 1e6 == float(row["speedup"])
    return rows


def summary(rows, seeds, cases, sizes, builds, shifts):
    """Require each combination once and report median times and paired speedups."""
    grouped = defaultdict(list)
    for row in rows:
        key = (row.get("build", "cargo"), int(row.get("zero", 0)), int(row["log_n"]), int(row["id"]))
        grouped[key].append(row)
    for build in builds:
        for zero in shifts:
            for size in sizes:
                for case in cases:
                    group = grouped.pop((build, zero, size, int(case)))
                    assert sorted(int(row["seed"]) for row in group) == seeds
                    times = [median(float(r[k]) for r in group)
                             for k in ("control_ns", "median_ns", "speedup")]
                    print(build, zero, size, case, *times, sep="\t")
    assert not grouped


def main(directory):
    """Check archived data or a freshly recorded directory."""
    grid = checked(directory / "grid.tsv", 11)
    assert [int(r["id"]) for r in grid] == list(range(2107))
    keys = ("order", "block", "radix", "unroll", "leaf", "split", "packed")
    assert len({tuple(row[k] for k in keys) for row in grid}) == 2107
    print("build\tzero\tlog_n\tid\tcontrol_ns\tmedian_ns\tspeedup")
    retest = checked(directory / "retest.tsv", 15)
    summary(retest, [1901, 1902, 1903], ["0", *select(grid)], [12, 16, 18, 20], ["cargo"], [0])
    if (directory / "flags.tsv").exists():
        flags = checked(directory / "flags.tsv", 15)
        summary(flags, [4021, 4022, 4023], ["0", *CANDIDATES], [12, 16], BUILDS, [0, 1])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
