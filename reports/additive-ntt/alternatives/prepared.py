"""Summarize paired measurements of the opt-in prepared converter."""

import csv
from itertools import product
from statistics import median, quantiles
import sys


def read(path):
    """Check all operation, field and sample combinations in one capture."""
    run = {}
    with open(path, newline="") as src:
        reader = csv.reader(src, delimiter="\t")
        assert next(reader) == ["bits", "log_n", "operation", "method"] + [f"ns_{i+1}" for i in range(11)]
        for bits, m, op, method, *samples in reader:
            key = int(bits), int(m), op, method
            assert key not in run
            values = list(map(int, samples))
            assert len(values) == 11 and min(values) > 0
            run[key] = values
    assert run.keys() == set(product([64, 128], [12, 16], ["from_monomial", "to_monomial"],
                                    ["ordinary", "compact", "prepared"]))
    return run


def paired(a, b):
    """Compute one ratio per sample using the same round in each process."""
    return [x / y for x, y in zip(a, b, strict=True)]


def report(a, b):
    """Report times, speedup over ordinary and the architectural control."""
    first, second = read(a), read(b)
    rows = {k: v + second[k] for k, v in first.items()}
    print("bits", "log_n", "operation", "ordinary_ns", "compact_ns", "prepared_ns",
          "vs_ordinary", "q1", "q3", "pass_a", "pass_b", "vs_compact", sep="\t")
    for bits, m, op in product([64, 128], [12, 16], ["from_monomial", "to_monomial"]):
        ordinary, compact, prepared = [
            rows[bits, m, op, method] for method in ("ordinary", "compact", "prepared")
        ]
        ratios = paired(ordinary, prepared)
        q1, mid, q3 = quantiles(ratios, n=4, method="inclusive")
        stats = mid, q1, q3, median(ratios[:11]), median(ratios[11:]), median(paired(compact, prepared))
        print(bits, m, op, median(ordinary), median(compact), median(prepared),
              *(f"{v:.6f}" for v in stats), sep="\t")


if __name__ == "__main__":
    report(*sys.argv[1:])
