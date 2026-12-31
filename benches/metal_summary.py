#!/usr/bin/env python3
"""Pool matching Metal matrix TSVs and report medians, omitting warm-up samples."""

import argparse
import csv
import math
import statistics
import sys
from pathlib import Path

from run_data import check_case_set

COLUMNS = ["case", "wall_ns", "gpu_ns", "peak_bytes", "sample"]


def read_samples(path):
    """Validate a matrix run and return per-case peaks and numbered samples."""
    peaks = {}
    samples = {}
    with path.open(newline="") as stream:
        reader = csv.reader(stream, delimiter="\t", strict=True)
        if next(reader, None) != COLUMNS:
            raise ValueError(f"{path}: expected columns {', '.join(COLUMNS)}")
        for row in reader:
            try:
                case, wall, gpu, peak, index = row
                wall, gpu, peak, index = float(wall), float(gpu), int(peak), int(index)
                if not case or case.strip() != case:
                    raise ValueError("invalid case ID")
                if not math.isfinite(wall) or wall <= 0 or not math.isfinite(gpu) or gpu < 0:
                    raise ValueError(f"{case}: invalid timing")
                if peak < 0 or peak != peaks.setdefault(case, peak):
                    raise ValueError(f"{case}: invalid or inconsistent peak bytes")
                trials = samples.setdefault(case, {})
                if index < 0 or index in trials:
                    raise ValueError(f"{case}: invalid or duplicate sample {index}")
                trials[index] = (wall, gpu)
            except ValueError as error:
                raise ValueError(f"{path}:{reader.line_num}: {error}") from error

    if not samples:
        raise ValueError(f"{path}: empty matrix")
    for case, trials in samples.items():
        # Cold setup happens once. All other cases include sample zero and
        # at least one measured iteration, even during a short run.
        if case.startswith("setup/"):
            if set(trials) != {1}:
                raise ValueError(f"{path}: {case}: expected only sample 1")
        elif len(trials) < 2 or set(trials) != set(range(len(trials))):
            raise ValueError(f"{path}: {case}: expected consecutive samples from zero")
    return peaks, samples


def pool(paths):
    """Combine measured trials only when IDs, sample indices and peaks agree."""
    peaks, first = read_samples(paths[0])
    runs = [first]
    for path in paths[1:]:
        other_peaks, run = read_samples(path)
        check_case_set(run.keys(), first.keys())
        for case in first:
            if run[case].keys() != first[case].keys():
                raise ValueError(f"{path}: {case}: incompatible sample counts")
            if peaks[case] != other_peaks[case]:
                raise ValueError(f"{path}: {case}: incompatible peak bytes")
        runs.append(run)

    for case in sorted(first):
        trials = [values for run in runs for i, values in run[case].items() if i != 0]
        yield case, peaks[case], trials


def summarize(case, peak, trials):
    """Use report.py's inclusive outer Tukey fences on pooled elapsed times.

    GPU medians use all available command intervals, omitting zero markers.
    Ranges reflect all measured wall times, including discarded outliers.
    """
    wall = [t for t, _ in trials]
    gpu = [t for _, t in trials if t > 0]
    kept = wall
    if len(wall) > 1:
        q1, _, q3 = statistics.quantiles(wall, n=4, method="inclusive")
        fence = 3 * (q3 - q1)
        kept = [t for t in wall if q1 - fence <= t <= q3 + fence]
    return [
        case, f"{statistics.median(wall):.4f}", f"{statistics.median(gpu):.4f}" if gpu else "0",
        peak, f"{statistics.median(kept):.4f}", len(kept), len(wall),
        f"{min(wall):.4f}", f"{max(wall):.4f}",
    ]


def main():
    """Write an aggregate TSV to stdout after validating all input files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path, help="matching raw matrix TSVs")
    args = parser.parse_args()
    try:
        rows = [summarize(*item) for item in pool(args.paths)]
    except (OSError, ValueError, csv.Error) as error:
        parser.error(str(error))
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow([*COLUMNS[:-1], "filtered_ns", "retained", "total", "minimum_ns", "maximum_ns"])
    writer.writerows(rows)


if __name__ == "__main__":
    main()
