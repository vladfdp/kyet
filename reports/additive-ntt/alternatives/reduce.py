"""Validate two ntt_alternatives captures and summarize paired speedups."""

import csv
from itertools import product
from statistics import median, quantiles
import sys


COLUMNS = ["bits", "domain", "affine", "log_n", "count", "operation", "method"]


def matrix():
    """Enumerate every expected workload and method independent of capture order."""
    for bits, log_n, affine in product([64, 128], [12, 16, 20], [0, 1]):
        n = 1 << log_n

        def cases(domain, k, ops, methods):
            for op, method in product(ops, methods):
                yield (bits, domain, affine, log_n, k, op, method)

        fast = ["ordinary", "pairs", "packed"]
        dense = fast + (["group4", "whole"] if log_n <= 16 else [])
        yield from cases("cantor", n, ["setup"], ["boolean"])
        yield from cases("cantor", n, ["forward", "inverse"], dense)
        if log_n <= 16:
            yield from cases("cantor", n, ["batch8"], fast)
        if affine:
            for domain in ["bits", "cantor", "scaled"] if log_n <= 16 else ["bits"]:
                yield from cases(domain, n, ["setup"], ["domain", "powers", "compact"])
                yield from cases(
                    domain, n,
                    ["from_monomial", "to_monomial", "evaluate", "interpolate"],
                    ["ordinary", "taylor", "fused", "compact", "triple"],
                )
        cuts = [n // 64 + 3]
        if log_n <= 16:
            cuts.extend([n // 16, n // 2 + 1, 3 * n // 4 - 17, n - 1])
        for k in cuts:
            yield from cases("cantor", k, ["setup"], ["boundary", "contract"])
            yield from cases("cantor", k, ["dense_prefix"], ["ordinary", "boundary", "contract"])
            yield from cases("cantor", k, ["retain", "recover"], ["boundary", "contract"])
            yield from cases("cantor", k, ["short"], ["ordinary", "explicit", "virtual"])
            yield from cases("cantor", k, ["short_inverse"], ["explicit", "virtual"])


def read(path, rounds):
    """Check all sample values, workload keys, uniqueness and coverage."""
    run = {}
    with open(path, newline="") as src:
        rows = csv.reader(src, delimiter="\t")
        assert next(rows) == COLUMNS + [f"ns_{i+1}" for i in range(rounds)]
        for bits, domain, affine, m, k, op, method, *samples in rows:
            key = int(bits), domain, int(affine), int(m), int(k), op, method
            assert key not in run, key
            times = list(map(int, samples))
            assert len(times) == rounds and min(times) > 0, key
            run[key] = times
    delta = run.keys() ^ set(matrix())
    assert not delta, sorted(delta)[:10]
    return run


def ratios(base, target):
    """Compute one ratio per matched round, retaining both processes."""
    return [a / b for a, b in zip(base, target, strict=True)]


def report(a, b, rounds):
    """Print medians and quartiles for a regular and a reverse-order capture."""
    runs = [read(a, rounds), read(b, rounds)]
    combined = {k: runs[0][k] + runs[1][k] for k in matrix()}
    print(*COLUMNS, "median_ns", "base", "base_ns", "speedup", "q1", "q3",
          "pass_a", "pass_b", "peer", "peer_ns", "vs_peer", sep="\t")
    for key, times in combined.items():
        op = key[-2]
        if op == "setup":
            print(*key, median(times), *(["-"] * 10), sep="\t")
            continue
        base = {"retain": "boundary", "recover": "boundary", "short_inverse": "explicit"}.get(op, "ordinary")
        base_key = (*key[:-1], base)
        control = combined[base_key]
        q1, mid, q3 = quantiles(ratios(control, times), n=4, method="inclusive")
        passes = [median(ratios(run[base_key], run[key])) for run in runs]
        peer = {"dense_prefix": "boundary", "short": "explicit",
                "from_monomial": "fused", "to_monomial": "fused",
                "evaluate": "fused", "interpolate": "fused"}.get(op)
        comparison = ["-"] * 3
        if peer:
            match = combined[(*key[:-1], peer)]
            comparison = [peer, median(match), f"{median(ratios(match, times)):.6f}"]
        print(*key, median(times), base, median(control),
              *(f"{v:.6f}" for v in [mid, q1, q3, *passes]), *comparison, sep="\t")


if __name__ == "__main__":
    report(sys.argv[1], sys.argv[2], 1 if "--pilot" in sys.argv else 11)
