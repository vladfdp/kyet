#!/usr/bin/env python3
"""Measure or audit one two-order large-circuit trial under an external machine lock."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import sys
import time

sys.path.insert(0, str(Path("benches").resolve()))
from record import run_settings
from matrix import require, sources

SUITES = ["baseline", "rewrite", "demand", "forms", "full", "policies", "holdout"]
DEST = Path("reports/sumcheck/runs/circuits")
RAW = Path("target/bench-runs")
COMMAND = ["cargo", "bench", "--locked", "-p", "kyet-sumcheck", "--bench", "circuits",
           "--no-run", "--message-format=json"]
SETTINGS = dict(blocks=7, minimum_ns=1000000, warmup=1, transcript_check=True)
BLOCKS = SETTINGS["blocks"]


def sha(path):
    """Hash a file without storing machine-specific paths."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def clean():
    """Require a clean implementation before and after the two passes."""
    require(not subprocess.check_output(["git", "status", "--porcelain"]), "dirty source")
    return subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()


def measure(name, suite):
    """Run the release executable with the same fixture in opposite case orders."""
    rev = clean()
    settings = run_settings([], SETTINGS)
    build = subprocess.check_output(COMMAND, text=True)
    binary, = [Path(row["executable"]) for row in map(json.loads, build.splitlines())
               if row.get("executable") and row["target"]["name"] == "circuits"]
    digest = sha(binary)
    env = dict(os.environ, KYET_CIRCUIT_SUITE=suite)
    cases = subprocess.check_output([binary, "--list"], text=True, env=env).splitlines()
    require(cases and len(cases) == len(set(cases)), "invalid case list")
    out = RAW / name
    out.mkdir(parents=True)
    meta = dict(name=name, revision=rev, suite=suite, command=COMMAND, settings=settings,
                seed="7a216435ccc1e98b" if suite == "holdout" else "323d4cb1290009ae",
                binary=digest, cases=cases, orders={})
    for key, args in [("a", []), ("b", ["--reverse"])]:
        path = out / (key + ".tsv")
        start = time.time()
        with path.open("x") as stream:
            subprocess.run([binary, "--measure", *args], env=env, stdout=stream, check=True)
        meta["orders"][key] = dict(start=start, end=time.time(), sha256=sha(path))
        require(clean() == rev and settings == run_settings([], SETTINGS) and sha(binary) == digest,
                "changed revision or environment")
        print(name, key, len(cases), "cases", flush=True)
    (out / "run.json").write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")
    read(out)


def read(folder):
    """Validate metadata, Git source digests, exact traversal and sample counts."""
    meta = json.loads((folder / "run.json").read_text())
    rev, cases = meta["revision"], meta["cases"]
    seed = "7a216435ccc1e98b" if meta["suite"] == "holdout" else "323d4cb1290009ae"
    require(meta["seed"] == seed and meta["suite"] in SUITES, "fixture")
    require(re.fullmatch("[0-9a-f]{40}", rev) and meta["name"] == folder.name, "identity")
    require(re.fullmatch("[0-9a-f]{64}", meta["binary"]) and meta["command"] == COMMAND,
            "build metadata")
    require(meta["settings"]["measurement options"] == SETTINGS and
            meta["settings"]["Cargo features"] == [], "sampling settings")
    sources(rev, meta["settings"])
    require(cases and len(cases) == len(set(cases)), "invalid cases")
    results = {case: [] for case in cases}
    end = 0
    for order in ["a", "b"]:
        path = folder / (order + ".tsv")
        record = meta["orders"][order]
        require(end <= record["start"] < record["end"] and sha(path) == record["sha256"],
                f"overlap or altered recording {path}")
        end = record["end"]
        with path.open() as stream:
            for case in cases if order == "a" else reversed(cases):
                times = []
                for block in range(BLOCKS):
                    label, idx, reps, ns = stream.readline().split()
                    require(case == label and int(idx) == block and int(reps) > 0
                            and int(ns) >= SETTINGS["minimum_ns"], f"invalid {case} {block}")
                    times.append(int(ns) / int(reps))
                results[case].append(median(times))
            require(not stream.read(), "extra records")
    return meta, results


def table(values):
    """Render the two medians and comparison with ordinary preparation for proof cases."""
    lines = ["case\ta_ns\tb_ns\tratio_a\tratio_b"]
    for case, (a, b) in values.items():
        key, mode = case.rsplit("/", 1)
        if mode.startswith("compile"):
            ratios = "NA\tNA"
        else:
            c, d = values[key + "/ordinary"]
            ratios = f"{c / a:.6f}\t{d / b:.6f}"
        lines.append(f"{case}\t{a:.6f}\t{b:.6f}\t{ratios}")
    return ("\n".join(lines) + "\n").encode()


def main():
    """Export immutable samples, or audit their archived and optional local copies."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["measure", "export", "audit"])
    parser.add_argument("name")
    parser.add_argument("--suite", choices=SUITES, default="baseline")
    parser.add_argument("--raw", action="store_true")
    args = parser.parse_args()
    require(re.fullmatch(r"sc[0-9]+-[a-z0-9-]+", args.name), "invalid run name")
    if args.action == "measure":
        measure(args.name, args.suite)
        return
    folder = DEST / args.name
    if args.action == "export":
        read(RAW / args.name)
        folder.mkdir(parents=True)
        for file in ("run.json", "a.tsv", "b.tsv"):
            (folder / file).write_bytes((RAW / args.name / file).read_bytes())
    meta, values = read(folder)
    rendered = table(values)
    if args.action == "export":
        (folder / "times.tsv").write_bytes(rendered)
    require((folder / "times.tsv").read_bytes() == rendered, "stale table")
    if args.raw:
        for file in ("run.json", "a.tsv", "b.tsv"):
            require((folder / file).read_bytes() == (RAW / args.name / file).read_bytes(),
                    "raw mismatch")
    print("PASS", args.name, meta["revision"], len(values), "cases", 2*BLOCKS*len(values), "blocks")


if __name__ == "__main__":
    main()
