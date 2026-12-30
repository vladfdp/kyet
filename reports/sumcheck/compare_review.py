#!/usr/bin/env python3
"""Regenerate isolated review comparisons using paired case identities."""
import argparse
from pathlib import Path
import statistics

from review import RUNS, samples

OUT = Path(__file__).parent


def compare(before, after, audit):
    """Include every matched case, even if it runs more slowly."""
    a, left = samples(RUNS / before)
    b, right = samples(RUNS / after)
    if a["settings"] != b["settings"] or not right.keys() <= left.keys():
        raise ValueError(f"incompatible measurements {before} {after}")
    path = OUT / f"{before}-{after}.tsv"
    lines = ["case\tbaseline_ns\tcandidate_ns\tspeedup"]
    ratios = []
    for case, y in right.items():
        x = left[case]
        ratios.append(x/y)
        lines.append(f"{case}\t{x:.4f}\t{y:.4f}\t{x/y:.5f}")
    table = "\n".join(lines) + "\n"
    if audit:
        if path.read_text() != table:
            raise ValueError(f"stale table {path}")
    else:
        path.write_text(table)
    print(path.name, a["revision"][:8], b["revision"][:8], len(ratios),
          round(statistics.median(ratios), 3), sum(r >= 1.05 for r in ratios),
          sum(r <= 1/1.05 for r in ratios))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("pairs", nargs="*", help="baseline:candidate")
    args = parser.parse_args()
    pairs = [p.split(":") for p in args.pairs]
    if not pairs and args.audit:
        names = {p.name for p in RUNS.glob("sc*")}
        pairs = [(a, b) for a in sorted(names) for b in sorted(names)
                 if (OUT / f"{a}-{b}.tsv").exists()]
    if not pairs:
        parser.error("select an existing comparison")
    for a, b in pairs:
        compare(a, b, args.audit)
