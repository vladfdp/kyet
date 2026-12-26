"""Audit the order and allocation controls for sustained, balanced measurements."""
from collections import Counter
import itertools
import json
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path("benches").resolve()))
from metal_summary import read_samples


def verify(root, revision, prefix, arms, square, peaks, isolated=False):
    """Check all launched processes and return timings for the balanced accepted set."""
    name = prefix.split("/")[0]
    series = "isolated" if isolated else name
    attempts = json.loads((root / f"m1-{series}.json").read_text())
    positions, neighbors = Counter(), Counter()
    results = []
    n = len(arms)
    assert len(square) == len(peaks) == n
    repeats = 2 if n % 2 else 1
    for item in attempts:
        assert item["revision"] == revision
        mode, slot, attempt = item["prefix"].split("-")
        slot, attempt = int(slot), int(attempt)
        assert mode == series and slot == 1 + len(results) and 1 <= attempt <= 20
        rotation = (slot - 1) // repeats
        order = [arms[(rotation + i) % n] for i in square]
        reverse = repeats == 2 and slot % 2 == 0
        if reverse:
            order.reverse()
        assert f"--rotation={rotation}" in item["args"] and ("--reverse" in item["args"]) == reverse
        assert item["load"]
        quiet = all(t[3] == 0 and t[5] <= 10 for t in item["load"])
        external = statistics.median(t[1] - t[2] for t in item["load"])
        assert item["accepted"] == (quiet and (not isolated or external < 100))
        assert "--" + name in item["args"]
        assert f"{name}\trotation={rotation}\torder={','.join(order)}" in item["stderr"]
        logs = [x.split("\t") for x in item["stderr"] if x.startswith("warmup")]
        assert [x[1] for x in logs] == [prefix + arm for arm in order]
        assert all(int(x[3].removeprefix("measured_ns=")) >= 200_000_000 for x in logs)
        actual, calls = read_samples(root / item["samples"])
        assert list(calls) == [prefix + arm for arm in order]
        for arm, peak in zip(arms, peaks):
            key = prefix + arm
            assert actual[key] == peak and set(calls[key]) == set(range(16))
        if item["accepted"]:
            assert item["samples"] == f"{series}-{slot}.tsv"
            results.append(calls)
            positions.update(enumerate(order))
            neighbors.update(zip(order, order[1:]))
    assert len(results) == n * repeats
    assert all(positions[p] == repeats for p in itertools.product(range(n), arms))
    assert all(neighbors[p] == repeats for p in itertools.permutations(arms, 2))
    print(len(attempts), "attempts,", len(results), "accepted,",
          len(results) * n * 15, "measured calls", file=sys.stderr)
    return results


def compare(runs, prefix, arms, pairs):
    """Compute each treatment median per process, then take medians of local ratios."""
    median = statistics.median

    def times(arm, metric=0):
        return [median(v[metric] for i, v in run[prefix + arm].items() if i) / 1000
                for run in runs]

    costs = {arm: times(arm) for arm in arms}
    if "panels" in costs:
        costs["faster"] = list(map(min, costs["cpu"], costs["panels"]))
    print("control\tnew\tcontrol_us\tnew_us\tgpu_us\tmin_ratio\tmedian_ratio\tmax_ratio\twins\tabove_10\t"
          + "\t".join(f"ratio{i+1}" for i in range(len(runs))))
    for base, methods in pairs:
        for method in methods:
            a, b = costs[base], costs[method]
            q = [x / y for x, y in zip(a, b)]
            row = [base, method, median(a), median(b), median(times(method, 1)),
                   min(q), median(q), max(q), sum(x > 1 for x in q), sum(x > 10 for x in q), *q]
            print("\t".join(f"{x:.6f}" if isinstance(x, float) else str(x) for x in row))
