#!/usr/bin/env python3
"""Compare an original full suite with a same-build repeat from the workspace root.

Run with FIRST REPEAT --out DIR. Append --audit to verify a recorded copy.
coverage.audit checks both archives, including order, raw hashes and displayed
medians. Build provenance here is checked for equality using recorded settings.

Spreads divide the largest by smallest per-invocation time in each group.
Block groups use seven samples. Median groups compare the named traversals.
Inert groups compare cost off and on for the eight masks without factor,
simplify, cost or materialize. Neither cost decision can then affect execution.
The anomalies table preserves the five widest spreads per comparison.

Proof speedups divide matched ordinary by candidate time. A win requires
at least 1.05 in every traversal considered, a loss at most its reciprocal.
Each run independently selects one strategy per family and mode with the
published analysis5 rule. Hold each choice fixed across both recordings.
These repeat measurements share fixtures and are not an independent holdout.
"""

import argparse
from collections import Counter
from fractions import Fraction
import json
from pathlib import Path
import re
from statistics import median

import analysis5
from coverage import ROOT, WORKLOADS, audit, require


ORDERS = ("first_a", "first_b", "repeat_a", "repeat_b")
POLICIES = ("cold", "hot", "compile")


def read(first, repeat):
    """Check that the two full archives use the same binary and non-overlapping traversals."""
    metadata, folders, orders = [], [], []
    require(first != repeat, "expected two distinct runs")
    end = 0
    for name in (first, repeat):
        require(re.fullmatch(r"sc[0-9]+-[a-z0-9-]+", name), "invalid run name")
        folder = ROOT / name
        meta = json.loads((folder / "run.json").read_text(encoding="utf-8"))
        require(re.fullmatch("[0-9a-f]{40}", meta["revision"]), "invalid revision")
        require(re.fullmatch("[0-9a-f]{64}", meta["binary"]), "invalid binary hash")
        require({"benchmark sources", "Cargo manifests", "Cargo.lock", "Cargo config",
                 "Cargo features", "build environment", "cargo", "rustc", "platform",
                 "measurement options"} <= meta["settings"].keys(), "missing settings")
        for letter in "ab":
            record = meta["orders"][letter]
            require(end <= record["start"] < record["end"], "overlap or reversed runs")
            end = record["end"]
        metadata.append(meta)
        folders.append(folder)
        orders.extend(audit(folder, "full"))
    for key in ("revision", "binary", "seed", "suite", "command", "settings", "cases"):
        require(metadata[0][key] == metadata[1][key], f"unmatched {key}")
    samples = {case: tuple(order[case] for order in orders) for case in orders[0]}
    return folders, samples


def blocks(path):
    """Yield seven elapsed-time fractions per previously validated case."""
    with path.open(encoding="utf-8") as file:
        for line in file:
            group = [line] + [next(file) for _ in range(6)]
            values = []
            for item in group:
                case, _, count, elapsed = item.split()
                values.append(Fraction(int(elapsed), int(count)))
            yield case, values


def inert(samples, index):
    """Pair masks differing only in a cost bit that cannot change either decision."""
    for work in WORKLOADS:
        for mode in POLICIES:
            for mask in range(128):
                if mask & (4 | 8 | 16 | 64):
                    continue
                off = f"{work}/{mode}{mask:03}"
                on = f"{work}/{mode}{mask + 16:03}"
                yield off + f"+{mode}{mask + 16:03}", (samples[off][index], samples[on][index])


def variability(folders, samples):
    """Report within-case variation, inert controls and timing outliers without trimming."""
    stats = [["metric", "orders", "groups", "median_spread", "over_1.05", "over_1.15",
              "over_1.50", "max_spread"]]
    extremes = [["metric", "orders", "rank", "case", "min_ns", "max_ns", "spread"]]

    def record(metric, scope, groups):
        """Keep all groups in the counts, breaking equal spread ties by case ID."""
        rows = []
        for case, values in groups:
            lo, hi = min(values), max(values)
            rows.append((hi / lo, case, lo, hi))
        rows.sort(key=lambda t: (-t[0], t[1]))
        spreads = [r[0] for r in rows]
        limits = (Fraction(21, 20), Fraction(23, 20), Fraction(3, 2))
        counts = [sum(x > limit for x in spreads) for limit in limits]
        stats.append([metric, scope, len(rows), median(spreads), *counts, spreads[0]])
        for i, (ratio, case, lo, hi) in enumerate(rows[:5], start=1):
            extremes.append([metric, scope, i, case, lo, hi, ratio])

    for i, order in enumerate(ORDERS):
        record("blocks", order, blocks(folders[i // 2] / (order[-1] + ".tsv")))
        record("inert_cost", order, inert(samples, i))
    for label, indices in (("first_ab", (0, 1)), ("repeat_ab", (2, 3)),
                           ("both_a", (0, 2)), ("both_b", (1, 3)), ("all", range(4))):
        record("medians", label, ((case, [v[i] for i in indices]) for case, v in samples.items()))
    return {"variability.tsv": analysis5.tsv(stats), "anomalies.tsv": analysis5.tsv(extremes)}


def outcomes(values):
    """Classify both original orders, both repeated orders and all four together."""
    return [analysis5.classify(min(v), max(v)) for v in (values[:2], values[2:], values)]


def proofs(folders, samples):
    """Compare every mask to ordinary, then replay each run's fixed winners across both runs."""
    tables = [analysis5.load(folder / "times.tsv") for folder in folders]
    winners = {
        (family, mode): [analysis5.winner([t[family, w, n] for w, n in analysis5.SIZES], mode)[0]
                         for t in tables]
        for family in analysis5.FAMILIES for mode in analysis5.POLICIES
    }
    groups = {}
    choices = [["family", "width", "variables", "mode", "chosen_on", "selected",
                "same_selection", *ORDERS, "first", "repeat", "all"]]
    for work in WORKLOADS:
        family, width, n, *_ = work.split("/")
        ordinary = samples[work + "/ordinary"]
        for mode in analysis5.POLICIES:
            speeds = {name: tuple(x / y for x, y in zip(ordinary, samples[work + "/" + name]))
                      for name in ["ordinary", *analysis5.modes(mode)]}
            for name in analysis5.modes(mode):
                result = outcomes(speeds[name])
                for owner in ((family, width, n, mode), ("all", "all", "all", mode)):
                    groups.setdefault(owner, []).append(result)
            selected = winners[family, mode]
            for label, name in zip(("first", "repeat"), selected):
                v = speeds[name]
                choices.append([family, width, n, mode, label, name, int(selected[0] == selected[1]),
                                *v, *outcomes(v)])

    classes = ("win", "loss", "split", "other")
    totals = [["family", "width", "variables", "mode", "cells",
               *(f"{part}_{kind}" for part in ("first", "repeat", "all") for kind in classes)]]
    for key, rows in groups.items():
        counts = [Counter(col) for col in zip(*rows)]
        totals.append([*key, len(rows), *(col[k] for col in counts for k in classes)])
    return {"wins.tsv": analysis5.tsv(totals), "selected.tsv": analysis5.tsv(choices)}


def main():
    """Publish into a new directory or verify all recorded comparisons byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("first")
    parser.add_argument("repeat")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    folders, samples = read(args.first, args.repeat)
    tables = variability(folders, samples) | proofs(folders, samples)
    if args.audit:
        require({p.name for p in args.out.iterdir()} == set(tables), "wrong output set")
    else:
        args.out.mkdir(parents=True)
    for name, payload in tables.items():
        path = args.out / name
        if args.audit:
            require(path.read_bytes() == payload, f"stale {path}")
        else:
            with path.open("xb") as file:
                file.write(payload)
        print("PASS", name, len(payload.splitlines()) - 1, "rows")


if __name__ == "__main__":
    main()
