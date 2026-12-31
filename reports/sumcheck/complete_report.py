#!/usr/bin/env python3
"""Summarize the full SC35 worker grid from the workspace root or check it with --audit."""

import argparse
import csv
import io
import json
import statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path

import confirm_report as confirm
from sensitivity import ROOT, decision, read_samples, require
from worker_report import FOUR, GROUPS, LIMITS, SERIAL, SHAPES, control_cells, fmt, mode, ratio

TABLE = ROOT / "workers20.tsv"
SUMMARY = Path("target/next/complete-table.md")
FILTER = "^sumcheck/confirm_grid/"


def full_order(direction, ids, shortlist):
    """Match the complete recordings to the earlier confirmation build and settings."""
    name = "sc35-full-" + direction
    record = json.loads((ROOT / "runs" / f"{name}.json").read_bytes())
    revision, settings, _ = shortlist
    variant = {"forward": "confirm_grid", "reverse": "confirm_grid_rev"}[direction]
    require(record["name"] == name and record["schema_version"] == 1
            and record["filter"] == FILTER, f"{name} manifest")
    require(record["source"] == {"revision": revision, "sumcheck": variant, "status": ""}
            and record["settings"] == settings, f"{name} provenance or settings")
    samples = read_samples(record, ids)
    return {k: v[1] for k, v in samples.items()}


def counts(pairs, margin=False):
    """Count repeated gains, losses and unresolved comparisons at the specified margin."""
    tally = Counter(decision(pair, margin) for pair in pairs)
    return " / ".join(str(tally[c]) for c in "GLS")


def drift(pairs):
    """Compare equal requests across recordings without assuming an order effect."""
    factors = [max(p) / min(p) for p in pairs]
    return (f"{sum(x * 10 > 11 for x in factors)} of {len(factors)} differ by over 10% "
            f"(median {float(statistics.median(factors)):.4f}×, maximum {float(max(factors)):.4f}×)")


def repeated(times):
    """Count requests clearing each margin in both orders at both sizes."""
    grid = {}
    with confirm.TABLE.open(newline="") as stream:
        for record in csv.DictReader(stream, delimiter="\t"):
            key = record["benchmark"]
            require(key not in grid, "duplicate SC34 timing")
            grid[key] = tuple(Fraction(record[d + "_ns"]) for d in ("forward", "reverse"))
    require(grid.keys() == confirm.CASES, "incomplete SC34 grid")

    def both(shape, method, limit):
        """Keep the two pairs in screen then follow-up order."""
        return grid[confirm.case(shape, method, limit)] + times[confirm.key(shape, method, limit)]

    rows = ["| Shape | Worker requests | ≥1.05× serial SIMD | >1× four SIMD | ≥1.05× four SIMD |",
            "| --- | ---: | ---: | ---: | ---: |"]
    for shape in SHAPES:
        serial = both(shape, "simd", SERIAL)
        four = both(shape, "simd", FOUR)
        total = beats_serial = beats_four = margin = 0
        for tag, method in GROUPS:
            if tag != shape:
                continue
            for limit in LIMITS[1:]:
                total += 1
                trial = both(shape, method, limit)
                beats_serial += decision(ratio(serial, trial), True) == "G"
                if method == "simd" and limit == FOUR:
                    continue
                beats_four += decision(ratio(four, trial), False) == "G"
                margin += decision(ratio(four, trial), True) == "G"
        rows.append(f"| {shape} | {total} | {beats_serial} | {beats_four} | {margin} |")
    return "\n".join(rows)


def render():
    """Compute every comparison from unrounded ratios of exported filtered medians."""
    picks = confirm.selection()
    pattern, subset = confirm.manifest(picks)
    ids = {confirm.key(s, m, x) for s, m in GROUPS for x in LIMITS}
    require(len(ids) == 954 and subset < ids, "incomplete SC35 catalog")
    small = [confirm.read(d, pattern, subset) for d in ("forward", "reverse")]
    require(small[0][:2] == small[1][:2], "shortlist settings")
    orders = [full_order(d, ids, trial) for d, trial in zip(("forward", "reverse"), small)]
    times = {key: tuple(order[key] for order in orders) for key in ids}
    overlap = [(trial[2][k], order[k]) for trial, order in zip(small, orders) for k in subset]

    out = io.StringIO()
    writer = csv.writer(out, delimiter="\t", lineterminator="\n")
    header = ["benchmark", "shape", "method", "workers", "min_pairs", "first_ranges",
              "sc34_shortlist_rank", "sc35_full_rank", "forward_ns", "reverse_ns"]
    for prefix in ("serial_simd", "serial_method", "four_simd"):
        header.extend(f"{prefix}_{column}" for column in
                      ("forward_ns", "reverse_ns", "forward_x", "reverse_x", "min_x", "repeat"))
    writer.writerow(header)
    comparisons = [[], [], []]
    hits = leaders = podium = 0
    best, shortlisted = {}, {}
    for shape, method in GROUPS:
        baseline = times[confirm.key(shape, "simd", SERIAL)]
        four = times[confirm.key(shape, "simd", FOUR)]
        local = {x: times[confirm.key(shape, method, x)] for x in LIMITS}
        controls = [baseline, local[SERIAL], four]
        ranked = confirm.ranked(method, LIMITS[1:], baseline, local)
        picks_here = picks[shape, method]
        hits += ranked[0] in picks_here
        leaders += ranked[0] == picks_here[0]
        podium += len(set(ranked[:3]) & set(picks_here))
        for x, trial in local.items():
            name = mode(method, x)
            row = [confirm.key(shape, method, x), shape, method, *x, x[0],
                   picks_here.index(x) + 1 if x in picks_here else "",
                   ranked.index(x) + 1 if x != SERIAL else "",
                   *(f"{float(t):.4f}" for t in trial)]
            for i, control in enumerate(controls):
                row.extend(control_cells(control, trial))
                if x != SERIAL and not (i == 2 and method == "simd" and x == FOUR):
                    comparisons[i].append(ratio(control, trial))
            writer.writerow(row)
            if x == SERIAL:
                continue
            entry = (-min(ratio(baseline, trial)), name, trial)
            for winners in ([best, shortlisted] if x in picks_here else [best]):
                if shape not in winners or entry < winners[shape]:
                    winners[shape] = entry
    require(list(map(len, comparisons)) == [945, 945, 940], "SC35 comparison counts")
    totals = ["| Control | Requests | Direction | 5% margin |", "| --- | ---: | ---: | ---: |"]
    for label, pairs in zip(("Serial SIMD", "Own serial", "Four SIMD"), comparisons):
        totals.append(f"| {label} | {len(pairs)} | {counts(pairs)} | {counts(pairs, True)} |")
    table = ["| Shape | Best request | Four SIMD ms | Best ms | vs four SIMD | Best finalist | vs finalist |",
             "| --- | --- | ---: | ---: | ---: | --- | ---: |"]
    shape_hits = 0
    for shape in SHAPES:
        _, winner, trial = best[shape]
        _, finalist, alternate = shortlisted[shape]
        shape_hits += winner == finalist
        four = times[confirm.key(shape, "simd", FOUR)]
        table.append(f"| {shape} | `{winner}` | {fmt(four, 1_000_000)} | {fmt(trial, 1_000_000)} | "
                     f"{fmt(ratio(four, trial))} | `{finalist}` | {fmt(ratio(alternate, trial))} |")

    text = [
        "## Complete 20-variable grid",
        "The [full grid](workers20.tsv) covers 945 nonserial requests and nine serial controls "
        "in each order. These additional recordings use the same build, seed, size and settings "
        "as the confirmation. The screen and confirmation choices remain fixed. All speedups below "
        "use controls from the full grid in the same shape and order. The first scan permits every "
        "requested limit. Actual thread occupancy was not measured.",
        "Counts give repeated gains / repeated losses / other. Direction requires ratios above "
        "one twice or below one twice. The symmetric margin requires at least 1.05× twice or at "
        "most 1/1.05× twice. Four SIMD uses `simd_w04_m2048` and excludes five self-comparisons.",
        "\n".join(totals),
        f"The SC34 shortlist contained {hits} of nine full-grid family winners and {podium} of "
        f"27 top-three positions. The number of families retaining the original leader "
        f"was {leaders} out of nine. The shortlist contained the top request for {shape_hits} of five shapes. Rank nonserial requests by the smaller "
        "of their two ratios against serial SIMD, then ascending request name. Compare each winner "
        "with the best SC34 finalist for that shape using these same full-grid timings. Selection "
        "and comparison on the same measurements can exaggerate gains. A winner by this score "
        "can lose in one order.",
        "Time and control-to-winner ratios show forward / reverse. Values below one indicate losses.",
        "\n".join(table),
        f"Taking larger divided by smaller times across orders, {drift(times.values())}. "
        f"Matching the earlier confirmation to these recordings in the same direction, {drift(overlap)}. "
        "These differences include scheduling and run variability. Shared fixtures and controls "
        "prevent treating the counts as independent trials.",
        "### Repeatability across both sizes",
        "Count the requests that met each threshold in all four full-grid observations, "
        "two orders each at 18 and 20 variables. Every quotient compares a control and "
        "request within the same recording. No timings are divided across revisions. "
        "The four-worker columns exclude that control itself, leaving one fewer comparison "
        "per shape. These counts describe the measured fixtures and include repeated range "
        "schedules at 18 variables.",
        repeated(times),
    ]
    return out.getvalue(), "\n\n".join(text) + "\n"


def main():
    """Produce the full grid artifacts or verify both published artifacts without writing."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true", help="check workers20.tsv and 041-sc35.md")
    args = parser.parse_args()
    tsv, md = render()
    if args.audit:
        require(TABLE.read_bytes() == tsv.encode(), "workers20.tsv differs")
        require(confirm.REPORT.read_text().count(md.strip()) == 1, "SC35 full-grid summary differs")
        print("PASS SC35 full grid 954 paired cases")
    else:
        artifacts = ((TABLE, tsv), (SUMMARY, md))
        for path, data in artifacts:
            require(not path.exists() or path.read_bytes() == data.encode(), f"existing file differs {path}")
        for path, data in artifacts:
            if not path.exists():
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data.encode())
        print("Prepared", TABLE, SUMMARY)


if __name__ == "__main__":
    main()
