"""Read and validate the data shared by the benchmark recorder and reporter."""

import json
import math
import re
from pathlib import Path

DEFAULT_ROOT = Path("target/bench-runs")
SCHEMA_VERSION = 1


def run_path(root, name):
    """Return the run directory, rejecting names with path separators or leading dots."""
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]*", name):
        raise ValueError(f"invalid run name: {name!r}")
    return root / name


def read_run(root, name):
    """Load a completed snapshot and check its schema version and run name."""
    path = run_path(root, name) / "run.json"
    try:
        run = json.loads(path.read_text())
    except FileNotFoundError as error:
        raise ValueError(f"no recorded run at {path}; use benches/record.py") from error
    if run["schema_version"] != SCHEMA_VERSION or run["name"] != name:
        raise ValueError(f"unsupported or mismatched run manifest: {path}")
    return run


def iteration_times(sample):
    """Validate a Criterion sample and return nanoseconds per iteration for each batch."""
    elapsed = sample["times"]
    iterations = sample["iters"]
    if len(elapsed) != len(iterations) or len(elapsed) < 10:
        raise ValueError("invalid or insufficient sample size")
    if any(not math.isfinite(n) or n <= 0 for n in iterations):
        raise ValueError("iteration counts must be finite and positive")
    times = [duration / count for duration, count in zip(elapsed, iterations)]
    if any(not math.isfinite(t) or t <= 0 for t in times):
        raise ValueError("sample times must be finite and positive")
    return times


def check_case_set(actual, expected):
    """Raise ValueError listing both missing and unexpected benchmark IDs."""
    missing = sorted(expected - actual)
    extra = sorted(actual - expected)
    differences = []
    if missing:
        differences.append(f"missing cases: {', '.join(missing)}")
    if extra:
        differences.append(f"unexpected cases: {', '.join(extra)}")
    if differences:
        raise ValueError(". ".join(differences))
