#!/usr/bin/env python3
"""Check the SC56 requested-heap probe against SC55 winners and emit TSV.

Run heap_holdout.py MEMORY.tsv --winners SC55/winners.tsv > impact.tsv.
The probe runs separately from timing. Each fixture has one ordinary row
and one row per distinct measured mask. A shared mask supplies both cold
and hot comparisons. When ordinary won training the selected peak equals
ordinary. Measurement columns then compare the policy's mask 000 probe.

Peaks exclude the live fixture. Cold includes compilation. Hot includes
retained plan storage, with only proof-time allocations counted per use.
Allocation calls include successful reallocations. Requested bytes count
all requests, including replacement allocations, regardless of lifetime.
"""

import argparse
import csv
from pathlib import Path
import sys

from analysis5 import FAMILIES, POLICIES
from coverage import require
from holdout5 import SIZES, choices, measured, workload
from impact import HEAP, KEY, ORDINARY, hot


def mask(mode):
    """Convert a timed policy name to the probe's unpadded decimal mask."""
    return str(int(mode[-3:]))


def check(case, rows):
    """Verify live-byte balance, stage totals, fold lower bounds and peak overlap."""
    length = 1 << int(case.split("/")[2])
    fixture = rows[ORDINARY]["baseline_live_bytes"]
    # Eight F2, eight Binary64 and eight Quadratic128 input columns.
    require(fixture >= 200 * length, f"fixture smaller than its inputs {case}")
    for mode, r in rows.items():
        key = f"{case}/{mode}"
        require(r["input_bytes"] == 200 * length, f"input payload {key}")
        require(r["baseline_live_bytes"] == r["end_live_bytes"] == fixture,
                f"unbalanced live requests {key}")
        for stage in ("plan_", "proof_"):
            calls, size = r[stage + "allocation_calls"], r[stage + "requested_bytes"]
            peak = r[stage + "peak_extra_bytes"]
            require(r[stage + "realloc_calls"] <= calls <= size, f"{stage}calls {key}")
            require(peak <= size and bool(peak) == bool(calls) == bool(size), f"{stage}size {key}")
        for field in ("allocation_calls", "realloc_calls", "requested_bytes"):
            require(r[field] == r["plan_" + field] + r["proof_" + field], f"total {field} {key}")
        build, retained = r["plan_peak_extra_bytes"], r["plan_retained_bytes"]
        if mode == ORDINARY:
            require(build == retained == 0, f"ordinary plan {key}")
        else:
            require(0 < retained <= build, f"retained plan {key}")
        require(r["peak_extra_bytes"] == max(build, hot(r)), f"peak {key}")
        # Each first fold holds 2^(n-1) extension values. Without affine
        # columns all 24 coexist. A cut retains at least one full column.
        # Across both phases every original is folded exactly once at r0.
        require(r["proof_requested_bytes"] >= 192 * length, f"fold payload {key}")
        folds = 2 if mode != ORDINARY and int(mode) & 64 else 24
        require(r["proof_peak_extra_bytes"] >= folds * 8 * length, f"first fold {key}")


def read(path, selected):
    """Require one row per distinct mode on each of the 20 holdout fixtures."""
    expected = {}
    for w, n in SIZES:
        for family in FAMILIES:
            modes = {mask(measured(selected[family, p], p)) for p in POLICIES}
            expected[workload(family, w, n)] = modes | {ORDINARY}
    data = {case: {} for case in expected}
    with path.open(encoding="utf-8") as file:
        reader = csv.DictReader(file, delimiter="\t")
        names = reader.fieldnames or []
        require(len(names) == len(KEY + HEAP) and set(names) == set(KEY + HEAP), "wrong heap header")
        for row in reader:
            location = f"{path} line {reader.line_num}"
            require(None not in row and None not in row.values(), f"malformed row at {location}")
            case = "/".join(row[k] for k in KEY if k != "mask")
            mode = row["mask"]
            require(case in data and mode in expected[case], f"unexpected {case}/{mode} at {location}")
            require(mode not in data[case], f"duplicate {case}/{mode} at {location}")
            require(all(row[k].isascii() and row[k].isdecimal() for k in HEAP),
                    f"invalid counter at {location}")
            data[case][mode] = {k: int(row[k]) for k in HEAP}
    for case, rows in data.items():
        require(rows.keys() == expected[case], f"missing {case} masks {expected[case] - rows.keys()}")
        check(case, rows)
    return data


def compare(data, selected):
    """Distinguish the frozen selection's peak from the measured plan's costs."""
    yield ["shape", "w", "n", "policy", "selected", "measured", "mask", "fallback", "input_bytes",
           "ordinary_peak_extra_bytes", "selected_peak_extra_bytes", "selected_delta_vs_ordinary_bytes",
           "measured_peak_extra_bytes", "measured_delta_vs_ordinary_bytes", "cold_minus_hot_bytes",
           "plan_peak_bytes", "retained_bytes", "proof_only_peak_bytes", "ordinary_allocation_calls",
           "measured_allocation_calls", "ordinary_requested_bytes", "measured_requested_bytes"]
    for case, rows in data.items():
        family, w, n, *_ = case.split("/")
        ordinary = rows[ORDINARY]
        baseline = ordinary["peak_extra_bytes"]
        for policy in POLICIES:
            choice = selected[family, policy]
            probe = measured(choice, policy)
            mode = mask(probe)
            r = rows[mode]
            peak = hot(r) if policy == "hot" else r["peak_extra_bytes"]
            chosen = baseline if choice == ORDINARY else peak
            prefix = "proof_" if policy == "hot" else ""
            yield [family, w, n, policy, choice, probe, mode, int(choice != probe), r["input_bytes"],
                   baseline, chosen, chosen - baseline, peak, peak - baseline, r["peak_extra_bytes"] - hot(r),
                   r["plan_peak_extra_bytes"], r["plan_retained_bytes"], r["proof_peak_extra_bytes"],
                   ordinary["allocation_calls"], r[prefix + "allocation_calls"],
                   ordinary["requested_bytes"], r[prefix + "requested_bytes"]]


def main():
    """Validate all rows before writing the 40 policy comparisons."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("memory", type=Path)
    parser.add_argument("--winners", type=Path, required=True)
    args = parser.parse_args()
    selected = choices(args.winners)
    data = read(args.memory, selected)
    rows = list(compare(data, selected))
    csv.writer(sys.stdout, delimiter="\t", lineterminator="\n").writerows(rows)
    print("PASS", sum(map(len, data.values())), "heap rows,", len(data), "fixtures,",
          len(rows) - 1, "comparisons", file=sys.stderr)


if __name__ == "__main__":
    main()
