#!/usr/bin/env python3
"""Pair the two pinned builds by shape, direction, data and run order."""

import csv
from collections import defaultdict
from pathlib import Path
from statistics import median
import sys


def load(root):
    """Match the two methods, validating the mirror image of every trial."""
    groups = defaultdict(lambda: defaultdict(dict))
    columns = "bits log_rows workers bit_directions_shifted inverse mode".split()
    for workers in (1, 4, 8):
        for side in (0, 1):
            with (root / f"{workers}-{side}.tsv").open() as stream:
                for r in csv.DictReader(stream, delimiter="\t"):
                    key = tuple(r[k] for k in columns)
                    trial = int(r["round"])
                    slot = groups[key][side, trial]
                    before = r["version"] == "before"
                    valid = (
                        int(r["reverse"]) == side and int(r["workers"]) == workers
                        and r["version"] in ("before", "after") and before not in slot
                        and int(r["position"]) == (trial % 2 ^ side ^ int(not before))
                        and int(r["ns"]) > 0
                    )
                    if not valid:
                        raise ValueError(f"invalid trial {r}")
                    slot[before] = int(r["ns"])
    return groups, columns


def report(root):
    """Compute median paired ratios, quartiles and the two separate passes."""
    groups, columns = load(root)
    rounds = max(i for group in groups.values() for _, i in group)
    trials = [(s, i) for s in (0, 1) for i in range(1, rounds + 1)]
    with (root / "summary.tsv").open("w") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow(columns + ["pairs", "before_ns", "after_ns", "ratio", "q1", "q3", "a", "b"])
        for key, group in sorted(groups.items()):
            if set(group) != set(trials):
                raise ValueError(f"missing trials {key}")
            x = [group[t][True] for t in trials]
            y = [group[t][False] for t in trials]
            ratio = [a/b for a, b in zip(x, y)]
            ordered = sorted(ratio)
            split = [ratio, ordered[:rounds], ordered[rounds:], ratio[:rounds], ratio[rounds:]]
            out.writerow([*key, len(x), median(x), median(y), *(round(median(v), 6) for v in split)])
    print(f"{root}  {len(groups)} cases, {len(groups)*len(trials)} pairs")


if __name__ == "__main__":
    report(Path(sys.argv[1]))
