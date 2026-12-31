#!/usr/bin/env python3
"""Check SC55 sensitivity using only its verified 256-mask times.tsv.

Run from the workspace root with TIMES --out DIR. Add --winners FILE to
check agreement with the published analysis5 selections and --audit to
verify existing outputs. Verify raw data separately with coverage.py.
No selection is written back. No held-out observation is consulted.

spreads.tsv compares A to B for every mode, and the 88 inert pairs per
fixture separately in each order. Spread is larger / smaller, p95 uses
nearest rank and counts use strict inequalities. Rows with width "all" pool both sizes.
Ordinary supplies only one pair per fixture.
inert.tsv compares each redundant mask to its historical equivalent.
A win or loss requires a factor of at least 1.05 in the same direction
in both orders. Split means a strict direction reversal. Some of these
pairs share a member. These counts describe variability, not error rates.

stability.tsv keeps the published geometric-mean choice for each family and
proof policy. Speedup is ordinary / candidate at matching width and order.
All choices include ordinary, use one mode across both sizes, and compare
exact products before taking roots for display. Recompute ratios from the
six-decimal medians in times.tsv.

The simple alternative minimizes enabled API switches within a factor of
1.05 of the best mean. The robust alternative minimizes the worst paired
slowdown, maximizing the smallest speedup across all four observations.
Both break ties by better geometric mean, then the original rule (ordinary,
fewer switches, lower recorded ID). Worst is the smallest speedup. Wins count
widths clearing 1.05 in both orders. A-only and B-only choices use the
same mean rule on two sizes and replay on the opposite traversal. Active
comparisons ignore cost filters disabled by other options. They do not
attempt to detect additional graph-specific ties. Counts within 1.05 include
ordinary if it qualifies. These are exploratory checks on training data.
"""

import argparse
from collections import Counter
import csv
from math import prod
from pathlib import Path
from statistics import median

from analysis5 import FAMILIES, MARGIN, POLICIES, SIZES, classify, geometric, tsv
from coverage import expected, require
from impact256 import MASKS, ORDINARY, identities, winners
from policies import MODES, load


def read(path):
    """Require the full frozen policy matrix in recorded case order."""
    with path.open(encoding="utf-8") as file:
        data = load(file)
        file.seek(0)
        rows = csv.DictReader(file, delimiter="\t")
        require([r["case"] for r in rows] == expected("policies"), "wrong SC55 case IDs or order")
    return data


def switches(mask):
    """Decode recorded masks into the eight independent API switches."""
    return mask ^ 128 if mask & 16 else mask


def active(mask):
    """Clear filters disabled by the other switches, preserving ordinary."""
    if mask == ORDINARY:
        return mask
    bits = switches(mask)
    if not bits & (4 | 8):
        bits &= ~16
    if not bits & 64:
        bits &= ~128
    return bits


def spread_row(prefix, pairs):
    """Summarize unsigned multiplicative spreads with exact threshold decisions."""
    rows = sorted((max(a, b) / min(a, b), key) for key, (a, b) in pairs)
    values = [ratio for ratio, _ in rows]
    n = len(rows)
    counts = [sum(100 * r > percent for r in values) for percent in (105, 115, 150)]
    return [*prefix, n, median(values), values[(95 * n - 1) // 100], *counts, *rows[-1]]


def variability(data):
    """Check order spreads and duplicate policies within each width and pooled."""
    pairs = identities()
    require(all(active(m) == active(ref) for m, ref in pairs.items()), "invalid inert pairs")
    require(len({active(m) for m in MASKS}) == 168, "wrong active policy count")
    spreads = [["width", "variables", "policy", "comparison", "pairs", "median", "p95",
                "over_1.05", "over_1.15", "over_1.50", "max", "max_case"]]
    inert = [["width", "variables", "policy", "pairs", "redundant_wins", "redundant_losses",
              "split", "other"]]
    for width, n in (*SIZES, ("all", "all")):
        fixtures = [(f"{f}/{w}/{k}", data[f, w, k])
                    for w, k in SIZES if width in (w, "all") for f in FAMILIES]
        for policy in (ORDINARY, *MODES):
            prefix = [width, n, policy]
            modes = [ORDINARY] if policy == ORDINARY else [f"{policy}{m:03}" for m in MASKS]
            orders = ((f"{work}/{mode}", t[mode]) for work, t in fixtures for mode in modes)
            spreads.append(spread_row([*prefix, "A_B"], orders))
            if policy == ORDINARY:
                continue
            # Use precisely the pairs checked by the separate work and heap probes.
            observations = [
                (f"{work}/{policy}{m:03}+{policy}{ref:03}", t[f"{policy}{m:03}"],
                 t[f"{policy}{ref:03}"])
                for work, t in fixtures for m, ref in pairs.items()
            ]
            for i, order in enumerate(("A", "B")):
                values = ((key, (x[i], y[i])) for key, x, y in observations)
                spreads.append(spread_row([*prefix, f"inert_{order}"], values))
            counts = Counter(classify(y[0] / x[0], y[1] / x[1]) for _, x, y in observations)
            inert.append([*prefix, len(observations),
                          *(counts[k] for k in ("win", "loss", "split", "other"))])
    return {"spreads.tsv": tsv(spreads), "inert.tsv": tsv(inert)}


def choices(strata, policy):
    """Rank one family using both sizes. All scores are relative to ordinary."""
    masks = [ORDINARY, *sorted(MASKS, key=lambda m: switches(m).bit_count())]

    def mode(m):
        """Return the benchmark ID for a mask under the current policy."""
        return ORDINARY if m == ORDINARY else f"{policy}{m:03}"

    def count(m):
        """Count enabled options, including filters that happen to be inactive."""
        return 0 if m == ORDINARY else switches(m).bit_count()

    ratios = {m: tuple(x / y for t in strata for x, y in zip(t[ORDINARY], t[mode(m)]))
              for m in masks}
    scores = {m: prod(v) for m, v in ratios.items()}
    # max keeps the first mask on ties. The stable initial sort matches analysis5.
    chosen = max(masks, key=scores.get)
    close = [m for m in masks if scores[m] * MARGIN**4 >= scores[chosen]]
    simple = max(close, key=lambda m: (-count(m), scores[m]))
    robust = max(masks, key=lambda m: (min(ratios[m]), scores[m]))
    a, b = [max(masks, key=lambda m: prod(ratios[m][i::2])) for i in (0, 1)]
    row = []
    for m in (chosen, simple, robust):
        v = ratios[m]
        wins = sum(min(v[j:j + 2]) >= MARGIN for j in (0, 2))
        row.extend([mode(m), count(m), geometric(v), min(v), wins])
    row.extend([len(close), len({active(m) for m in close}), mode(a), mode(b),
                int(a == b), int(active(a) == active(b)), int(a == b == chosen),
                geometric(ratios[a][1::2]), geometric(ratios[b][::2])])
    return chosen, row


def stability(data, frozen):
    """Compare descriptive alternatives without changing the published choices."""
    rows = [["family", "policy",
             *(f"{role}_{field}" for role in ("selected", "simple", "robust")
               for field in ("mode", "switches", "gm", "worst", "wins")),
             "near_choices", "near_active", "a_only", "b_only", "same_id", "same_active",
             "same_as_selected", "a_choice_on_b_gm", "b_choice_on_a_gm"]]
    for family in FAMILIES:
        strata = [data[family, w, n] for w, n in SIZES]
        for policy in POLICIES:
            chosen, row = choices(strata, policy)
            if frozen is not None:
                require(frozen[family, policy] == chosen, f"selection mismatch {family}/{policy}")
            rows.append([family, policy, *row])
    return tsv(rows)


def main():
    """Publish new sensitivity tables or verify existing files byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("times", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--winners", type=Path, help="check the original SC55 choices")
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    data = read(args.times)
    frozen = winners(args.winners) if args.winners else None
    outputs = variability(data)
    outputs["stability.tsv"] = stability(data, frozen)
    if not args.audit:
        args.out.mkdir(parents=True, exist_ok=True)
        for name in outputs:
            require(not (args.out / name).exists(), f"existing output {name}")
    for name, result in outputs.items():
        path = args.out / name
        if args.audit:
            require(path.read_bytes() == result, f"stale table {path}")
        else:
            with path.open("xb") as file:
                file.write(result)
        print("PASS", name, len(result.splitlines()) - 1, "rows")


if __name__ == "__main__":
    main()
