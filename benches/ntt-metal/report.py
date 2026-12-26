"""Summarize repeated Metal NTT campaigns against the in-process paired CPU."""

import csv
from pathlib import Path
from statistics import median
import sys


def read_run(path):
    """Load one complete TSV, retaining per-case medians in nanoseconds."""
    result = {}
    with Path(path).open(newline="", encoding="utf-8") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        for row in reader:
            key = (int(row["log_n"]), row["kernel"], row["mode"])
            if key in result or key[2] not in ("fresh", "resident") or None in row:
                raise ValueError(f"{path}: invalid case {key}")
            wall = [int(value) for name, value in row.items() if name.startswith("wall_ns_")]
            gpu = [value for name, value in row.items() if name.startswith("gpu_ns_")]
            if len(gpu) != len(wall) or not wall or min(wall) <= 0:
                raise ValueError(f"{path}: missing samples for {key}")
            dispatches = int(row["dispatches"])
            if key[1].startswith("cpu-"):
                if dispatches != 0 or set(gpu) != {"-"}:
                    raise ValueError(f"{path}: unexpected CPU timestamps for {key}")
                device = None
            else:
                gpu = list(map(int, gpu))
                if dispatches < 1 or min(gpu) < 0:
                    raise ValueError(f"{path}: invalid Metal measurements for {key}")
                device = median(gpu)
            result[key] = (dispatches, len(wall), median(wall), device)
    if not result:
        raise ValueError(f"{path}: empty run")
    return result


def summarize(paths):
    """Compare like cases within each run before combining the ratios."""
    runs = [read_run(path) for path in paths]
    if not runs or any(run.keys() != runs[0].keys() for run in runs):
        raise ValueError("Provide complete runs with identical case sets")
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(["log_n", "kernel", "mode", "dispatches", "wall_us", "gpu_us",
                     "cpu_pair_ratio", "wins", "runs", "samples_per_run"])
    for key in sorted(runs[0]):
        log, name, mode = key
        observations = [run[key] for run in runs]
        if len({v[:2] for v in observations}) != 1:
            raise ValueError(f"Mismatched dispatch or sample counts for {key}")
        counts, samples = observations[0][:2]
        wall = [v[2] for v in observations]
        device = [v[3] for v in observations if v[3] is not None]
        ratios = [run[log, "cpu-pair", mode][2] / run[key][2] for run in runs]
        writer.writerow([log, name, mode, counts, f"{median(wall) / 1000:.3f}",
                         f"{median(device) / 1000:.3f}" if device else "-",
                         f"{median(ratios):.5f}", sum(r > 1 for r in ratios), len(runs), samples])


if __name__ == "__main__":
    summarize(sys.argv[1:])
