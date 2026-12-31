#!/usr/bin/env python3
"""Check mirrored schedules, retain all samples, and compute candidate medians."""

import argparse
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median

SECTIONS = ("initial", "sizing", "tuning")
KEY = "sweep bits log_rows workers inverse".split()
LABEL = "walk outer grain tile".split()


def combine(root, dest):
    """Concatenate all runs with a sweep label and a common header."""
    with dest.open("w") as out:
        first = None
        for section in SECTIONS:
            for path in sorted((root / section).glob("*.tsv")):
                with path.open() as stream:
                    hdr = next(stream)
                    if first is None:
                        first = hdr
                        out.write("sweep\t" + hdr)
                    if hdr != first:
                        raise ValueError(f"{path} unexpected header")
                    for line in stream:
                        out.write(section + "\t" + line)


def load(path):
    """Read each unique schedule and its position for the two opposite orders."""
    runs = defaultdict(lambda: defaultdict(dict))
    with path.open() as stream:
        for record in csv.DictReader(stream, delimiter="\t"):
            key = tuple(record[k] for k in KEY)
            label = tuple(record[k] for k in LABEL)
            trial = int(record["reverse"]), int(record["round"])
            slot = runs[key][trial]
            ns = int(record["ns"])
            if label in slot or ns <= 0 or int(record["log_rows"]) != 20:
                raise ValueError(f"invalid trial {key} {trial} {label}")
            slot[label] = (int(record["position"]), ns)
    if {key[0] for key in runs} != set(SECTIONS):
        raise ValueError("missing sweep")
    return runs


def summary(root):
    """Require matching configurations and opposite positions on all inputs."""
    runs = load(root / "observations.tsv")
    total = entries = 0
    with (root / "summary.tsv").open("w") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow(KEY + LABEL + ["samples", "median_ns", "a_ns", "b_ns", "native_ratio"])
        for key, trials in sorted(runs.items()):
            labels = set(trials[0, 1])
            count = max(r for _, r in trials)
            order = [(s, i) for s in (0, 1) for i in range(1, count+1)]
            if set(trials) != set(order):
                raise ValueError(f"missing trial {key}")
            expected = list(range(len(labels)))
            for (s, i), slots in trials.items():
                if set(slots) != labels or sorted(x for x, _ in slots.values()) != expected:
                    raise ValueError(f"incomplete order {key}")
                if any(slots[k][0]+trials[1-s, i][k][0]+1 != len(labels) for k in slots):
                    raise ValueError(f"unbalanced order {key}")
            timings = {k: [trials[t][k][1] for t in order] for k in labels}
            control = timings.get(("Native", "0", "0", "0"))
            for k, ns in sorted(timings.items()):
                ratio = round(median(x/y for x, y in zip(control, ns)), 6) if control else "NA"
                out.writerow([*key, *k, len(ns), median(ns), median(ns[:count]), median(ns[count:]), ratio])
                entries += 1
                total += len(ns)
    print(f"{entries} schedules including repeats, {total} transforms")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--combine", action="store_true")
    args = parser.parse_args()
    if args.combine:
        combine(args.root, args.root / "observations.tsv")
    summary(args.root)
