#!/usr/bin/env python3
"""Report Criterion medians with severe Tukey outliers removed."""

import argparse
import csv
import re
import statistics
import sys
from pathlib import Path

from run_data import DEFAULT_ROOT, check_case_set, iteration_times, read_run


def select_samples(run, pattern):
    """Return cases whose full IDs match the filter, rejecting an empty selection."""
    samples = {
        benchmark_id: sample
        for benchmark_id, sample in run["samples"].items()
        if pattern.search(benchmark_id)
    }
    if not samples:
        raise ValueError(f"no samples for {run['name']} matched {pattern.pattern!r}")
    return samples


def check_compatibility(current_run, baseline_run, current, baseline):
    """Check run settings globally and sampling details only for the selected cases."""
    settings = current_run["settings"]
    previous = baseline_run["settings"]
    differences = sorted(
        key for key in settings.keys() | previous.keys() if settings.get(key) != previous.get(key)
    )
    if differences:
        raise ValueError(f"incompatible runs (different {', '.join(differences)})")
    check_case_set(current.keys(), baseline.keys())
    for benchmark_id, sample in current.items():
        other = baseline[benchmark_id]
        for key in ("throughput", "sampling_mode"):
            if sample[key] != other[key]:
                raise ValueError(f"{benchmark_id}: incompatible {key}")
        if len(sample["times"]) != len(other["times"]):
            raise ValueError(f"{benchmark_id}: incompatible sample counts")


def summarize(samples):
    """Return raw and filtered medians, sample counts, and throughput for each case."""
    results = {}
    for benchmark_id, sample in samples.items():
        try:
            times = iteration_times(sample)
        except ValueError as error:
            raise ValueError(f"{benchmark_id}: {error}") from error
        q1, _, q3 = statistics.quantiles(times, n=4, method="inclusive")
        # Keep mild outliers. Only samples beyond the outer Tukey fences are excluded.
        fence = 3 * (q3 - q1)
        kept = [t for t in times if q1 - fence <= t <= q3 + fence]
        results[benchmark_id] = (
            statistics.median(times), statistics.median(kept), len(kept), len(times),
            sample["throughput"],
        )
    return results


def write_report(current, baseline):
    """Write TSV rows using filtered medians for unit costs and percentage changes."""
    report = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    columns = ["benchmark", "raw_ns", "filtered_ns", "kept", "total", "ns_per_unit", "unit"]
    if baseline:
        columns += ["baseline_filtered_ns", "baseline_kept", "baseline_total", "change_pct"]
    report.writerow(columns)
    for benchmark_id, (raw, center, kept, total, throughput) in sorted(current.items()):
        row = [benchmark_id, f"{raw:.4f}", f"{center:.4f}", kept, total, "", ""]
        if throughput:
            (unit, count), = throughput.items()
            row[-2:] = [f"{center / count:.4f}", unit.lower()]
        if baseline:
            _, previous, previous_kept, previous_total, _ = baseline[benchmark_id]
            row += [
                f"{previous:.4f}", previous_kept, previous_total,
                f"{100 * (center / previous - 1):+.2f}",
            ]
        report.writerow(row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT, help="directory for recorded runs")
    parser.add_argument("--run", required=True, help="recorded run name")
    parser.add_argument("--against", help="recorded baseline to compare")
    parser.add_argument("--filter", default=".", help="regular expression on benchmark IDs")
    args = parser.parse_args()
    try:
        pattern = re.compile(args.filter)
        run = read_run(args.root, args.run)
        current = select_samples(run, pattern)
        baseline = {}
        if args.against:
            baseline_run = read_run(args.root, args.against)
            baseline = select_samples(baseline_run, pattern)
            check_compatibility(run, baseline_run, current, baseline)
            if any(key.startswith("sumcheck/") for key in current):
                left = baseline_run.get("source", {})
                right = run.get("source", {})
                before = left.get("sumcheck", "reference")
                after = right.get("sumcheck", "reference")
                if before != after:
                    print(f"Sumcheck modes: {before} -> {after}", file=sys.stderr)
                    if left.get("revision") != right.get("revision"):
                        print("Warning: both revision and sumcheck mode changed", file=sys.stderr)
        write_report(summarize(current), summarize(baseline))
    except (OSError, ValueError, re.error, KeyError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
