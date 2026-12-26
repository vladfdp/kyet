#!/usr/bin/env python3
"""Pair SC17 requests by shape and mask and rank their less favorable measured ratio."""

import argparse
import csv
import io
import json
import math
import re
from collections import Counter
from pathlib import Path
from statistics import median, quantiles

ROOT = Path("reports/sumcheck")
MATRIX = ROOT / "matrix.tsv"
SUMMARY = Path("target/next/search-table.md")
SHAPES = (
    "linear holdout extension degree0 product square shared_square cubic factored "
    "shared expanded unused degree8 flat mixed mixed10 permuted constant"
).split()
PRODUCTS = ["schoolbook", "q3", "q2", "c7", "alpha", "interpolate"]
BITS = ["schedule", "prune", "squares", "native", "fuse", "hint", "compressed"]
MASKS = range(len(PRODUCTS) << len(BITS))
CASES = {f"sumcheck/search/{shape}/mask{m:03}/8" for shape in SHAPES for m in MASKS}


def check(condition, *details):
    """Report the affected case instead of silently omitting incomplete data."""
    if not condition:
        raise ValueError(" ".join(map(str, details)))


def center(sample, count, label):
    """Return a per-call median in nanoseconds using the workspace's outer Tukey fences."""
    elapsed, iterations = sample["times"], sample["iters"]
    check(len(elapsed) == len(iterations) == count >= 10, label, "sample count")
    check(sample["sampling_mode"] == "Flat" and len(set(iterations)) == 1, label, "sampling")
    check(sample["throughput"] == {"Elements": 256}, label, "vertex count")
    check(all(math.isfinite(x) and x > 0 for x in elapsed + iterations), label, "invalid samples")
    values = [t / n for t, n in zip(elapsed, iterations)]
    q1, _, q3 = quantiles(values, n=4, method="inclusive")
    margin = 3 * (q3 - q1)
    kept = [v for v in values if q1 - margin <= v <= q3 + margin]
    return median(kept), len(kept)


def read(name, mode):
    """Require the full 18-workload matrix at the stated clean implementation."""
    data = json.loads((ROOT / "runs" / f"{name}.json").read_bytes())
    check(data["schema_version"] == 1 and data["name"] == name, name, "manifest")
    source = data["source"]
    check(source["sumcheck"] == mode and source["status"] == "", name, "mode or dirty status")
    check(re.fullmatch("[0-9a-f]{40}", source["revision"]), name, "revision")
    samples = data["samples"]
    missing, extra = CASES - samples.keys(), samples.keys() - CASES
    check(not missing and not extra, name, "missing", sorted(missing)[:4], "extra", sorted(extra)[:4])
    count = data["settings"]["measurement options"]["sample-size"]
    if count is None:
        count = len(next(iter(samples.values()))["times"])
    times = {}
    kept = 0
    for key, sample in samples.items():
        _, _, shape, code, _ = key.split("/")
        value, valid = center(sample, count, key)
        times[shape, int(code[4:])] = value
        kept += valid
    return source["revision"], data["settings"], times, kept, count


def request(mask):
    """Decode each requested product family and switch independently of library fallback."""
    return [PRODUCTS[mask >> 7], *[int(bool(mask & (1 << bit))) for bit in range(7)]]


def flags(mask):
    """Use a short but unambiguous product-plus-switch description for Markdown."""
    product, *bits = request(mask)
    return "+".join([product, *[flag for flag, on in zip(BITS, bits) if on]])


def render(a, b):
    """Compute full-precision ratios, then round only for presentation."""
    check(a[:2] == b[:2] and a[4] == b[4], "different revisions, settings or sample counts")
    forward, reverse = a[2], b[2]
    output = io.StringIO()
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(["shape", "mask", "product", *BITS, "forward_us", "reverse_us",
                     "forward_x", "reverse_x", "min_x"])
    top = ["| Shape | Rank | Mask | Product and enabled switches | Forward µs | Reverse µs | Forward ratio | Reverse ratio | Lower ratio |",
           "| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |"]
    wins = []
    counts = Counter()
    best_family = Counter()
    baseline_changes = []
    for shape in SHAPES:
        baseline_changes.append(reverse[shape, 0]/forward[shape, 0])
        candidates = []
        for mask in MASKS:
            f, r = forward[shape, mask], reverse[shape, mask]
            left, right = forward[shape, 0]/f, reverse[shape, 0]/r
            lower = min(left, right)
            writer.writerow([shape, f"mask{mask:03}", *request(mask),
                             f"{f/1000:.7f}", f"{r/1000:.7f}", f"{left:.6f}",
                             f"{right:.6f}", f"{lower:.6f}"])
            candidates.append((lower, mask, f, r, left, right))
            if mask:
                if lower > 1:
                    counts["twice"] += 1
                elif max(left, right) < 1:
                    counts["losses"] += 1
                else:
                    counts["mixed"] += 1
        ranked = sorted(candidates, key=lambda x: (-x[0], x[1]))
        wins.append((ranked[0][0], shape, ranked[0][1]))
        best_family[PRODUCTS[ranked[0][1] >> 7]] += 1
        first = min(MASKS, key=lambda m: forward[shape, m])
        second = min(MASKS, key=lambda m: reverse[shape, m])
        counts["same"] += first == second
        for rank, (lower, mask, f, r, left, right) in enumerate(ranked[:3], 1):
            top.append(f"| {shape} | {rank} | `mask{mask:03}` | `{flags(mask)}` | "
                       f"{f/1000:.4f} | {r/1000:.4f} | {left:.4f}× | {right:.4f}× | {lower:.4f}× |")
    total = sum(len(run[2]) * run[4] for run in (a, b))
    best, shape, code = max(wins)
    improved = sum(value > 1 for value, _, _ in wins)
    breakdown = ", ".join(f"`{label}` {number}" for label, number in best_family.most_common())
    summary = [
        "## Screening results at eight variables",
        f"Each order measured {len(CASES):,} complete proofs by workload and option ID "
        f"({len(SHAPES)} shapes × {len(MASKS)} masks). The two recordings contain {total:,} sample "
        f"batches, with {a[3] + b[3]:,} retained after filtering each case separately. "
        "The [full matrix](matrix.tsv) gives both filtered medians and ratios for every request. "
        "Each ratio divides that shape’s `mask000` time by the candidate time in the same recording. "
        "The baseline uses schoolbook products, separate folds, no initial prover hint and full delivery.",
        f"Among the {len(CASES) - len(SHAPES):,} nonbaseline requests, {counts['twice']:,} beat "
        f"their baseline in both orders, {counts['losses']:,} were slower in both and "
        f"{counts['mixed']:,} changed direction or tied. The fastest individual mask matched "
        f"between orders on {counts['same']} of {len(SHAPES)} shapes. The reverse-to-forward "
        f"baseline time ratio ranged from {min(baseline_changes):.3f}× to {max(baseline_changes):.3f}×.",
        f"At least one request beat the baseline twice on {improved} of {len(SHAPES)} shapes. "
        f"The median of the winning lower ratios was {median(v for v, _, _ in wins):.3f}×. "
        f"The largest lower ratio was {best:.3f}× for `{shape}` with `mask{code:03}`. "
        f"The winning requests by product block were {breakdown}.",
        "## Top three requests per shape",
        "Rank by the smaller of the two ratios, breaking exact ties by lower mask ID. "
        "Ranking uses unrounded medians and includes the baseline. Flags describe requests. "
        "Pruning implies scheduling, native arithmetic supersedes other first-message kernels, "
        "and unsupported products fall back. Several requests can run the same code. "
        "Selecting among 768 candidates favors noisy extremes. Confirm the leading choices on larger "
        "inputs against the actual constructor defaults before changing dispatch.",
        "\n".join(top),
    ]
    return output.getvalue(), "\n\n".join(summary) + "\n"


def main():
    """Publish local report material, or compare the matrix with a fresh recomputation."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true", help="read only and compare the existing matrix")
    args = parser.parse_args()
    pair = [read("sc17-forward", "sweep"), read("sc17-reverse", "sweep_rev")]
    tsv, md = render(*pair)
    if args.audit:
        check(MATRIX.read_text() == tsv, "published matrix differs")
        if SUMMARY.exists():
            check(SUMMARY.read_text() == md, "top-three companion differs")
        print("PASS SC17", len(CASES), "paired cases")
    else:
        for path, data in ((MATRIX, tsv), (SUMMARY, md)):
            check(not path.exists() or path.read_text() == data, "existing file differs", path)
        MATRIX.write_text(tsv)
        SUMMARY.write_text(md)
        print("Prepared", MATRIX, SUMMARY)


if __name__ == "__main__":
    main()
