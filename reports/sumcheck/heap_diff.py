#!/usr/bin/env python3
"""Compare the two serial allocator recordings and audit the published tables."""

import argparse
import csv
import hashlib
import io
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent
METRICS = ("peak_extra_bytes", "requested_bytes", "allocation_calls", "realloc_calls")
HEADER = ("case input_bytes baseline_live_bytes peak_extra_bytes allocation_calls "
          "realloc_calls requested_bytes end_live_bytes").split()


def expected():
    """Enumerate the exact serial matrix and the input payload of each case."""
    for n in (8, 16, 18):
        size = 1 << n
        for packet in ("full", "compact"):
            for name in ("materialize", "recompute"):
                yield f"storage/forms/{name}/{packet}/{n}", 48 * size
            for name in ("distinct", "duplicates", "cancel", "square", "mixed"):
                yield f"storage/dots/{name}/{packet}/{n}", 32 * size
            for layout, count in (("dense", size), ("packed", size // 8)):
                for delay in ("immediate", "penultimate", "all"):
                    yield f"storage/stream/{layout}/{delay}/{packet}/{n}", 24 * size + count
            for depth in (3, 4):
                yield f"storage/masked/d{depth}/w1/{packet}/{n}", 25 * size
        for k in (1, 8):
            yield f"storage/packed/open{k}/{n}", k * size // 8


def read(name):
    """Check the manifest, exact case set, byte counts and live allocation balance."""
    path = ROOT / "runs" / "review" / name
    meta = json.loads((path / "heap.json").read_text())
    raw = (path / "heap.tsv").read_bytes()
    if (hashlib.sha256(raw).hexdigest() != meta["sha256"] or meta["repeats"] != 2
            or not re.fullmatch(r"[a-f0-9]{40}", meta["revision"])):
        raise ValueError(f"{name} checksum, repeat count or revision")
    cases = dict(expected())
    rows = csv.DictReader(io.StringIO(raw.decode()), delimiter="\t")
    if rows.fieldnames != HEADER:
        raise ValueError(f"{name} unexpected columns")
    results = {}
    for row in rows:
        key = row.pop("case")
        if key in results or key not in cases or None in row:
            raise ValueError(f"{name} invalid or duplicate case {key}")
        values = {k: int(v) for k, v in row.items()}
        if (min(values.values()) < 0 or values["input_bytes"] != cases[key]
                or values["baseline_live_bytes"] != values["end_live_bytes"]
                or not 0 < values["peak_extra_bytes"] <= values["requested_bytes"]
                or values["allocation_calls"] <= values["realloc_calls"]):
            raise ValueError(f"{name} invalid counters for {key}")
        results[key] = values
    if len(cases) != 96 or results.keys() != cases.keys():
        raise ValueError(f"{name} missing cases {cases.keys() - results.keys()}")
    return meta, results


def compare():
    """Derive deltas in bytes and calls, preserving every increase and tie."""
    a, old = read("heap37")
    b, new = read("heap45")
    if (a["revision"] == b["revision"] or
            any(a[k] != b[k] for k in ("command", "flags", "rustc"))):
        raise ValueError("expected distinct revisions with the same build settings")
    lines = ["# Serial heap requests across the review changes", "",
             f"Before [heap37](runs/review/heap37/heap.json) at `{a['revision']}`.",
             f"After [heap45](runs/review/heap45/heap.json) at `{b['revision']}`.", "",
             "The [96 matched rows](heap-delta.tsv) cover 8, 16 and 18 variables. "
             "Each recording required identical results in two processes and a return "
             "to the starting live byte count. One invocation follows an untimed warmup. "
             "The fixtures, independent openings and reference traces are already live. "
             "Only serial operations are counted.", "",
             "Peak extra bytes measure the largest increase in live allocation sizes. "
             "Requested bytes sum all successful requests, including the full new size "
             "on each resize. Calls include resizes. Neither counter measures RSS, "
             "stack scratch or elapsed time. Positive deltas mean increases.", "",
             "| Counter | Lower | Same | Higher | Largest saving | Largest increase |",
             "| --- | ---: | ---: | ---: | ---: | ---: |"]
    delta = {key: [new[key][m] - old[key][m] for m in METRICS] for key in old}
    for metric, changes in zip(METRICS, zip(*delta.values())):
        lines.append(f"| {metric} | {sum(x < 0 for x in changes)} | {changes.count(0)} "
                     f"| {sum(x > 0 for x in changes)} | {-min(0, *changes):,} | {max(0, *changes):,} |")
    lines += ["", "## Full delivery and packed openings at 18 variables, plus every regression",
              "", "These rows include every increase, even when other counters fell. "
              "Releasing one form at a time can reduce the peak while requesting the same "
              "total space. Smaller temporary tables can cut requests without changing "
              "a peak dominated by folded columns.", "",
              "| Case | Peak B before | Peak B after | Δ peak B | Δ requested B | Δ calls | Δ resizes |",
              "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    data = io.StringIO()
    out = csv.writer(data, delimiter="\t", lineterminator="\n")
    out.writerow(["case", "input_bytes"] +
                 [f"{m}_{suffix}" for m in METRICS for suffix in ("before", "after", "delta")])
    for key, changes in sorted(delta.items()):
        row = [key, old[key]["input_bytes"]]
        for m, diff in zip(METRICS, changes):
            row.extend([old[key][m], new[key][m], diff])
        out.writerow(row)
        if max(changes) > 0 or key.endswith("/full/18") or ("/open" in key and key.endswith("/18")):
            lines.append(f"| {key} | {row[2]:,} | {row[3]:,} | " +
                         " | ".join(f"{x:+,}" if x else "0" for x in changes) + " |")
    lines += ["", "To reproduce each input, run `python3 -B reports/sumcheck/heap_review.py NAME` "
              "from a clean checkout at the corresponding commit with an unused run name. "
              "Compare its `target/bench-runs/NAME/heap.tsv` checksum to the archived manifest. "
              "To verify this report, run `python3 -B reports/sumcheck/heap_diff.py --audit`.", ""]
    return {"heap-delta.tsv": data.getvalue(), "heap-delta.md": "\n".join(lines)}


def main():
    """Write the summaries or require an exact match without modifying the files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    for name, text in compare().items():
        path = ROOT / name
        if args.audit:
            if path.read_bytes() != text.encode():
                raise ValueError(f"stale {name}")
        else:
            path.write_bytes(text.encode())
    print("Verified 96 matched heap cases" if args.audit else "Wrote 96 matched heap cases")


if __name__ == "__main__":
    main()
