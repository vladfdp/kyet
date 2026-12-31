#!/usr/bin/env python3
"""Check circuit heap and static-work probes, then write peak comparisons to stdout.

All peaks are extra requested live bytes above the original fixture. A hot
proof still needs the retained plan. The proof-only column excludes it.
Lowest and highest compare the 128 plans, with ties going to the lower mask.
"""

import argparse
import csv
from pathlib import Path
import sys

from coverage import WORKLOADS

KEY = "shape w n mask gates live_gates degree depth fanout".split()
HEAP = """
    input_bytes baseline_live_bytes
    plan_peak_extra_bytes plan_retained_bytes plan_allocation_calls plan_realloc_calls plan_requested_bytes
    proof_peak_extra_bytes proof_allocation_calls proof_realloc_calls proof_requested_bytes
    peak_extra_bytes allocation_calls realloc_calls requested_bytes end_live_bytes
""".split()
WORK = "plan_gates first_products first_slots later_products later_slots materialized_columns".split()
MASKS = range(128)
ORDINARY = "ordinary"


def require(ok, message):
    """Raise on invalid measurements even under python -O."""
    if not ok:
        raise ValueError(message)


def read(path, fields):
    """Check all public graph fields and the exact set of masks per fixture."""
    masks = set(MASKS)
    if fields == HEAP:
        masks.add(ORDINARY)
    rows = {case: {} for case in WORKLOADS}
    with path.open(encoding="utf-8") as file:
        reader = csv.DictReader(file, delimiter="\t")
        require(reader.fieldnames == KEY + fields, f"wrong header {path}")
        for row in reader:
            location = f"{path} line {reader.line_num}"
            require(None not in row and None not in row.values(), f"malformed row at {location}")
            case = "/".join(row[k] for k in KEY if k != "mask")
            mask = row["mask"] if row["mask"] == ORDINARY else int(row["mask"])
            require(case in rows and mask in masks, f"unexpected case {case}/{mask} at {location}")
            require(mask not in rows[case], f"duplicate {case}/{mask} at {location}")
            values = {k: int(row[k]) for k in fields}
            require(min(values.values()) >= 0, f"negative value at {location}")
            rows[case][mask] = values
    for case, values in rows.items():
        require(values.keys() == masks, f"missing {case} masks {masks - values.keys()} in {path}")
    return rows


def dense(shape, w):
    """Count all-off products and slots analytically, including all 24 input pairs."""
    if shape in ("copies", "reversed", "shared"):
        pairs = 1 if shape == "shared" else 2 * w
        return 8 * pairs + 16 * w, 44 + 9 * pairs + 22 * w
    if shape == "grid":
        triples = (5 if w == 32 else 8) ** 3
        return 10 * triples, 44 + 11 * triples
    if shape == "cancel":
        return 7 * w + 3 * (w // 2), 45 + 67 * w // 4
    if shape == "powers":
        # Each schoolbook square uses the square of its input width.
        # The first sum has width 9. All remaining sums have width 17.
        square_inputs = [1 + (1 << k) for i in range(w) for k in range(2 + i % 3)]
        products = 2 * w + sum(width**2 for width in square_inputs)
        slots = 48 + 5 * w + 9 + 17 * (w - 2) + sum(2 * width - 1 for width in square_inputs)
        return products, slots
    if shape == "affine":
        return 12 * w, 45 + 29 * w
    if shape == "chain":
        return 4 * w + 4 * (w // 8), 45 + 10 * w + 6 * (w // 8)
    if shape == "diamonds":
        return 10 + 6 * w, 55 + 17 * w
    if shape == "distinct":
        return 10 * w, 44 + 20 * w
    raise ValueError(f"unknown shape {shape}")


def check_plans(case, plans):
    """Cross-check the dense control and compare masks that differ in one switch."""
    shape, w, n, gates, *_ = case.split("/")
    products, slots = dense(shape, int(w))
    expected = [int(gates), products, slots, products, slots, 0]
    require(list(plans[0].values()) == expected, f"dense counts {case}")
    require(plans[0] == plans[16], f"cost-only plan changed {case}")
    for mask, p in plans.items():
        key = f"{case}/{mask}"
        count, cols = p["plan_gates"], p["materialized_columns"]
        require(0 < count <= 2 * int(gates) and cols <= count, f"gate count {key}")
        require(cols * (16 << int(n)) <= 64 << 20, f"column budget {key}")
        require(0 < p["later_slots"] <= p["first_slots"], f"scratch {key}")
        require(p["later_products"] <= p["first_products"], f"products {key}")
        if mask & 64:
            base = plans[mask ^ 64]
            require(count <= base["plan_gates"], f"affine cuts grew {key}")
            require(cols or p == base, f"inactive cuts changed work {key}")
        else:
            require(cols == 0, f"unexpected affine columns {key}")
        if mask & 32:
            base = plans[mask ^ 32]
            require((count, cols) == (base["plan_gates"], base["materialized_columns"]),
                    f"coefficient demand changed shape {key}")
            require(p["first_products"] <= base["first_products"]
                    and p["first_slots"] <= base["first_slots"] + 1, f"sparse work {key}")
        else:
            require(p["first_slots"] == p["later_slots"] >= count
                    and p["first_products"] == p["later_products"], f"dense work {key}")


def hot(row):
    """Return additional live bytes during a proof with a retained plan."""
    return row["plan_retained_bytes"] + row["proof_peak_extra_bytes"]


def check_heap(case, rows, plans):
    """Check peak overlap, allocation counts, lifetime balance and scratch lower bounds."""
    length = 1 << int(case.split("/")[2])
    fixture = rows[ORDINARY]["baseline_live_bytes"]
    require(fixture >= 200 * length, f"missing inputs {case}")
    for mask, row in rows.items():
        key = f"{case}/{mask}"
        require(row["input_bytes"] == 200 * length, f"input payload {key}")
        require(row["baseline_live_bytes"] == row["end_live_bytes"] == fixture,
                f"unbalanced live requests {key}")
        for stage in ("plan_", "proof_"):
            calls = row[stage + "allocation_calls"]
            size = row[stage + "requested_bytes"]
            peak = row[stage + "peak_extra_bytes"]
            require(row[stage + "realloc_calls"] <= calls <= size, f"{stage}calls {key}")
            require(peak <= size and bool(peak) == bool(calls) == bool(size), f"{stage}size {key}")
        for counter in ("allocation_calls", "realloc_calls", "requested_bytes"):
            require(row[counter] == row["plan_" + counter] + row["proof_" + counter],
                    f"total {counter} {key}")
        build = row["plan_peak_extra_bytes"]
        require(row["plan_retained_bytes"] <= build, f"retained plan {key}")
        require(row["peak_extra_bytes"] == max(build, hot(row)), f"cold peak {key}")
        if mask == ORDINARY:
            require(build == 0 and hot(row) >= 192 * length, f"ordinary fold {key}")
        else:
            p = plans[mask]
            payload = p["materialized_columns"] * length
            require(row["proof_peak_extra_bytes"] >= 16 * (payload + p["first_slots"]),
                    f"proof smaller than columns and first scratch {key}")


def selections(path):
    """Read the selected strategies from the full time-matrix analysis."""
    choices = {}
    if path is None:
        return choices
    with path.open(encoding="utf-8") as file:
        for row in csv.DictReader(file, delimiter="\t"):
            key = row["family"], row["policy"]
            mode = row["selected"]
            valid = {f"{key[1]}{i:03}": i for i in MASKS}
            valid[ORDINARY] = ORDINARY
            require(key not in choices and mode in valid, f"invalid choice {key}")
            choices[key] = valid[mode]
    expected = {(c.split("/")[0], policy) for c in WORKLOADS for policy in ("cold", "hot")}
    require(choices.keys() == expected, "winner coverage")
    return choices


def compare(heap, plans, masks, choices):
    """Yield per-order-independent peak comparisons in fixture order."""
    yield ["shape", "w", "n", "policy", "role", "mask", "input_bytes", "peak_extra_bytes",
           "delta_vs_ordinary_bytes", "cold_minus_hot_bytes", "plan_peak_bytes", "retained_bytes",
           "proof_only_peak_bytes", *WORK]
    for case in WORKLOADS:
        key = case.split("/")[:3]
        rows = heap[case]
        for policy in ("cold", "hot"):
            peaks = {mask: hot(r) if policy == "hot" else r["peak_extra_bytes"]
                     for mask, r in rows.items()}
            selected = [(ORDINARY, ORDINARY), ("lowest", min(MASKS, key=peaks.get)),
                        ("highest", max(MASKS, key=peaks.get))]
            if choices:
                selected.append(("time winner", choices[key[0], policy]))
            selected.extend(("requested", mask) for mask in masks)
            for role, mask in selected:
                r = rows[mask]
                stats = plans[case][mask].values() if mask != ORDINARY else ["NA"] * len(WORK)
                yield [*key, policy, role, mask, r["input_bytes"], peaks[mask],
                       peaks[mask] - peaks[ORDINARY], r["peak_extra_bytes"] - hot(r),
                       r["plan_peak_extra_bytes"], r["plan_retained_bytes"],
                       r["proof_peak_extra_bytes"], *stats]


def main():
    """Validate both complete probes before emitting any comparisons."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("memory", type=Path)
    parser.add_argument("stats", type=Path)
    parser.add_argument("--masks", nargs="+", type=int, default=[])
    parser.add_argument("--winners", type=Path)
    args = parser.parse_args()
    require(all(i in MASKS for i in args.masks), "masks must be in 0..127")
    heap = read(args.memory, HEAP)
    plans = read(args.stats, WORK)
    for case in WORKLOADS:
        check_plans(case, plans[case])
        check_heap(case, heap[case], plans[case])
    choices = selections(args.winners)
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerows(compare(heap, plans, dict.fromkeys(args.masks), choices))
    print("PASS", sum(map(len, heap.values())), "heap rows,", sum(map(len, plans.values())),
          "plans,", len(WORKLOADS), "fixtures", file=sys.stderr)


if __name__ == "__main__":
    main()
