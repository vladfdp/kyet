#!/usr/bin/env python3
"""Summarize the full two-order circuit matrix from the exported times.tsv.

A win requires at least 1.05× in both orders. Losses use the reciprocal.
Each marginal effect pairs masks differing in just one bit. Each interaction
compares that effect with the other bit enabled versus disabled. Rank
interactions by the smaller departure from 1 across orders when both agree.

Select one mask per family and reuse policy, comparing the four paired
ratios across the two widths and both orders with equal log weight. Ordinary
also competes. The winners are exploratory choices for a separate holdout.

Cold proofs already include compilation. Hot reuse counts assume a single
upfront compilation and stationary costs for identical public circuits.
Separate medians may not add up to measured end-to-end times. No compile
cost is added to a cold time or ordinary preparation.
"""

import argparse
from collections import Counter
import csv
from fractions import Fraction
import io
from itertools import combinations
import math
from pathlib import Path


FAMILIES = (
    "copies", "reversed", "shared", "grid", "cancel", "powers",
    "affine", "chain", "diamonds", "distinct",
)
SIZES = ((32, 9), (128, 7))
BITS = (
    "structural sharing", "commutative order", "common factors",
    "simplification", "cost filter", "coefficient demand", "affine columns",
)
POLICIES = ("cold", "hot")
MASKS = range(1 << len(BITS))
MARGIN = Fraction(21, 20)


def logical(mask):
    """Convert between recorded IDs and independent switch bits (an involution)."""
    return mask ^ 128 if len(BITS) == 8 and mask & 16 else mask


def modes(policy):
    """Return all strategies under one compilation policy."""
    return [f"{policy}{i:03}" for i in MASKS]


def label(mode):
    """Expand a decimal mask in low-to-high bit order."""
    if mode == "ordinary":
        return "ordinary"
    mask = logical(int(mode[-3:]))
    return " + ".join(bit for i, bit in enumerate(BITS) if mask & (1 << i)) or "no switches"


def load(path):
    """Require one pair of positive medians per full-matrix cell."""
    data = {(f, w, n): {} for f in FAMILIES for w, n in SIZES}
    layouts = {}
    with path.open(encoding="utf-8") as file:
        rows = csv.reader(file, delimiter="\t")
        if next(rows) != ["case", "a_ns", "b_ns", "ratio_a", "ratio_b"]:
            raise ValueError("unexpected times.tsv header")
        for case, a, b, _, _ in rows:
            family, width, n, gates, live, degree, depth, fan, mode = case.split("/")
            key = family, int(width), int(n)
            layout = gates, live, degree, depth, fan
            pair = Fraction(a), Fraction(b)
            if (layouts.setdefault(key, layout) != layout or key not in data
                    or mode in data[key] or min(pair) <= 0):
                raise ValueError(f"inconsistent matrix cell {case}")
            data[key][mode] = pair
    expected = {"ordinary", *modes("cold"), *modes("hot"), *modes("compile")}
    for key, times in data.items():
        if times.keys() != expected:
            raise ValueError(f"incomplete matrix at {key}, differences {times.keys() ^ expected}")
    return data


def geometric(values):
    """Return the geometric mean of positive paired ratios."""
    logs = [math.log(x) for x in values]
    return math.exp(math.fsum(logs) / len(logs))


def classify(a, b):
    """Keep direction reversals separate from small changes and ties."""
    if min(a, b) >= MARGIN:
        return "win"
    if max(a, b) <= 1 / MARGIN:
        return "loss"
    if min(a, b) < 1 < max(a, b):
        return "split"
    return "other"


def summary(pairs):
    """Count paired outcomes and give each background mask equal weight."""
    counts = Counter(classify(*pair) for pair in pairs)
    means = [geometric(col) for col in zip(*pairs)]
    return [len(pairs), counts["win"], counts["loss"], counts["split"], counts["other"],
            *means, geometric(means)]


def ratios(times, baseline, candidate):
    """Compare two modes only within matching sizes and traversal orders."""
    return tuple(a / b for a, b in zip(times[baseline], times[candidate]))


def effects(times, policy):
    """Compare all matched backgrounds per bit and per pair of bits."""
    keys = [f"{policy}{logical(m):03}" for m in MASKS]
    single = []
    joint = []
    for i, name in enumerate(BITS):
        bit = 1 << i
        pairs = [ratios(times, keys[m], keys[m | bit]) for m in MASKS if not m & bit]
        single.append([name, *summary(pairs)])
    for i, j in combinations(range(len(BITS)), 2):
        x, y = 1 << i, 1 << j
        pairs = []
        for m in MASKS:
            if m & (x | y):
                continue
            # t10 t01 / (t00 t11) > 1 means the combined speedup
            # exceeds the product of the two isolated speedups.
            off = ratios(times, keys[m], keys[m | x])
            on = ratios(times, keys[m | y], keys[m | y | x])
            pairs.append(tuple(a / b for a, b in zip(on, off)))
        stats = summary(pairs)
        a, b = stats[-3:-1]
        strength = max(1.0, min(a, b), 1 / max(a, b))
        joint.append([strength, BITS[i], BITS[j], *stats])
    joint.sort(key=lambda row: -row[0])
    return single, [[i, *row] for i, row in enumerate(joint, start=1)]


def winner(strata, policy):
    """Maximize the product of four exact speedups before taking the fourth root."""
    # Ties prefer ordinary, then fewer enabled switches and lower mask ID.
    candidates = ["ordinary", *sorted(modes(policy), key=lambda m: logical(int(m[-3:])).bit_count())]
    scores = {
        mode: math.prod(r for t in strata for r in ratios(t, "ordinary", mode))
        for mode in candidates
    }
    selected = max(candidates, key=scores.get)
    paired = [ratios(t, "ordinary", selected) for t in strata]
    zero = [ratios(t, policy + "000", selected) for t in strata]
    return selected, [*summary(paired), min(min(p) for p in paired), *summary(zero)[-3:]]


def breakdown(times, policy, selected, all_masks):
    """Compare the selected strategy with both controls by width and order."""
    zero = policy + "000"
    candidates = ["ordinary", *modes(policy)] if all_masks else [selected]
    for mode in candidates:
        for i, order in enumerate(("A", "B")):
            ordinary, base, candidate = [times[k][i] for k in ("ordinary", zero, mode)]
            compile_ns = reuse = "NA"
            if mode != "ordinary":
                compile_ns = times["compile" + mode[-3:]][i]
                if policy == "hot" and candidate < ordinary:
                    # Smallest k for which compile + k * hot < k * ordinary.
                    reuse = compile_ns // (ordinary - candidate) + 1
            yield [order, mode, label(mode), int(mode == selected), ordinary, base, candidate,
                   ordinary / candidate, base / candidate, compile_ns, reuse]


def tsv(rows):
    """Render the table with six decimals only at the final display step."""
    out = io.StringIO()
    writer = csv.writer(out, delimiter="\t", lineterminator="\n")
    for row in rows:
        writer.writerow([f"{float(x):.6f}" if isinstance(x, (Fraction, float)) else x for x in row])
    return out.getvalue().encode()


def render(data, all_masks=False):
    """Generate complete effect tables and per-family winner comparisons."""
    prefix = ["family", "width", "variables", "policy"]
    stats = ["pairs", "wins", "losses", "split", "other", "gm_a", "gm_b", "gm_both"]
    single = [[*prefix, "switch", *stats]]
    joint = [[*prefix, "rank", "strength", "first", "second", "pairs", "reinforce",
              "oppose", "split", "other", "gm_a", "gm_b", "gm_both"]]
    winners = [["family", "policy", "selected", "switches", "sizes", "wins", "losses", "split",
                "other", "vs_ordinary_a", "vs_ordinary_b", "vs_ordinary_gm", "worst_vs_ordinary",
                "vs_zero_a", "vs_zero_b", "vs_zero_gm"]]
    details = [[*prefix, "order", "mode", "switches", "selected", "ordinary_ns", "zero_ns",
                "candidate_ns", "vs_ordinary", "vs_zero", "compile_ns", "hot_min_uses_to_beat_ordinary"]]
    for family in FAMILIES:
        strata = [data[family, w, n] for w, n in SIZES]
        for policy in POLICIES:
            selected, metrics = winner(strata, policy)
            winners.append([family, policy, selected, label(selected), *metrics])
            for (w, n), times in zip(SIZES, strata):
                key = family, w, n, policy
                marginal, interactions = effects(times, policy)
                single.extend([*key, *row] for row in marginal)
                joint.extend([*key, *row] for row in interactions)
                details.extend([*key, *row] for row in breakdown(times, policy, selected, all_masks))
    return {"effects.tsv": tsv(single), "interactions.tsv": tsv(joint),
            "winners.tsv": tsv(winners), "breakdown.tsv": tsv(details)}


def main():
    """Write new TSVs or check existing artifacts byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    global BITS, MASKS
    parser.add_argument("--independent", action="store_true", help="use the 256-mask policies suite")
    parser.add_argument("times", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("--all-masks", action="store_true", help="include every mode in breakdown.tsv")
    args = parser.parse_args()
    if args.independent:
        BITS = (*BITS[:4], "regrouping filter", *BITS[5:], "affine filter")
        MASKS = range(256)
    outputs = render(load(args.times), args.all_masks)
    if not args.audit:
        args.out.mkdir(parents=True, exist_ok=True)
    for name, result in outputs.items():
        path = args.out / name
        if args.audit:
            if path.read_bytes() != result:
                raise ValueError(f"stale table {path}")
        else:
            with path.open("xb") as file:
                file.write(result)
        print("PASS", name, len(result.splitlines()) - 1, "rows")
    print("Hot amortization assumes one compilation and stable reuse. Cold proofs include compilation.")


if __name__ == "__main__":
    main()
