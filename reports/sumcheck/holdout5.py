#!/usr/bin/env python3
"""Check SC55's frozen choices on SC56's two larger, freshly seeded fixtures.

Run with SC55/winners.tsv SC56/times.tsv --out DIR. Append --audit to
recheck the outputs. The raw orders and run.json must sit beside times.tsv.

Each speedup divides ordinary by the candidate in the same traversal. When
ordinary won training, selected compares ordinary to itself and measured
compares that policy's mask 000 to ordinary. Never reselect on the holdout.

A win requires at least 1.05 in every included traversal, a loss at most
its reciprocal. Each joint result therefore requires all four ratios to
pass. A split crosses 1. Means give equal log weight to every observation.
"""

import argparse
from collections import Counter
import csv
import json
from pathlib import Path

from analysis5 import FAMILIES, POLICIES, classify, geometric, tsv
from coverage import WORKLOADS, medians, require


SIZES = ((128, 12), (32, 16))
SEED = "7a216435ccc1e98b"


def choices(path):
    """Read exactly one ordinary or eight-bit decimal choice per family and policy."""
    result = {}
    with path.open(encoding="utf-8") as file:
        rows = csv.reader(file, delimiter="\t")
        header = ("family policy selected switches sizes wins losses split other vs_ordinary_a "
                  "vs_ordinary_b vs_ordinary_gm worst_vs_ordinary vs_zero_a vs_zero_b vs_zero_gm").split()
        require(next(rows, None) == header, "wrong winners header")
        for row in rows:
            require(len(row) == len(header) and row[4] == "2", "invalid winners row")
            family, policy, selected = row[:3]
            key = family, policy
            require(key not in result, f"duplicate choice {key}")
            require(selected == "ordinary" or selected in {f"{policy}{m:03}" for m in range(256)},
                    f"invalid {key} strategy {selected}")
            result[key] = selected
    require(result.keys() == {(f, p) for f in FAMILIES for p in POLICIES}, "wrong training grid")
    return result


def measured(selected, policy):
    """Use a mask 000 comparison for ordinary winners only."""
    return policy + "000" if selected == "ordinary" else selected


def workload(family, width, n):
    """Preserve the frozen graph topology at each larger table size."""
    work, = (w for w in WORKLOADS if w.startswith(f"{family}/{width}/"))
    return f"{family}/{width}/{n}/" + work.split("/", 3)[3]


def cases(selected):
    """Derive the forward traversal solely from the training choices and graph layouts."""
    for width, n in SIZES:
        for family in FAMILIES:
            work = workload(family, width, n)
            yield work + "/ordinary"
            for policy in POLICIES:
                yield work + "/" + measured(selected[family, policy], policy)


def read(path, selected):
    """Verify both raw orders and the displayed medians and ratios before aggregation."""
    folder = path.parent
    meta = json.loads((folder / "run.json").read_text(encoding="utf-8"))
    expected = list(cases(selected))
    require(meta["suite"] == "holdout" and meta["seed"] == SEED, "wrong holdout fixture")
    require(meta["cases"] == expected, "holdout differs from the frozen choices")
    orders = meta["orders"]
    require(set(orders) == {"a", "b"}, "expected two traversals")
    require(orders["a"]["start"] < orders["a"]["end"] <= orders["b"]["start"] < orders["b"]["end"],
            "overlapping or reversed holdout traversals")
    a = medians(folder / "a.tsv", expected, orders["a"]["sha256"])
    b = medians(folder / "b.tsv", reversed(expected), orders["b"]["sha256"])
    pairs = {case: (a[case], b[case]) for case in expected}
    # Match the recorder's division of binary64 medians for display. Keep
    # exact fractions from the underlying blocks for threshold decisions.
    rows = [["case", "a_ns", "b_ns", "ratio_a", "ratio_b"]]
    for case, pair in pairs.items():
        ordinary = pairs[case.rsplit("/", 1)[0] + "/ordinary"]
        rows.append([case, *pair, *(float(x) / float(y) for x, y in zip(ordinary, pair))])
    require(tsv(rows) == path.read_bytes(), "inconsistent holdout times.tsv")
    return pairs


def outcome(pairs):
    """Require agreement in every order of every included size."""
    values = [value for pair in pairs for value in pair]
    return classify(min(values), max(values))


def render(selected, times):
    """Distinguish frozen policy performance from mask 000 fallback observations."""
    detail = [["family", "policy", "width", "variables", "selected", "measured", "fallback",
               "ordinary_a_ns", "ordinary_b_ns", "measured_a_ns", "measured_b_ns",
               "selected_ratio_a", "selected_ratio_b", "selected_result", "selected_joint",
               "measured_ratio_a", "measured_ratio_b", "measured_result", "measured_joint"]]
    aggregate = [["policy", "width", "variables", "comparison", "families", "ordinary_choices",
                  "wins", "losses", "split", "other", "worst", "gm_a", "gm_b", "gm_both"]]
    for policy in POLICIES:
        groups = {"selected": [], "measured": []}
        for family in FAMILIES:
            choice = selected[family, policy]
            probe = measured(choice, policy)
            rows, probes = [], []
            for width, n in SIZES:
                work = workload(family, width, n)
                ordinary = times[work + "/ordinary"]
                candidate = times[work + "/" + probe]
                probes.append(tuple(x / y for x, y in zip(ordinary, candidate)))
                rows.append([family, policy, width, n, choice, probe, int(choice != probe),
                             *ordinary, *candidate])
            chosen = probes if choice == probe else [(1.0, 1.0)] * len(SIZES)
            for label, pairs in (("selected", chosen), ("measured", probes)):
                groups[label].append(pairs)
                for row, pair in zip(rows, pairs):
                    row.extend([*pair, classify(*pair), outcome(pairs)])
            detail.extend(rows)

        fallback = sum(selected[f, policy] == "ordinary" for f in FAMILIES)
        for label, families in groups.items():
            for i, (width, n) in enumerate((*SIZES, ("both", "both"))):
                by_family = [[p[i]] if i < len(SIZES) else p for p in families]
                counts = Counter(outcome(p) for p in by_family)
                pairs = [pair for family in by_family for pair in family]
                means = [geometric(order) for order in zip(*pairs)]
                aggregate.append([policy, width, n, label, len(families), fallback,
                                  *(counts[k] for k in ("win", "loss", "split", "other")),
                                  min(min(p) for p in pairs), *means, geometric(means)])
    return {"holdout.tsv": tsv(detail), "holdout-summary.tsv": tsv(aggregate)}


def main():
    """Publish immutable holdout tables or audit them byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("winners", type=Path)
    parser.add_argument("times", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    selected = choices(args.winners)
    outputs = render(selected, read(args.times, selected))
    if not args.audit:
        args.out.mkdir(parents=True, exist_ok=True)
    for name, result in outputs.items():
        path = args.out / name
        if args.audit:
            require(path.read_bytes() == result, f"stale table {path}")
        else:
            with path.open("xb") as file:
                file.write(result)
        print("PASS", name, len(result.splitlines()) - 1, "rows")


if __name__ == "__main__":
    main()
