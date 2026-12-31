#!/usr/bin/env python3
"""Check whole-proof CPU and Metal timing blocks and reconstruct their tables."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import median

ROOT = Path("reports/sumcheck")
REPORT = ROOT / "037-sc31.md"
DATA = ROOT / "hybrid"
LOCAL = Path("target/bench-runs/sc31")
METHODS = ["cpu", "restart", "metal32", "metal64"]
PAIRS = [("cpu", "restart"), ("cpu", "metal32"), ("cpu", "metal64"),
         ("restart", "metal32"), ("restart", "metal64")]


def require(condition, *message):
    """Raise an error for an incomplete or inconsistent archive."""
    if not condition:
        raise ValueError(" ".join(map(str, message)))


def read(path):
    """Require one matched run and all 640 blocks, including the two CPU controls."""
    data = (path / "raw.tsv").read_bytes()
    meta = json.loads((path / "metadata.json").read_bytes())
    require(meta["name"] == "sc31" and meta["complete"], "missing complete recording")
    rev = meta["source"]["revision"]
    require(not meta["source"]["status"] and re.fullmatch(r"[a-f0-9]{40}", rev), "source")
    require(hashlib.sha256(data).hexdigest() == meta["raw_sha256"], "raw checksum")
    reader = csv.DictReader(data.decode().splitlines(), delimiter="\t")
    require(reader.fieldnames == "shape variables order repetition position method iterations ns".split(),
            "raw block schema")
    values, proofs = {}, 0
    for row in reader:
        key = (row["shape"], int(row["variables"]), row["method"], row["order"], int(row["repetition"]))
        reps, ns = int(row["iterations"]), int(row["ns"])
        require(None not in row and key not in values and reps > 0 and ns > 0, "block", key)
        order = METHODS if row["order"] == "forward" else METHODS[::-1]
        require(int(row["position"]) == 1 + order.index(row["method"]), "order", key)
        values[key] = ns / reps
        proofs += reps
    want = {(shape, n, method, direction, i)
            for shape in ("product", "cubic") for n in (8, 12, 16, 18)
            for method in METHODS for direction in ("forward", "reverse") for i in range(1, 11)}
    require(want == values.keys(), "missing or extra case")
    return rev, values, proofs


def render(values, proofs):
    """Retain both directional medians and the paired median across ten repetitions."""
    table = [
        "| Shape | n | Baseline | Path | Baseline µs | Path µs | Ratio | Forward | Reverse | Paired | Faster pairs |",
        "| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    wins, losses = 0, 0
    for shape in ("product", "cubic"):
        for n in (8, 12, 16, 18):
            def times(method, direction):
                return [values[shape, n, method, direction, i] for i in range(1, 11)]

            for base, method in PAIRS:
                a, b, directions = [], [], []
                for order in ("forward", "reverse"):
                    x, y = times(base, order), times(method, order)
                    directions.append([s / t for s, t in zip(x, y)])
                    a.extend(x)
                    b.extend(y)
                paired = [math.sqrt(x * y) for x, y in zip(*directions)]
                f, r = map(median, directions)
                m1, m2 = median(a), median(b)
                if base == "cpu" and method.startswith("metal"):
                    wins += min(f, r) > 1
                    losses += max(f, r) < 1
                table.append(f"| {shape} | {n} | {base} | {method} | {m1/1000:.4f} | {m2/1000:.4f} | "
                             f"{m1/m2:.4f}× | {f:.4f}× | {r:.4f}× | {median(paired):.4f}× | "
                             f"{sum(x>1 for x in paired)}/10 |")
    text = (f"Across {proofs:,} timed proofs in 640 blocks, the two GPU methods won in both orders "
            f"in {wins} of 16 comparisons with ordinary CPU, lost in both in {losses} and split or tied "
            f"in {16-wins-losses}. All blocks are included. Each time is the median of 20 elapsed times "
            "per proof, ten per order. Ratio divides the first median by the second. Forward and reverse "
            "give the median of each order’s individual baseline-to-candidate ratios. Paired gives the "
            "median of the ten geometric means across corresponding orders. Faster pairs counts those "
            "means above one. The two CPU controls isolate the cost of restarting on folded columns.")
    return text + "\n\n" + "\n".join(table)


def main():
    """Preview local results or audit the committed timing table."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true")
    parser.add_argument("--raw", action="store_true")
    args = parser.parse_args()
    require(args.audit or not args.raw, "--raw requires --audit")
    rev, values, proofs = read(DATA if args.audit else LOCAL)
    table = render(values, proofs)
    if not args.audit:
        print(table)
        return
    report = REPORT.read_text()
    require(rev in report and report.endswith(table + "\n"), "published comparisons")
    if args.raw:
        for name in ("metadata.json", "raw.tsv"):
            require((LOCAL/name).read_bytes() == (DATA/name).read_bytes(), "local mismatch", name)
    print("PASS SC31", rev, len(values), "blocks", proofs, "proofs")


if __name__ == "__main__":
    main()
