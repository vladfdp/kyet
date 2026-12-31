"""Reproduce the Binary64 schedule sweep from the workspace root."""

import csv
import subprocess
import sys
import time
from pathlib import Path


def measure(log_n, samples, seed, ids=(), program="target/release/examples/ntt_search", zero=False):
    """Read one complete checked batch, preserving individual paired times."""
    result = subprocess.run(
        [program, *(["--zero"] if zero else []), str(log_n), str(samples), str(seed), *ids],
        text=True,
        stdout=subprocess.PIPE,
        check=True,
    )
    return list(csv.DictReader(result.stdout.splitlines(), delimiter="\t"))


def select(rows):
    """Retest leaders, family winners and the largest paired regression."""
    ranked = sorted(rows[1:], key=lambda row: -float(row["speedup"]))
    chosen = {row["id"] for row in ranked[:8] + ranked[-1:]}
    for key in ["radix", "packed", "split", "order", "block"]:
        for value in {row[key] for row in ranked}:
            chosen.add(next(row["id"] for row in ranked if row[key] == value))
    return sorted(chosen, key=int)


def save(path, rows):
    """Write all columns including the raw samples."""
    with path.open("x") as output:
        writer = csv.DictWriter(output, fieldnames=rows[0], delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    """Benchmark all schedules once and remeasure the selected subset."""
    directory = Path(sys.argv[1])
    directory.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    grid = measure(16, 11, 7103)
    assert len(grid) == 2107
    save(directory / "grid.tsv", grid)
    ids = select(grid)
    print(f"{time.monotonic()-start:.1f} s, selected {ids}", flush=True)
    trials = []
    for seed, sizes in [(1901, [12, 16, 18, 20]), (1902, [20, 18, 16, 12]), (1903, [18, 12, 20, 16])]:
        for log_n in sizes:
            trials.extend({"seed": seed, **row} for row in measure(log_n, 15, seed, ids))
            print(f"{time.monotonic()-start:.1f} s, {seed=}, {log_n=}", flush=True)
    save(directory / "retest.tsv", trials)


if __name__ == "__main__":
    main()
