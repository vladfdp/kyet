"""Verify small-field benchmark runs and combine matched pass ratios."""

import csv
from collections import defaultdict
from statistics import median, quantiles
import sys


def read(path):
    """Read one complete sample table, validating its per-method medians."""
    groups = defaultdict(dict)
    with open(path) as source:
        for row in csv.DictReader(source, delimiter="\t"):
            key = row["op"], int(row["bits"]), int(row["log_n"]), int(row["width"])
            method = row["method"]
            assert method not in groups[key], (key, method)
            samples = [int(row[f"ns_{i}"]) for i in range(1, 12)]
            assert median(samples) == int(row["median_ns"])
            groups[key][method] = (samples, float(row["speedup"]))
    assert groups
    for (op, bits, m, width), group in groups.items():
        if op == "setup":
            continue
        assert {"forward", "inverse"} <= {
            direction for direction, d, n, w in groups if (d, n, w) == (bits, m, width)
        }
        control = "Native" if "Native" in group else "Ordinary"
        if control == "Native":
            expected = {"Native", "LogPublic", "BytePublic"}
            if "Shuffle" in group:
                expected.add("Shuffle")
                if width % 16:
                    expected.update(["HybridPublic", "Padded"])
        else:
            expected = {"Ordinary", "Prepared", "PrepareAndRun"}
        assert set(group) == expected
        for times, speedup in group.values():
            base = group[control][0]
            ratios = [a * 1_000_000 // b for a, b in zip(base, times, strict=True)]
            assert median(ratios) / 1e6 == speedup
    return groups


def combine(paths):
    """Combine the same cases across files, preserving matched sample order."""
    runs = [read(path) for path in paths]
    assert len(runs) >= 2
    assert all(run.keys() == runs[0].keys() for run in runs)
    for key in sorted(runs[0]):
        methods = runs[0][key].keys()
        assert all(run[key].keys() == methods for run in runs)
        yield key, {name: [ns for run in runs for ns in run[key][name][0]] for name in methods}


def report(paths):
    """Emit median raw times, matched ratios, quartiles and a scalar lookup comparison."""
    print("op\tbits\tlog_n\twidth\tmethod\tmedian_ns\tcontrol_ns\tspeedup\tq1\tq3\tlookup\tlookup_ns\tvs_lookup")
    for key, group in combine(paths):
        control = "Native" if "Native" in group else "Ordinary"
        for name, times in group.items():
            if key[0] == "setup":
                print(*key, name, median(times), *(["-"] * 7), sep="\t")
                continue
            base = group[control]
            speed = [a / b for a, b in zip(base, times, strict=True)]
            q1, mid, q3 = quantiles(speed, n=4, method="inclusive")
            lookup = ["-"] * 3
            if control == "Native":
                other = min(["LogPublic", "BytePublic"], key=lambda k: median(group[k]))
                versus = [a / b for a, b in zip(group[other], times, strict=True)]
                lookup = [other, median(group[other]), f"{median(versus):.4f}"]
            print(*key, name, median(times), median(base), f"{mid:.4f}",
                  f"{q1:.4f}", f"{q3:.4f}", *lookup, sep="\t")


if __name__ == "__main__":
    report(sys.argv[1:])
