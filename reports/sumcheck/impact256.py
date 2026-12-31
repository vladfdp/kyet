#!/usr/bin/env python3
"""Verify the eight-switch heap and work probes, then report selected plans.

One row per width, family and compilation policy. Extra peaks exclude the
fixture. Hot includes the retained plan, cold also accounts for compilation.
Use --extremes to include ordinary and both extreme plans in each group.
"""

import argparse
import csv
from pathlib import Path
import sys

from impact import HEAP, KEY, ORDINARY, WORK, WORKLOADS, check_heap, check_plans, hot, require

MASKS = range(256)
POLICIES = ("cold", "hot")
REGROUP = 4 | 8
COST, FORMS, INVERT = 16, 64, 128


def read(path, fields):
    """Match the frozen fixture IDs and require each mode exactly once."""
    modes = {str(mask): mask for mask in MASKS}
    if fields == HEAP:
        modes[ORDINARY] = ORDINARY
    result = {case: {} for case in WORKLOADS}
    with path.open(encoding="utf-8") as file:
        reader = csv.reader(file, delimiter="\t")
        columns = KEY + fields
        require(next(reader, None) == columns, f"wrong header {path}")
        for row in reader:
            location = f"{path} line {reader.line_num}"
            require(len(row) == len(columns), f"malformed row at {location}")
            case = "/".join(row[:3] + row[4:len(KEY)])
            require(case in result and row[3] in modes, f"unknown fixture or mask at {location}")
            mask = modes[row[3]]
            require(mask not in result[case], f"duplicate {case}/{mask} at {location}")
            numbers = row[len(KEY):]
            require(all(x.isascii() and x.isdecimal() for x in numbers), f"invalid count at {location}")
            result[case][mask] = dict(zip(fields, map(int, numbers)))
    for case, rows in result.items():
        missing = set(modes.values()) - rows.keys()
        require(not missing, f"missing {case} masks {missing} in {path}")
    return result


def identities():
    """Find redundant masks from the conditions that activate each filter."""
    pairs = {}
    for mask in range(INVERT, 256):
        if not mask & FORMS:
            # There is no affine pass for the high bit to change.
            pairs[mask] = mask ^ INVERT
        elif not mask & REGROUP:
            # Only the affine filter matters, so invert the historical cost bit.
            pairs[mask] = mask ^ INVERT ^ COST
    require(len(pairs) == 80, "expected 80 redundant high masks")
    for mask in range(INVERT):
        if mask & COST and not mask & (FORMS | REGROUP):
            pairs[mask] = mask ^ COST
    require(len(pairs) == 88, "expected eight further historical identities")
    return pairs


def validate(heap, plans):
    """Check all plans, requested heap lifetimes and equivalent policy pairs."""
    require(len(heap) == len(plans) == 20, "expected 20 graph fixtures")
    pairs = identities()
    for case in WORKLOADS:
        work, memory = plans[case], heap[case]
        check_plans(case, work)
        check_heap(case, memory, work)
        for mask, equivalent in pairs.items():
            label = f"{case} masks {mask} and {equivalent}"
            require(work[mask] == work[equivalent], f"different static counts for {label}")
            require(memory[mask] == memory[equivalent], f"different heap requests for {label}")
        # Hold the rewrite filter fixed. Applying column costs can reject
        # cuts, including the whole plan, but cannot create new candidates.
        for mask in range(FORMS, INVERT):
            other = mask ^ INVERT
            filtered, eager = (mask, other) if mask & COST else (other, mask)
            require(work[filtered]["materialized_columns"] <= work[eager]["materialized_columns"],
                    f"filter grew column count for {case} masks {filtered} and {eager}")
        if case.startswith("affine/"):
            w = int(case.split("/")[1])
            counts = [work[m]["materialized_columns"] for m in (64, 80, 192, 208)]
            require(counts == [w + 4, 4, 4, w + 4], f"affine policy polarity {case} {counts}")
    return len(pairs) * len(WORKLOADS)


def winners(path):
    """Read exactly one selection per family and policy, including ordinary."""
    required = {(case.split("/")[0], policy) for case in WORKLOADS for policy in POLICIES}
    choices = {}
    valid = {f"{p}{m:03}": m for p in POLICIES for m in MASKS}
    with path.open(encoding="utf-8") as file:
        reader = csv.DictReader(file, delimiter="\t")
        require(reader.fieldnames and reader.fieldnames[:3] == ["family", "policy", "selected"],
                "unexpected winner columns")
        for row in reader:
            key = row["family"], row["policy"]
            require(key in required and key not in choices, f"unexpected or duplicate winner {key}")
            mode = row["selected"]
            require(mode == ORDINARY or (mode in valid and mode.startswith(key[1])),
                    f"invalid winner {mode} for {key}")
            choices[key] = ORDINARY if mode == ORDINARY else valid[mode]
    require(choices.keys() == required, f"missing winners {required - choices.keys()}")
    return choices


def compare(heap, plans, choices, extremes):
    """Report each selection on both input sizes with the matching ordinary control."""
    yield ["shape", "w", "n", "policy", "role", "mask", "input_bytes", "peak_extra_bytes",
           "delta_vs_ordinary_bytes", "cold_minus_hot_bytes", "plan_peak_bytes", "retained_bytes",
           "proof_only_peak_bytes", *WORK]
    for case in WORKLOADS:
        key = case.split("/")[:3]
        rows = heap[case]
        for policy in POLICIES:
            peaks = {mask: hot(r) if policy == "hot" else r["peak_extra_bytes"]
                     for mask, r in rows.items()}
            selected = []
            if extremes:
                selected.extend([(ORDINARY, ORDINARY), ("lowest", min(MASKS, key=peaks.get)),
                                 ("highest", max(MASKS, key=peaks.get))])
            selected.append(("time winner", choices[key[0], policy]))
            for role, mask in selected:
                r = rows[mask]
                stats = plans[case][mask].values() if mask != ORDINARY else ["NA"] * len(WORK)
                yield [*key, policy, role, mask, r["input_bytes"], peaks[mask],
                       peaks[mask] - peaks[ORDINARY], r["peak_extra_bytes"] - hot(r),
                       r["plan_peak_extra_bytes"], r["plan_retained_bytes"],
                       r["proof_peak_extra_bytes"], *stats]


def main():
    """Validate all 10,260 measurements before writing the selected TSV rows."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("memory", type=Path)
    parser.add_argument("stats", type=Path)
    parser.add_argument("--winners", type=Path, required=True)
    parser.add_argument("--extremes", action="store_true")
    args = parser.parse_args()
    heap = read(args.memory, HEAP)
    plans = read(args.stats, WORK)
    pairs = validate(heap, plans)
    choices = winners(args.winners)
    summary = list(compare(heap, plans, choices, args.extremes))
    csv.writer(sys.stdout, delimiter="\t", lineterminator="\n").writerows(summary)
    print("PASS", sum(map(len, heap.values())), "heap rows,", sum(map(len, plans.values())),
          "plans,", pairs, "policy identities,", len(summary) - 1, "comparisons", file=sys.stderr)


if __name__ == "__main__":
    main()
