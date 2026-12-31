#!/usr/bin/env python3
"""Compare two archived full circuit runs from separate revisions.

Run from the workspace root with BEFORE AFTER --out DIR. Add --audit to
recheck published tables. Both inputs must pass phase5 and coverage checks.
Pair identical cases A-to-A and B-to-B. Speedup is before divided by after,
including the ordinary control and the compile-only build-and-drop cases.
Keep cold proofs, hot proofs, compilation and ordinary preparation separate.

Summary rows weight every mask and size equally. A win requires both speedups
to reach 1.05. A loss requires both to be at most 1/1.05. Split indicates a
direction reversal. The worst loss has the smallest geometric mean among
qualifying losses. Use the first fixture in benchmark order to break ties.

If present in both archives, heap and static probes use after minus before.
Positive byte deltas mean more requested memory. Hot peak includes the
retained plan. These probes are separate from timing, with their own hashes.
"""

import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re

from analysis5 import FAMILIES, classify, geometric, summary, tsv
from coverage import ROOT, WORKLOADS, audit, require
import impact
import phase5


def archive(name):
    """Check all blocks, summary rows and benchmark source hashes at the recorded commit."""
    require(re.fullmatch(r"sc[0-9]+-[a-z0-9-]+", name), "invalid run name")
    folder = ROOT / name
    meta, recorded = phase5.read(folder)
    require(meta["suite"] == "full", f"{name} needs a full suite")
    require((folder / "times.tsv").read_bytes() == phase5.table(recorded), f"stale {name} times")
    # Use exact medians of the raw fractions for all threshold decisions.
    return meta, audit(folder, "full")


def match(before, after):
    """Reject same-revision comparisons, missing settings and overlapping runs."""
    require(before["name"] != after["name"], "expected two distinct archives")
    require(before["revision"] != after["revision"], "expected two different revisions")
    for key in ("seed", "suite", "cases", "command", "settings"):
        require(before[key] == after[key], f"unmatched {key}")
    mandatory = {"benchmark sources", "Cargo manifests", "Cargo.lock", "Cargo config",
                 "Cargo features", "build environment", "cargo", "rustc", "platform",
                 "measurement options"}
    require(mandatory <= before["settings"].keys(), "missing build settings")
    x, y = before["orders"], after["orders"]
    require(x["b"]["end"] <= y["a"]["start"] or y["b"]["end"] <= x["a"]["start"],
            "overlapping runs")


def timings(cases, before, after):
    """Render the full paired ledger and family and overall policy summaries."""
    detail = [["case", "before_a_ns", "after_a_ns", "speedup_a", "before_b_ns",
               "after_b_ns", "speedup_b", "speedup_gm", "outcome"]]
    groups = defaultdict(list)
    for case in cases:
        family = case.split("/", 1)[0]
        policy = case.rsplit("/", 1)[1].rstrip("0123456789")
        a, b = (x[case] / y[case] for x, y in zip(before, after))
        outcome = classify(a, b)
        detail.append([case, before[0][case], after[0][case], a, before[1][case],
                       after[1][case], b, geometric((a, b)), outcome])
        for owner in (family, "all"):
            groups[owner, policy].append((case, a, b))

    totals = [["family", "policy", "cells", "wins", "losses", "split", "other",
               "gm_a", "gm_b", "gm_both", "worst_loss_case", "worst_a", "worst_b", "worst_gm"]]
    for family in (*FAMILIES, "all"):
        for policy in ("ordinary", "cold", "hot", "compile"):
            rows = groups[family, policy]
            pairs = [(a, b) for _, a, b in rows]
            losses = (row for row in rows if classify(*row[1:]) == "loss")
            worst = min(losses, key=lambda row: row[1] * row[2], default=None)
            tail = [*worst, geometric(worst[1:])] if worst else ["NA"] * 4
            totals.append([family, policy, *summary(pairs), *tail])
    return {"cases.tsv": tsv(detail), "summary.tsv": tsv(totals)}


def probes(folder):
    """Verify complete paired heap and work ledgers when they accompany a run."""
    files = ("memory5.tsv", "stats5.tsv", "memory.tsv", "stats.tsv")
    present = {name for name in files if (folder / name).is_file()}
    if not present:
        return None, {}
    names = [name for name in files if name in present]
    require(len(names) == 2 and sum(n.startswith("memory") for n in names) == 1,
            f"incomplete or ambiguous probes in {folder}")
    memory, stats = sorted(names)
    heap = impact.read(folder / memory, impact.HEAP)
    plans = impact.read(folder / stats, impact.WORK)
    for case in WORKLOADS:
        impact.check_plans(case, plans[case])
        impact.check_heap(case, heap[case], plans[case])
    return (heap, plans), {n: phase5.sha(folder / n) for n in names}


def deltas(before, after):
    """Report one signed delta per probe metric and original circuit mask."""
    fields = [k for k in impact.HEAP if k.startswith(("plan_", "proof_"))]
    fields += ["allocation_calls", "realloc_calls", "requested_bytes"]
    names = ["cold_peak_bytes", "hot_peak_bytes", *fields, *impact.WORK]
    rows = [["fixture", "mask", *["delta_" + name for name in names]]]
    for case in WORKLOADS:
        for mask in (impact.ORDINARY, *impact.MASKS):
            x, y = before[0][case][mask], after[0][case][mask]
            cold = y["peak_extra_bytes"] - x["peak_extra_bytes"]
            hot = impact.hot(y) - impact.hot(x)
            work = (["NA"] * len(impact.WORK) if mask == impact.ORDINARY else
                    [after[1][case][mask][k] - before[1][case][mask][k] for k in impact.WORK])
            rows.append([case, mask, cold, hot, *(y[k] - x[k] for k in fields), *work])
    return tsv(rows)


def compare(before, after):
    """Pin inputs and preserve every cell, including comparisons that regressed."""
    left, x = archive(before)
    right, y = archive(after)
    match(left, right)
    outputs = timings(left["cases"], x, y)
    inputs = {}
    measurements = []
    for side, meta in (("before", left), ("after", right)):
        folder = ROOT / meta["name"]
        data, digests = probes(folder)
        measurements.append(data)
        inputs[side] = {k: meta[k] for k in ("name", "revision", "binary")}
        inputs[side]["sha256"] = {name: phase5.sha(folder / name)
                                   for name in ("run.json", "a.tsv", "b.tsv", "times.tsv")}
        inputs[side]["sha256"].update(digests)
    require((measurements[0] is None) == (measurements[1] is None), "unpaired probe archives")
    if measurements[0] is not None:
        outputs["deltas.tsv"] = deltas(*measurements)
    settings = json.dumps(left["settings"], sort_keys=True).encode()
    inputs.update(seed=left["seed"], settings_sha256=hashlib.sha256(settings).hexdigest())
    outputs["comparison.json"] = (json.dumps(inputs, indent=2, sort_keys=True) + "\n").encode()
    return outputs


def main():
    """Publish into a new directory or check an existing comparison byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("before")
    parser.add_argument("after")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    outputs = compare(args.before, args.after)
    if args.audit:
        require({p.name for p in args.out.iterdir()} == set(outputs), "wrong comparison file set")
    else:
        args.out.mkdir(parents=True)
    for name, payload in outputs.items():
        path = args.out / name
        if args.audit:
            require(path.read_bytes() == payload, f"stale {path}")
        else:
            with path.open("xb") as file:
                file.write(payload)
        print("PASS", name, len(payload.splitlines()) - 1 if name.endswith(".tsv") else "metadata")


if __name__ == "__main__":
    main()
