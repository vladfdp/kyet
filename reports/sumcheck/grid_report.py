#!/usr/bin/env python3
"""Pair the two SC23 recordings, retaining every requested combination and control."""

import argparse
import csv
import io
import json
import math
import re
from collections import namedtuple
from itertools import product
from pathlib import Path
from statistics import median, quantiles

ROOT = Path("reports/sumcheck")
GRID = ROOT / "grid.tsv"
SUMMARY = Path("target/next/grid-table.md")
SHAPES = ("product", "cubic", "extension", "mixed")
CLAIMS = ("none", "hint", "prepare")
METHODS = ("scalar", "defer", "simd")
FORMATS = ("full", "compact")
WORKERS = (1, 2, 4, 8)
CONTROL = ("base", "full", 1)
VARIANTS = [CONTROL, *product(METHODS, FORMATS, WORKERS)]
Stats = namedtuple("Stats", "ns raw kept count spread")
Trial = namedtuple("Trial", "revision settings stats")


def check(ok, *message):
    """Stop with a specific case or file when the trial cannot be compared."""
    if not ok:
        raise ValueError(" ".join(map(str, message)))


def mode(claim, variant):
    """Encode the exact per-proof claim, kernel, delivery and worker parameters."""
    return "_".join(map(str, (claim, *variant)))


def case(shape, claim, variant):
    """Return one full Criterion case identifier."""
    return f"sumcheck/grid/{shape}/{mode(claim, variant)}/16"


CASES = {case(shape,claim,variant) for shape,claim,variant in product(SHAPES, CLAIMS, VARIANTS)}


def center(sample, count, label):
    """Rebuild the workspace filtered median in nanoseconds per completed proof."""
    times = sample["times"]
    iters = sample["iters"]
    check(len(times) == len(iters) == count >= 10, label, "sample count")
    check(sample["sampling_mode"] == "Flat" and len(set(iters)) == 1, label, "flat sampling")
    check(sample["throughput"] == {"Elements": 65536}, label, "vertex count")
    check(all(math.isfinite(x) and x > 0 for x in times + iters)
          and all(int(n) == n for n in iters), label, "invalid batch")
    values = [t/n for t,n in zip(times,iters)]
    low, raw, high = quantiles(values, n=4, method="inclusive")
    margin = 3 * (high - low)
    kept = [v for v in values if low - margin <= v <= high + margin]
    return Stats(median(kept), raw, len(kept), count, (high-low)/raw)


def read(name, direction):
    """Require one complete clean recording from the parallel-enabled benchmark."""
    run = json.loads((ROOT / "runs" / f"{name}.json").read_bytes())
    check(run["schema_version"] == 1 and run["name"] == name, name, "manifest")
    src = run["source"]
    check(src["sumcheck"] == direction and not src["status"], name, "mode or dirty status")
    check(re.fullmatch(r"[a-f0-9]{40}", src["revision"]), name, "implementation revision")
    settings = run["settings"]
    check({"parallel","kyet-sumcheck/parallel"} & set(settings["Cargo features"]), name, "workers disabled")
    samples = run["samples"]
    missing, extra = CASES - samples.keys(), samples.keys() - CASES
    check(len(CASES) == 300 and not missing and not extra,
          name, "missing", sorted(missing)[:3], "extra", sorted(extra)[:3])
    check(all(re.search(run["filter"], key) for key in CASES), name, "recorded filter excludes cases")
    count = settings["measurement options"]["sample-size"]
    if count is None:
        count = len(next(iter(samples.values()))["times"])
    return Trial(src["revision"], settings, {k:center(v,count,k) for k,v in samples.items()})


def directions(pairs):
    """Count wins, losses and ties or direction changes against matched comparisons."""
    wins = sum(min(pair) > 1 for pair in pairs)
    losses = sum(max(pair) < 1 for pair in pairs)
    return wins, losses, len(pairs) - wins - losses


def render(forward, reverse):
    """Build the complete matrix and a compact summary with paired effect controls."""
    check(forward[:2] == reverse[:2], "incompatible revisions or settings")
    runs = (forward,reverse)
    check(all(set(run.stats) == CASES for run in runs), "incomplete grid")
    samples = [v for run in runs for v in run.stats.values()]
    check(len({s.count for s in samples}) == 1, "inconsistent sample counts")

    def times(shape, claim, variant):
        """Return the two unrounded filtered medians in nanoseconds."""
        return tuple(run.stats[case(shape,claim,variant)].ns for run in runs)

    def ratio(a,b):
        """Divide a matched baseline by its candidate separately in each direction."""
        return tuple(x/y for x,y in zip(a,b))

    output = io.StringIO()
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(["shape","claim","method","delivery","workers","mode","control",
                     "forward_control_us","reverse_control_us","forward_us","reverse_us",
                     "forward_x","reverse_x","min_x"])
    best = ["| Shape | Claim | Strongest request | Control µs F / R | Candidate µs F / R | Ratio F / R |",
            "| --- | --- | --- | ---: | ---: | ---: |"]
    worst = ["| Shape | Claim | Faster twice | Slower twice | Split or tie | Weakest request | Ratio F / R |",
             "| --- | --- | ---: | ---: | ---: | --- | ---: |"]
    all_ratios, drift = [], []
    for shape,claim in product(SHAPES,CLAIMS):
        base = times(shape,claim,CONTROL)
        drift.append(base[1]/base[0])
        ranked = []
        for variant in VARIANTS:
            candidate = times(shape,claim,variant)
            pair = ratio(base,candidate)
            request = mode(claim,variant)
            writer.writerow([shape,claim,*variant,request,mode(claim,CONTROL),
                             *(f"{v/1000:.7f}" for v in (*base,*candidate)),
                             *(f"{v:.6f}" for v in (*pair,min(pair)))])
            if variant != CONTROL:
                all_ratios.append(pair)
                ranked.append((min(pair),request,candidate,pair))
        ranked.sort(key=lambda result: (-result[0],result[1]))
        _,strongest,candidate,(f,r) = ranked[0]
        best.append(f"| {shape} | {claim} | `{strongest}` | {base[0]/1000:.4f} / {base[1]/1000:.4f} | "
                    f"{candidate[0]/1000:.4f} / {candidate[1]/1000:.4f} | {f:.4f}× / {r:.4f}× |")
        _,weakest,_,(f,r) = ranked[-1]
        wins,losses,split = directions([row[3] for row in ranked])
        worst.append(f"| {shape} | {claim} | {wins} | {losses} | {split} | `{weakest}` | "
                     f"{f:.4f}× / {r:.4f}× |")

    effects = ["| Change | Matched pairs | Faster twice | Slower twice | Split or tie | Median ratio F / R |",
               "| --- | ---: | ---: | ---: | ---: | ---: |"]
    for axis,old,new,title in [
        (0,"scalar","defer","Scalar → deferred"),
        (0,"defer","simd","Deferred → paired lanes"),
        (1,"full","compact","Full → compact"),
        *((2,1,k,f"1 → {k} requested workers") for k in WORKERS[1:]),
    ]:
        ratios = []
        for shape,claim,variant in product(SHAPES,CLAIMS,VARIANTS[1:]):
            if variant[axis] != old:
                continue
            changed = (*variant[:axis],new,*variant[axis+1:])
            ratios.append(ratio(times(shape,claim,variant),times(shape,claim,changed)))
        wins,losses,split = directions(ratios)
        f,r = (median(values) for values in zip(*ratios))
        effects.append(f"| {title} | {len(ratios)} | {wins} | {losses} | {split} | {f:.4f}× / {r:.4f}× |")

    # Four and eight workers request exactly the same fold counts for these shapes.
    parity = []
    for shape,claim,method,delivery in product(SHAPES,CLAIMS,METHODS,FORMATS):
        a,b = (times(shape,claim,(method,delivery,k)) for k in (4,8))
        parity.extend(max(x,1/x)-1 for x in ratio(a,b))
    wins,losses,split = directions(all_ratios)
    total = sum(v.count for v in samples)
    kept = sum(v.kept for v in samples)
    noisy = sum(v.spread > .1 for v in samples)
    text = [
        "## Direct products, claim setup, delivery and workers",
        f"Both orders used `{forward.revision}`. Each order measured 300 whole-proof cases at 16 variables. "
        "Four shapes and three claim paths each have one ordinary serial control with full delivery and "
        "24 direct requests spanning three methods, two delivery formats and four worker limits. "
        f"Among the 288 requests, {wins} beat their control twice, {losses} lost twice and "
        f"{split} changed direction or tied. The [full grid](grid.tsv) preserves both times and "
        "both ratios for all requests and controls.",
        "The `none` and `hint` paths include a separate initial claim scan. Only `hint` supplies "
        "that sum to the prover. The `prepare` path derives the sum while computing the first message. "
        "Each ratio divides the control time by the candidate time for the same shape, claim path "
        "and order. F and R denote forward and reverse. Values below one indicate regressions.",
        f"The outer Tukey fences retained {kept:,} of {total:,} sample batches. Each case uses the "
        "median of its retained per-proof durations. "
        f"In {noisy} of 600 measurements the interquartile range exceeded 10% of the raw median. "
        f"Control times in reverse divided by forward ranged from {min(drift):.4f}× to {max(drift):.4f}×. "
        "Treat small or inconsistent differences as inconclusive.",
        "## Strongest and weakest direct requests",
        "Rank the 24 requests per group by the smaller of their two unrounded ratios, "
        "breaking ties by ascending request name. The first and last requests appear below. "
        "Selecting the best among many observations can exaggerate its advantage.",
        "\n".join(best), "\n".join(worst),
        "## Matched changes within the direct grid",
        "Each row changes one setting, holding the shape, claim path and remaining settings fixed. "
        "Medians summarize per-case ratios separately for each order. Worker counts are upper bounds. "
        "Direct scans stay serial. Column folds have at most two or three columns to distribute, "
        "and small tails run serially. Compact delivery retains the same computed polynomial.",
        "\n".join(effects),
        "At the 2,048-pair cutoff, requesting four or eight workers yields identical fold limits. "
        "The first four folds use limits of 2, 2, 2, 2 for the product and 3, 3, 3, 2 for the "
        "other shapes. The remaining folds are serial. "
        f"Across {len(parity)} matched four-versus-eight observations, the median larger-to-smaller "
        f"time ratio exceeded parity by {median(parity):.2%}, with a maximum deviation of "
        f"{max(parity):.2%}. This control describes timing variability on these trials.",
    ]
    return output.getvalue(), "\n\n".join(text) + "\n"


def main():
    """Generate evidence or verify an existing matrix without changing files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true", help="compare against the existing table")
    args = parser.parse_args()
    pair = [read("sc23-forward","grid"), read("sc23-reverse","grid_rev")]
    tsv, md = render(*pair)
    if args.audit:
        check(GRID.read_text() == tsv, "published grid differs")
        if SUMMARY.exists():
            check(SUMMARY.read_text() == md, "grid summary differs")
        print("PASS SC23", len(CASES), "paired cases")
    else:
        for path,data in ((GRID,tsv),(SUMMARY,md)):
            check(not path.exists() or path.read_text() == data, "existing file differs", path)
        GRID.write_text(tsv)
        SUMMARY.write_text(md)
        print("Prepared", GRID, SUMMARY)


if __name__ == "__main__":
    main()
