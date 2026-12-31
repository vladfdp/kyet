#!/usr/bin/env python3
"""Build a clean revision, measure a saved executable or audit a run from the repository root."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

sys.path.insert(0, str(Path("benches").resolve()))
from record import run_settings
from run_data import run_path

BUILD = Path("target/review-builds")
RUNS = Path("reports/sumcheck/runs/review")
FEATURES = ["kyet-sumcheck/parallel"]
COMMAND = ["cargo", "bench", "--locked", "--bench", "review", "--features",
           FEATURES[0], "--no-run", "--message-format=json"]


def digest(path):
    """Identify a saved executable or sample file."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def settings():
    """Pin benchmark definitions, host, toolchain, flags and sampling."""
    return run_settings(FEATURES, dict(blocks=10, minimum_ns=1000000, warmup=1))


def clean():
    """Return a commit only if tracked and untracked sources are clean."""
    if subprocess.check_output(["git", "status", "--porcelain"]):
        raise ValueError("commit source changes before building")
    return subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()


def build(name):
    """Save a binary, exact case list and provenance at the measured revision."""
    folder = run_path(BUILD, name)
    revision = clean()
    initial = settings()
    output = subprocess.check_output(COMMAND, text=True)
    paths = [d["executable"] for d in map(json.loads, output.splitlines())
             if d.get("executable") and d["target"]["name"] == "review"]
    executable, = paths
    cases = subprocess.check_output([executable], env={**os.environ, "KYET_CASES": ""},
                                    text=True).splitlines()
    if not cases or len(set(cases)) != len(cases) or clean() != revision or initial != settings():
        raise ValueError("invalid case list or source change during build")
    folder.mkdir(parents=True)
    shutil.copy2(executable, folder / "bench")
    metadata = dict(revision=revision, command=COMMAND, settings=initial, cases=cases,
                    binary=digest(folder / "bench"), build=name)
    (folder / "manifest.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(name, revision, len(cases), flush=True)


def samples(folder):
    """Check all measured blocks and recover per-invocation nanoseconds."""
    meta = json.loads((folder / "run.json").read_text())
    path = folder / "raw.tsv"
    if digest(path) != meta["raw_sha256"]:
        raise ValueError(f"changed raw data in {folder}")
    results = {}
    for line in path.read_text().splitlines():
        case, index, count, ns = line.split("\t")
        times = results.setdefault(case, [])
        if len(times) != int(index) or int(count) <= 0 or int(ns) < 1000000:
            raise ValueError(f"bad block {line}")
        times.append(int(ns) / int(count))
    if (not results or sorted(results) != sorted(meta["cases"])
            or any(len(xs) != 10 for xs in results.values())):
        raise ValueError(f"case or sample count changed in {folder}")
    return meta, {k: statistics.median(v) for k, v in results.items()}


def measure(name, source, prefixes, reverse):
    """Measure an immutable binary under the operator's exclusive timing lock."""
    build_dir = run_path(BUILD, source)
    binary = build_dir / "bench"
    meta = json.loads((build_dir / "manifest.json").read_text())
    if digest(binary) != meta["binary"] or settings() != meta["settings"]:
        raise ValueError("changed executable, toolchain, flags or benchmark sources")
    ids = meta["cases"]
    for prefix in prefixes.split(","):
        if (prefixes and not prefix) or not any(k.startswith(prefix) for k in ids):
            raise ValueError(f"unknown prefix {prefix}")
    meta["cases"] = [k for k in ids if k.startswith(tuple(prefixes.split(",")))]
    folder = run_path(Path("target/bench-runs"), name)
    folder.mkdir(parents=True)
    raw = folder / "raw.tsv"
    cmd = [binary, "--measure"] + (["--reverse"] if reverse else [])
    meta.update(start=time.time(), prefixes=prefixes, reverse=reverse, name=name)
    with raw.open("x") as out:
        subprocess.run(cmd, check=True, stdout=out, env={**os.environ, "KYET_CASES": prefixes})
    if digest(binary) != meta["binary"] or settings() != meta["settings"]:
        raise ValueError("changed benchmark environment")
    meta.update(end=time.time(), raw_sha256=digest(raw))
    (folder / "run.json").write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")
    print(name, len(samples(folder)[1]), "cases", flush=True)
def main():
    """Use build NAME, run NAME BUILD [prefixes], or audit for committed samples."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "run", "audit"])
    parser.add_argument("name", nargs="?")
    parser.add_argument("source", nargs="?")
    parser.add_argument("prefixes", default="", nargs="?")
    parser.add_argument("--reverse", action="store_true")
    args = parser.parse_args()
    if args.action == "audit":
        files = sorted(RUNS.glob("*/run.json"))
        if not files:
            raise ValueError("no run records")
        for file in files:
            meta, times = samples(file.parent)
            print(meta["name"], meta["revision"], len(times))
    elif not args.name or (args.action == "run" and not args.source):
        parser.error("expected build NAME or run NAME BUILD [prefixes]")
    elif args.action == "build":
        build(args.name)
    else:
        measure(args.name, args.source, args.prefixes, args.reverse)


if __name__ == "__main__":
    main()
