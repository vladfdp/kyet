#!/usr/bin/env python3
"""Compare the two cost filters on matched public-circuit workloads.

Read a verified policies-suite times.tsv. Masks 0..127 retain their original
meaning. Bit 4 enables the regrouping filter. The affine cut filter uses bit
4 XOR bit 7. Bit 6 must request affine columns and either bit 2 or bit 3 must
request a regrouping pass for both filters to matter.

Of 64 backgrounds without policy bits, 24 allow both filters. Each has two
historical settings and two mixed settings. Remeasure all four in the same
build. On the other 32 backgrounds with no columns, toggling bit 7 has no
effect. On the remaining eight with columns but no regrouping, toggling bit
7 is equivalent to toggling bit 4 alone. Thus the 80 redundant high masks
duplicate historical policies. A particular graph may create more ties.

Each row compares four policies on one graph, size, mode and base mask. Times
are forward and reverse medians in ns. Ratios divide baseline by candidate.
Pick the smallest product of the two medians, equivalent to minimizing their
geometric mean, with ties favoring the lower mask. Pick one shared and one
mixed winner the same way before comparing them in both orders. These are
exploratory choices. Ordinary competes in no policy ranking and supplies a
proof-only reference. Compile-only rows have no ordinary ratio.
"""

import argparse
from collections import Counter
import csv
from fractions import Fraction
import io
from pathlib import Path
import sys


SHAPES = ("copies", "reversed", "shared", "grid", "cancel", "powers",
          "affine", "chain", "diamonds", "distinct")
SIZES = ((32, 9), (128, 7))
MODES = ("cold", "hot", "compile")
# The base already includes materialization, with neither cost filter.
BASES = tuple(m for m in range(128) if m & 64 and m & 12 and not m & 16)
POLICIES = (("off", 0), ("both", 16), ("cuts_only", 128), ("rewrite_only", 144))
MASKS = {m for m in range(256) if m & 64 and m & 12}
MARGIN = Fraction(21, 20)


def load(stream):
    """Check all paired medians and the exact policy grid before ranking."""
    if len(BASES) != 24 or {base | bits for base in BASES for _, bits in POLICIES} != MASKS:
        raise ValueError("invalid policy encoding")
    data = {(shape, w, n): {} for w, n in SIZES for shape in SHAPES}
    layouts = {}
    reader = csv.reader(stream, delimiter="\t")
    if next(reader, None) != ["case", "a_ns", "b_ns", "ratio_a", "ratio_b"]:
        raise ValueError("unexpected times.tsv header")
    for case, a, b, _, _ in reader:
        shape, w, n, gates, live, degree, depth, fan, mode = case.split("/")
        key = shape, int(w), int(n)
        layout = gates, live, degree, depth, fan
        pair = Fraction(a), Fraction(b)
        if (key not in data or layouts.setdefault(key, layout) != layout
                or mode in data[key] or min(pair) <= 0):
            raise ValueError(f"inconsistent measurement {case}")
        data[key][mode] = pair
    expected = {"ordinary", *(f"{mode}{m:03}" for mode in MODES for m in range(256))}
    for key, times in data.items():
        if times.keys() != expected:
            raise ValueError(f"wrong policy grid for {key}, differences {times.keys() ^ expected}")
    return data


def ratios(baseline, candidate):
    """Compare only within a traversal."""
    return tuple(a / b for a, b in zip(baseline, candidate))


def effect(pair):
    """Require a 1.05-fold change in both orders for a win or loss."""
    if min(pair) >= MARGIN:
        return "win"
    if max(pair) <= 1 / MARGIN:
        return "loss"
    if min(pair) < 1 < max(pair):
        return "split"
    return "other"


def compare(key, times, mode, base):
    """Return all four settings and one fixed winner per policy group."""
    names = {base | bits: name for name, bits in POLICIES}
    ns = {m: times[f"{mode}{m:03}"] for m in names}
    ranking = sorted(ns, key=lambda m: (ns[m][0] * ns[m][1], m))
    winner = ranking[0]
    shared = next(m for m in ranking if m < 128)
    mixed = next(m for m in ranking if m >= 128)
    relative = ratios(ns[shared], ns[mixed])
    shape, w, n = key
    row = dict(shape=shape, w=w, n=n, mode=mode, base_mask=base)
    for mask, label in names.items():
        a, b = ns[mask]
        row[label + "_mask"] = mask
        row[label + "_a_ns"] = a
        row[label + "_b_ns"] = b
        if mask != base:
            x, y = ratios(ns[base], ns[mask])
            row[label + "_vs_off_a"] = x
            row[label + "_vs_off_b"] = y
    for i, order in enumerate(("a", "b")):
        row["winner_" + order] = min(ns, key=lambda m: (ns[m][i], m))
    row.update(winner_mask=winner, winner_policy=names[winner],
               best_shared_mask=shared, best_mixed_mask=mixed,
               mixed_vs_shared_a=relative[0], mixed_vs_shared_b=relative[1],
               mixed_effect=effect(relative))
    if mode == "compile":
        row.update(winner_vs_ordinary_a="NA", winner_vs_ordinary_b="NA")
    else:
        a, b = ratios(times["ordinary"], ns[winner])
        row.update(winner_vs_ordinary_a=a, winner_vs_ordinary_b=b)
    return row


def render(data):
    """Round only displayed ratios and times. Keep all backgrounds and ties."""
    rows = [compare(key, times, mode, base) for key, times in data.items()
            for mode in MODES for base in BASES]
    out = io.StringIO()
    writer = csv.DictWriter(out, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
    writer.writeheader()
    for row in rows:
        writer.writerow({k: f"{float(v):.6f}" if isinstance(v, Fraction) else v
                         for k, v in row.items()})
    for mode in MODES:
        group = [r for r in rows if r["mode"] == mode]
        winners = Counter(r["winner_policy"] for r in group)
        effects = Counter(r["mixed_effect"] for r in group)
        print(mode, len(group), "winners", dict(winners), "mixed vs shared", dict(effects),
              file=sys.stderr)
    return out.getvalue().encode("utf-8")


def main():
    """Write the TSV to stdout or a new file, or verify a recorded copy."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("times", type=Path)
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--out", type=Path)
    target.add_argument("--audit", type=Path)
    args = parser.parse_args()
    with args.times.open(encoding="utf-8") as stream:
        table = render(load(stream))
    if args.audit:
        if args.audit.read_bytes() != table:
            raise ValueError(f"stale table {args.audit}")
        print("PASS", args.audit, len(table.splitlines()) - 1, "rows", file=sys.stderr)
    elif args.out:
        with args.out.open("xb") as stream:
            stream.write(table)
    else:
        sys.stdout.buffer.write(table)


if __name__ == "__main__":
    main()
