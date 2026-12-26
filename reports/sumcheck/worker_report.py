#!/usr/bin/env python3
"""Pair both SC34 orders from the workspace root. Use --audit for read-only checks."""

import argparse
import csv
import io
import json
import re
import statistics
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

from sensitivity import ROOT, decision, read_samples, require

TABLE = ROOT / "workers.tsv"
SUMMARY = Path("target/next/worker-table.md")
REPORT = ROOT / "040-sc34.md"
SHAPES = ("product", "cubic", "mixed", "extension", "mixed10")
GROUPS = [(s, m) for s in SHAPES for m in
          (("simd", "masks3", "masks4") if s in ("mixed", "mixed10") else ("simd",))]
SERIAL = (1, 2048)
FOUR = (4, 2048)
LIMITS = [SERIAL] + [(n, 1 << k) for n in range(2, 17) for k in range(8, 15)]
LABELS = {"G": "gain", "L": "loss", "S": "split/tie"}


def mode(method, limit):
    """Match the Rust method and worker labels."""
    n, minimum = limit
    return f"{method}_w{n:02}_m{minimum}"


def case(shape, method, limit):
    """Return one complete proof's archived ID."""
    return f"sumcheck/worker_grid/{shape}/{mode(method, limit)}/18"


CASES = {case(s, m, limit) for s, m in GROUPS for limit in LIMITS}


@dataclass
class Order:
    """Hold verified times and summary diagnostics for a single recording."""

    revision: str
    settings: dict
    times: dict
    total: int
    kept: int
    noisy: int


def read(direction):
    """Validate all samples and exported medians against the nine expected grids."""
    name = "sc34-" + direction
    record = json.loads((ROOT / "runs" / f"{name}.json").read_bytes())
    source, settings = record["source"], record["settings"]
    expected = {"forward": "worker_grid", "reverse": "worker_grid_rev"}[direction]
    require(record["name"] == name and record["schema_version"] == 1, f"{name} manifest")
    require(source["sumcheck"] == expected and source["status"] == ""
            and re.fullmatch("[0-9a-f]{40}", source["revision"]), f"{name} provenance")
    require(settings["Cargo features"] == ["kyet-sumcheck/parallel"], f"{name} worker feature")
    require(len(CASES) == 954, "invalid SC34 catalog")
    medians = read_samples(record, CASES)
    total = kept = noisy = 0
    for sample in record["samples"].values():
        times = [t / i for t, i in zip(sample["times"], sample["iters"])]
        low, center, high = statistics.quantiles(times, method="inclusive")
        width = high - low
        total += len(times)
        kept += sum(low - 3 * width <= x <= high + 3 * width for x in times)
        noisy += width > 0.1 * center
    return Order(source["revision"], settings, {k: v[1] for k, v in medians.items()}, total, kept, noisy)


def ratio(control, trial):
    """Compare only within the same recording and shape."""
    return tuple(x / y for x, y in zip(control, trial))


def label(pair):
    """Report the common direction or a split including ties."""
    return LABELS[decision(pair, False)]


def counts(pairs):
    """Summarize repeated gains, repeated losses and undetermined pairs."""
    tally = Counter(decision(p, False) for p in pairs)
    return " / ".join(str(tally[c]) for c in "GLS")


def fmt(pair, unit=1):
    """Display both orders with four decimal places."""
    return " / ".join(f"{float(x / unit):.4f}" for x in pair)


def control_cells(control, candidate):
    """Export matched control times, speedups, the smaller ratio and direction."""
    pair = ratio(control, candidate)
    return [*(f"{float(x):.4f}" for x in control),
            *(f"{float(x):.9f}" for x in (*pair, min(pair))), label(pair)]


def render(forward, reverse):
    """Return every trial as TSV and the exact Markdown section to publish."""
    require(forward.revision == reverse.revision and forward.settings == reverse.settings,
            "incompatible SC34 revisions or settings")
    orders = (forward, reverse)

    def times(shape, method, limit):
        """Get the paired filtered medians in nanoseconds."""
        return tuple(order.times[case(shape, method, limit)] for order in orders)

    out = io.StringIO()
    writer = csv.writer(out, delimiter="\t", lineterminator="\n")
    header = ["benchmark", "shape", "method", "workers", "min_pairs", "first_ranges",
              "same_as_w08", "forward_ns", "reverse_ns"]
    for prefix in ("serial_simd", "serial_method", "four_simd"):
        header.extend(f"{prefix}_{column}" for column in
                      ("forward_ns", "reverse_ns", "forward_x", "reverse_x", "min_x", "repeat"))
    writer.writerow(header)
    families = ["| Shape | Method | vs serial SIMD | vs own serial | First | Second | Third |",
                "| --- | --- | ---: | ---: | ---: | ---: | ---: |"]
    comparison = ["| Shape | Request | Four SIMD ms | Request ms | Ratio | Repeat | Score range |",
                  "| --- | --- | ---: | ---: | ---: | --- | ---: |"]
    vs_simd, vs_method, jitter, duplicates, drift = [], [], [], [], []
    for shape in SHAPES:
        baseline, four = times(shape, "simd", SERIAL), times(shape, "simd", FOUR)
        drift.append(baseline[1] / baseline[0])
        candidates = []
        for s, method in GROUPS:
            if s != shape:
                continue
            own = times(shape, method, SERIAL)
            ranked, own_pairs = [], []
            for limit in LIMITS:
                workers, minimum = limit
                candidate = times(shape, method, limit)
                same = minimum == 16384 and workers > 8
                writer.writerow([case(shape, method, limit), shape, method, workers, minimum,
                                 min(workers, (1 << 17) // minimum), int(same),
                                 *(f"{float(x):.4f}" for x in candidate),
                                 *control_cells(baseline, candidate), *control_cells(own, candidate),
                                 *control_cells(four, candidate)])
                if limit == SERIAL:
                    continue
                pair = ratio(baseline, candidate)
                ranked.append((min(pair), mode(method, limit), candidate, pair))
                own_pairs.append(ratio(own, candidate))
                if same:
                    p = ratio(times(shape, method, (8, minimum)), candidate)
                    duplicates.append(p)
                    jitter.extend(max(x, 1 / x) - 1 for x in p)
            ranked.sort(key=lambda r: (-r[0], r[1]))
            pairs = [r[3] for r in ranked]
            vs_simd.extend(pairs)
            vs_method.extend(own_pairs)
            candidates.extend(ranked)
            top = [f"`{name.split('_', 1)[1]}` {float(score):.4f}×"
                   for score, name, _, _ in ranked[:3]]
            families.append(f"| {shape} | {method} | {counts(pairs)} | {counts(own_pairs)} | "
                            + " | ".join(top) + " |")
        score, best, candidate, _ = min(candidates, key=lambda r: (-r[0], r[1]))
        vs_four = ratio(four, candidate)
        repeat = "same request" if best == mode("simd", FOUR) else label(vs_four)
        low = min(r[0] for r in candidates)
        comparison.append(f"| {shape} | `{best}` | {fmt(four, 1_000_000)} | "
                          f"{fmt(candidate, 1_000_000)} | {fmt(vs_four)} | {repeat} | "
                          f"{float(low):.4f}–{float(score):.4f}× |")
    require(len(vs_simd) == len(vs_method) == 945 and len(duplicates) == 72, "worker grid counts")
    text = [
        "## Worker requests in both orders",
        f"Each recording on `{forward.revision}` covers 954 whole-proof benchmark cases at 18 variables. "
        f"Both orders use the same fixtures and {forward.total // len(CASES)} sample batches per case. "
        "Counts are descriptive. Multiple requests share each serial control. "
        "The [full grid](workers.tsv) retains all 945 worker requests and nine serial controls. "
        "Ratios divide control time by request time in the same recording and shape. "
        "Each time is the exported filtered median in nanoseconds, rounded to four decimal places. "
        "Ranking and repeat decisions use those times before rounding any ratios. "
        "Pairs show forward then reverse order. A ratio below one is a regression.",
        f"The outer Tukey fences retained {forward.kept + reverse.kept:,} of "
        f"{forward.total + reverse.total:,} sample batches. The interquartile range exceeded "
        f"10% of the raw median for {forward.noisy + reverse.noisy} of 1,908 measurements. "
        f"Serial SIMD reverse-to-forward times ranged from {float(min(drift)):.4f}× "
        f"to {float(max(drift)):.4f}× across the five shapes.",
        "### Leading requests by shape and method",
        "Counts give faster twice / slower twice / split or tied. Across all worker requests "
        f"the counts were {counts(vs_simd)} against each shape’s serial SIMD control and "
        f"{counts(vs_method)} against its method’s own serial control. Each row covers 105 "
        "worker requests. The score is the smaller of the two ratios to serial SIMD. "
        "Rank by decreasing score, breaking ties by ascending method and request name.",
        "\n".join(families),
        "### Selected requests against four SIMD workers",
        "For each shape, compare its highest scoring request across all methods with "
        "`simd_w04_m2048` in both orders. The score range spans all worker requests for that "
        "shape against serial SIMD. The ratio column uses the four-worker control instead. "
        "Both orders contribute to selection. Screening many requests on the same fixtures "
        "can exaggerate the selected advantage. These rankings need independent confirmation.",
        "\n".join(comparison),
        "### Repeated schedules",
        "At 16,384 pairs per worker the first round has at most eight ranges. "
        "Limits 8 through 16 therefore have identical planned range counts throughout the proof. "
        "The 954 IDs represent 882 distinct shape, method and planned schedule combinations. "
        "Comparing each extra request with limit 8 at the same minimum in its own family gives "
        f"{counts(duplicates)} across 72 matched comparisons. Among the 144 directional comparisons, "
        f"the median larger-to-smaller time ratio exceeded parity by {float(statistics.median(jitter)):.2%}, "
        f"with a maximum deviation of {float(max(jitter)):.2%}. This measures observed variability "
        "in these recordings and does not establish a bound on timing error.",
    ]
    return out.getvalue(), "\n\n".join(text) + "\n"


def main():
    """Generate the two artifacts or check both published files without writing."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true", help="verify workers.tsv and 040-sc34.md")
    args = parser.parse_args()
    forward, reverse = read("forward"), read("reverse")
    tsv, md = render(forward, reverse)
    if args.audit:
        report = REPORT.read_text()
        require(f"Implementation `{forward.revision}`" in report, "SC34 report revision differs")
        require(TABLE.read_bytes() == tsv.encode(), "workers.tsv differs")
        require(report.count(md.strip()) == 1, "SC34 report must contain one complete worker summary")
        print("PASS SC34", len(CASES), "paired cases")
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
