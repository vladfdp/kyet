#!/usr/bin/env python3
"""Measure interleaved sumcheck proofs on a clean revision, outside Criterion."""

import argparse
import csv
import json
import math
import os
import re
import shlex
import statistics
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

from record import WORKSPACE, command_output, digest, run_settings
from run_data import DEFAULT_ROOT, check_case_set, run_path

DIRECTIONS = ("ABBA", "BAAB")
REPEATS = 10
MIN_NS = 1_000_000


def revision():
    """Require a clean worktree before and after collecting measurements."""
    if command_output("git", "status", "--porcelain"):
        raise ValueError("commit or isolate workspace changes before measuring")
    return command_output("git", "rev-parse", "HEAD")


def direction_order(repeat):
    """Alternate which order starts each balanced pair."""
    return DIRECTIONS if repeat % 2 == 0 else DIRECTIONS[::-1]


def paired_summary(samples):
    """Combine the two directional ratios geometrically before taking a median."""
    median = statistics.median
    times = [[], []]
    ratios = {order: [] for order in DIRECTIONS}
    paired = []
    for repeat in range(REPEATS):
        for order in DIRECTIONS:
            a, b = samples[repeat, order]
            times[0].append(a)
            times[1].append(b)
            ratios[order].append(a / b)
        paired.append(math.sqrt(math.prod(ratios[o][-1] for o in DIRECTIONS)))
    center = median(paired)
    return {
        "baseline_ns": median(times[0]),
        "candidate_ns": median(times[1]),
        "ratio_of_medians": median(times[0]) / median(times[1]),
        "paired_speedup": center,
        "abba_speedup": median(ratios["ABBA"]),
        "baab_speedup": median(ratios["BAAB"]),
        "paired_mad": median(abs(r - center) for r in paired),
        "candidate_faster_pairs": sum(r > 1 for r in paired),
    }


def summarize(raw, cases):
    """Check all measured blocks and derive each independent per-case comparison."""
    results = []
    with raw.open(newline="") as stream:
        rows = csv.DictReader(stream, delimiter="\t")
        columns = ["case", "repeat", "order"]
        columns.extend(f"{prefix}{i}" for i in range(4) for prefix in ("it", "ns"))
        if rows.fieldnames != columns:
            raise ValueError("invalid paired measurement header")
        for case in cases:
            samples = {}
            for repeat in range(REPEATS):
                for order in direction_order(repeat):
                    row = next(rows, None)
                    if (
                        not row
                        or None in row
                        or row["case"] != case
                        or row["repeat"] != str(repeat)
                        or row["order"] != order
                    ):
                        raise ValueError(f"missing or out-of-order sample {case} {repeat} {order}")
                    blocks = {"A": [], "B": []}
                    for i, arm in enumerate(order):
                        count = int(row[f"it{i}"])
                        ns = int(row[f"ns{i}"])
                        if count < 1 or count & (count + 1) or ns < MIN_NS:
                            raise ValueError(f"invalid block {case} {repeat} {order} {i}")
                        blocks[arm].append(ns / count)
                    samples[repeat, order] = tuple(statistics.mean(blocks[k]) for k in "AB")
            results.append({"case": case, **paired_summary(samples)})
        if next(rows, None) is not None:
            raise ValueError("unexpected extra timings in paired results")
    return results


def record(args):
    """List and check the selected cases, or save a run with raw blocks and settings."""
    features = sorted(set(re.split(r"[\s,]+", args.features)) - {""})
    cargo = ["cargo", "bench", "--locked", "-p", "kyet-sumcheck", "--bench", "sumcheck"]
    if features:
        cargo.extend(["--features", ",".join(features)])
    cargo.append("--")
    env = {**os.environ, "KYET_SUMCHECK": "interleaved"}
    env.pop("KYET_PAIR_CASES", None)
    if args.run is not None:
        destination = run_path(args.root.resolve(), args.run)
        if destination.exists() or destination.is_symlink():
            raise ValueError(f"run already exists: {destination}")
        # Creating unignored output here would invalidate our own final status check.
        if destination.is_relative_to(WORKSPACE):
            paths = [str(destination / f) for f in ("metadata.json", "raw.tsv", "summary.tsv")]
            ignored = subprocess.run(
                ["git", "check-ignore", "--", *paths],
                cwd=WORKSPACE, stdout=subprocess.PIPE,
            )
            if ignored.returncode or ignored.stdout.count(b"\n") != len(paths):
                raise ValueError("use an ignored or external benchmark root")
        start_revision = revision()
    pattern = re.compile(args.filter)
    listing = subprocess.check_output(
        [*cargo, "--list"], cwd=WORKSPACE, env=env, text=True
    ).splitlines()
    cases = [case for case in listing if pattern.search(case)]
    if not cases or len(cases) != len(set(cases)):
        raise ValueError("empty or duplicated interleaved case list")
    if args.list:
        print(*cases, sep="\n")
        return
    env["KYET_PAIR_CASES"] = "\n".join(cases)
    if args.test:
        checked = subprocess.check_output(
            [*cargo, "--test"], cwd=WORKSPACE, env=env, text=True
        ).splitlines()
        check_case_set(set(checked), set(cases))
        if checked != cases:
            raise ValueError("the dry run changed order or repeated a case")
        print(f"Checked {len(cases)} paired cases")
        return

    measurement = {
        "stage": "total",
        "seed": "0xffc7451a8e63019b",
        "complemented seed": ["holdout", "extension"],
        "directions": list(DIRECTIONS),
        "alternate first direction": True,
        "repeats per direction": REPEATS,
        "minimum block ns": MIN_NS,
        "iterations per chunk": "1, 2, 4, ... until minimum block time",
        "warmup": "fixture validation then one untimed invocation per arm",
        "statistics": "paired geometric means of directional ratios, no exclusions",
    }
    settings = run_settings(features, measurement)
    if revision() != start_revision:
        raise ValueError("revision changed during benchmark listing")
    metadata = {
        "name": args.run,
        "format": "kyet-paired-v1",
        "source": {"revision": start_revision, "status": "", "sumcheck": "interleaved"},
        "command": shlex.join(["python3", "benches/interleaved.py", *sys.argv[1:]]),
        "cargo": cargo,
        "cases": cases,
        "filter": args.filter,
        "settings": settings,
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "complete": False,
    }
    destination.mkdir(parents=True)
    manifest = destination / "metadata.json"
    manifest.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    raw = destination / "raw.tsv"
    with raw.open("x") as output:
        subprocess.run(cargo, cwd=WORKSPACE, env=env, stdout=output, check=True)
    if revision() != start_revision or settings != run_settings(features, measurement):
        raise ValueError("revision or benchmark settings changed during measurement")
    results = summarize(raw, cases)
    with (destination / "summary.tsv").open("x", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=results[0], delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
    metadata.update(
        complete=True,
        finished_utc=datetime.now(timezone.utc).isoformat(),
        raw_sha256=digest(raw),
        summary_sha256=digest(destination / "summary.tsv"),
    )
    manifest.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    print(f"Recorded {len(results)} paired cases in {destination}")


def main():
    """Parse the standalone paired-run options."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--list", action="store_true", help="list selected pairs")
    action.add_argument("--test", action="store_true", help="validate without measuring")
    action.add_argument("--run", help="new run name")
    parser.add_argument("--root", type=Path, default=DEFAULT_ROOT)
    parser.add_argument("--features", default="kyet-sumcheck/parallel")
    parser.add_argument("--filter", default=".", help="regular expression on paired case IDs")
    args = parser.parse_args()
    try:
        record(args)
    except (OSError, ValueError, re.error, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
