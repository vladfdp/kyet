"""Summarize mirrored pairs and check the shape of the parallel PMULL sweep."""
import csv
import itertools
from collections import defaultdict
from statistics import median, quantiles
import sys


def main():
    """Write all candidate medians and paired ratios to stdout."""
    fn, n = sys.argv[1:]
    rounds = int(n)
    assert rounds >= 2
    groups = defaultdict(dict)
    with open(fn, newline="", encoding="utf-8") as file:
        for record in csv.DictReader(file, delimiter="\t"):
            row = {k: int(v) for k, v in record.items()}
            key = tuple(row[k] for k in ("bits", "workers", "method", "ranges", "grain"))
            coord = row["reverse"], row["round"]
            assert row["candidate_first"] == (coord[0] ^ (coord[1] & 1))
            assert coord not in groups[key]
            assert min(row["baseline_ns"], row["candidate_ns"]) > 0
            groups[key][coord] = row["baseline_ns"], row["candidate_ns"]
    expected = {
        (bits, w, method, ranges, grain)
        for (bits, method), w, ranges, grain in itertools.product(
            [(64, 0), (128, 4), (128, 5)], [4, 8], [16, 64, 256], [512, 1024]
        )
    }
    assert set(groups) == expected
    coords = set(itertools.product([0, 1], range(rounds)))
    print("bits\tworkers\tmethod\tranges\tgrain\tpairs\tbaseline_ms\tcandidate_ms\tq1\tratio\tq3")
    for key, pairs in sorted(groups.items()):
        assert set(pairs) == coords
        base, cand = zip(*pairs.values())
        ratios = [a / b for a, b in pairs.values()]
        q1, ratio, q3 = quantiles(ratios, method="inclusive")
        print(
            *key, len(pairs),
            f"{median(base) / 1e6:.5f}", f"{median(cand) / 1e6:.5f}",
            f"{q1:.5f}", f"{ratio:.5f}", f"{q3:.5f}", sep="\t",
        )


if __name__ == "__main__":
    main()
