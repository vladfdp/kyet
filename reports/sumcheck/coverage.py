#!/usr/bin/env python3
"""Check the large-circuit matrix independently of the recorder and executable."""

import argparse
from fractions import Fraction
import hashlib
import json
from pathlib import Path
import re


# Frozen SC49 fixture order. Each label includes work width, variables,
# allocated and reachable gate counts, degree bound, depth and maximum reads.
WORKLOADS = (
    "copies/32/9/471/471/3/66/64",
    "reversed/32/9/471/471/3/66/64",
    "shared/32/9/282/282/3/66/64",
    "grid/32/9/398/389/3/126/25",
    "cancel/32/9/223/223/2/58/6",
    "powers/32/9/246/246/16/36/4",
    "affine/32/9/535/535/2/65/9",
    "chain/32/9/223/223/2/130/4",
    "diamonds/32/9/250/250/3/98/4",
    "distinct/32/9/311/300/3/34/32",
    "copies/128/7/1815/1815/3/258/256",
    "reversed/128/7/1815/1815/3/258/256",
    "shared/128/7/1050/1050/3/258/256",
    "grid/128/7/1559/1559/3/513/64",
    "cancel/128/7/823/823/2/226/18",
    "powers/128/7/918/918/16/132/12",
    "affine/128/7/2071/2071/2/257/32",
    "chain/128/7/823/823/2/514/16",
    "diamonds/128/7/922/922/3/386/12",
    "distinct/128/7/1175/1169/3/130/64",
)
FROZEN = {
    "copies": ("cold079", "hot095"),
    "reversed": ("cold079", "hot095"),
    "shared": ("cold206", "hot207"),
    "grid": ("cold071", "hot198"),
    "cancel": ("cold047", "hot060"),
    "powers": ("cold108", "hot124"),
    "affine": ("cold076", "hot221"),
    "chain": ("cold208", "hot222"),
    "diamonds": ("cold111", "hot111"),
    "distinct": ("cold066", "hot211"),
}
MODES = {
    "holdout": [],
    "baseline": ["ordinary", "reference"],
    "rewrite": ["ordinary"] + [f"cold{i:03}" for i in range(32)],
    "demand": ["ordinary", "cold000", "cold032", "cold008", "cold040", "cold031", "cold063"],
    "forms": ["ordinary", "cold000", "cold064", "cold080", "cold031", "cold095", "cold063", "cold127"],
    "policies": ["ordinary"] + [
        f"{mode}{i:03}" for mode in ("cold","hot","compile") for i in range(256)
    ],
    "full": ["ordinary"] + [
        f"{mode}{i:03}" for mode in ("cold", "hot", "compile") for i in range(128)
    ],
}
ROOT = Path("reports/sumcheck/runs/circuits")


def require(ok, message):
    """Report a discrepancy even when the interpreter disables assertions."""
    if not ok:
        raise ValueError(message)


def expected(suite):
    """Enumerate all cases in forward order without consulting run metadata."""
    if suite == "holdout":
        labels = []
        for work in (*WORKLOADS[10:], *WORKLOADS[:10]):
            family, width, _, rest = work.split("/", 3)
            n = 12 if width == "128" else 16
            for mode in ["ordinary", *FROZEN[family]]:
                labels.append(f"{family}/{width}/{n}/{rest}/{mode}")
        return labels
    return [f"{work}/{mode}" for work in WORKLOADS for mode in MODES[suite]]


def medians(path, cases, digest):
    """Take the fourth of seven exact elapsed-time/iteration-count fractions."""
    require(hashlib.sha256(path.read_bytes()).hexdigest() == digest, f"hash mismatch {path}")
    values = {}
    with path.open(encoding="utf-8") as raw:
        for case in cases:
            samples = []
            for block in range(7):
                fields = raw.readline().rstrip("\n").split("\t")
                require(len(fields) == 4 and fields[:2] == [case, str(block)],
                        f"missing or out-of-order block {block} of {case} in {path}")
                count, elapsed = map(int, fields[2:])
                require(count > 0 and elapsed >= 1_000_000, f"invalid block {block} of {case}")
                samples.append(Fraction(elapsed, count))
            values[case] = sorted(samples)[3]
        require(not raw.read(), f"extra rows in {path}")
    return values


def audit(folder, suite):
    """Verify every archived median and ratio, returning exact per-order medians."""
    meta = json.loads((folder / "run.json").read_text(encoding="utf-8"))
    require(meta["name"] == folder.name and meta["suite"] == suite, "wrong run or suite")
    require(meta["seed"] == ("7a216435ccc1e98b" if suite == "holdout" else "323d4cb1290009ae"), "unexpected input seed")
    cases = expected(suite)
    require(meta["cases"] == cases and len(set(cases)) == len(cases), "wrong case list")
    require(set(meta["orders"]) == {"a", "b"}, "expected exactly two orders")
    a = medians(folder / "a.tsv", cases, meta["orders"]["a"]["sha256"])
    b = medians(folder / "b.tsv", reversed(cases), meta["orders"]["b"]["sha256"])
    with (folder / "times.tsv").open(encoding="utf-8") as table:
        require(table.readline() == "case\ta_ns\tb_ns\tratio_a\tratio_b\n", "wrong table header")
        for case in cases:
            work, mode = case.rsplit("/", 1)
            row = [case, f"{float(a[case]):.6f}", f"{float(b[case]):.6f}"]
            for order in (a, b):
                if mode.startswith("compile"):
                    row.append("NA")
                    continue
                numerator = order[f"{work}/ordinary"]
                denominator = order[case]
                ratio = numerator / denominator
                # Check the exact ratio against six-place rounding. The recorder
                # divides binary64 medians, which can resolve a decimal tie either way.
                display = f"{float(numerator) / float(denominator):.6f}"
                tolerance = Fraction(1, 2_000_000) + ratio / 2**50
                require(abs(Fraction(display) - ratio) <= tolerance, f"ratio rounding {case}")
                row.append(display)
            require(table.readline() == "\t".join(row) + "\n", f"wrong summary row {case}")
        require(not table.read(), "extra summary rows")
    return a, b


def main():
    """Check a named archive against an explicitly selected suite."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("--suite", choices=MODES, required=True)
    args = parser.parse_args()
    require(re.fullmatch(r"sc[0-9]+-[a-z0-9-]+", args.name), "invalid run name")
    a, b = audit(ROOT / args.name, args.suite)
    print("PASS", args.name, args.suite, len(a), "cases", 7 * (len(a) + len(b)), "blocks")


if __name__ == "__main__":
    main()
