#!/usr/bin/env python3
"""Audit the SC36–46 review archive from the repository root without building or timing.

Run with Python 3.10+ and the full measured Git history. On the measurement host
--raw also compares archived files with the original target/bench-runs snapshots.
Run matrix.py, factors.py, heap_diff.py and pool_review.py with --audit separately
to regenerate and compare their detailed tables and Markdown.
"""

import argparse
import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import median

import factors
import heap_diff
import pool_review
from compare_review import compare
from matrix import BASELINE, catalog, require, sources
from review import COMMAND, FEATURES, RUNS, samples

ROOT = RUNS.parents[1]
HEAP_BASE = "6d0c09ff32de34a36c6acb270a14ce06379f5d46"
SCREENS = {
    "c38": ("dead/",),
    "c39": factors.PREFIXES["squares"],
    "c40": factors.PREFIXES["wrappers"],
    "c41": factors.PREFIXES["workers"],
    "c42": factors.PREFIXES["buffers"],
    **{f"c43{x}": ("storage/dots/",) for x in "smb"},
    "c44h": ("storage/masked/",),
    "c44m": ("storage/masked/",),
    "c44b": ("storage/masked/", "storage/packed/"),
}


def inventory(raw):
    """Require the precise directory and file inventory, including both allocator captures."""
    timing = {f"sc{i}-{order}": (build, prefixes)
              for i, build, prefixes in [(37, "base37", ("",)), (45, "c45", ("",)),
                                         (46, "c46", ("pool/",))] for order in "ab"}
    timing.update({factors.original(build): (build, prefixes) for build, prefixes in SCREENS.items()})
    for label, builds in factors.BUILDS.items():
        for order in "fr":
            for build in builds:
                timing[factors.run_name(label, order, build)] = build, factors.PREFIXES[label]
    require(len(timing) == 57, "unexpected timing schedule")
    names = set(timing) | {"heap37", "heap45"}
    actual = {p.name for p in RUNS.iterdir()}
    require(names == actual, f"review inventory differs {names ^ actual}")
    for name in sorted(names):
        folder = RUNS / name
        files = {"run.json", "raw.tsv"} if name in timing else {"heap.json", "heap.tsv"}
        require(not folder.is_symlink() and {p.name for p in folder.iterdir()} == files,
                f"{name} missing or extra files")
        for filename in files:
            path = folder / filename
            require(path.is_file() and not path.is_symlink(), f"expected file {path}")
            if raw:
                original = Path("target/bench-runs") / name / filename
                require(original.read_bytes() == path.read_bytes(), f"changed capture {path}")
    return timing


def documents():
    """Check numbered report identities, Git revisions and local Markdown links."""
    index = (ROOT / "README.md").read_text()
    revisions = {}
    paths = {ROOT / name for name in ("README.md", "experiments.md", "decisions.md", "final.md",
                                      "review-original/review.md", "review-matrix.md", "factors.md",
                                      "heap-delta.md", "pool-results.md")}
    for step in range(36, 47):
        name = f"{step+6:03}-sc{step}.md"
        row = rf"^\| SC{step} \| `([0-9a-f]{{40}})` \| .*?\({re.escape(name)}\) \|"
        matches = re.findall(row, index, re.M)
        require(len(matches) == 1, f"SC{step} index row")
        revision = revisions[step] = matches[0]
        subprocess.run(["git", "merge-base", "--is-ancestor", revision, "HEAD"], check=True)
        path = ROOT / name
        report = path.read_text()
        require(report.startswith(f"# SC{step} ") and revision in report, f"{name} revision")
        paths.add(path)
    require(revisions[37] == BASELINE, "SC37 baseline")
    for path in sorted(paths):
        for link in re.findall(r"\]\(([^)]+)\)", path.read_text()):
            if link.startswith(("https://", "http://", "#")):
                continue
            target = path.parent / link.split("#")[0]
            require(target.exists(), f"{path} broken link {link}")
    return revisions


def timing_runs(schedule, revisions):
    """Check every raw hash and block, build identity and Git benchmark definition."""
    catalog_ids = list(catalog())
    pool = list(pool_review.cases())
    seen, periods, values = {}, [], {}
    baseline = json.loads((RUNS / "sc37-a/run.json").read_text())["settings"]
    require(baseline["Cargo features"] == FEATURES and
            baseline["measurement options"] == dict(blocks=10, minimum_ns=1000000, warmup=1),
            "SC37 sampling options")
    for name, (build, prefixes) in schedule.items():
        meta, times = samples(RUNS / name)
        reverse = name == "sc46-b"
        expected = pool if build == "c46" else [k for k in catalog_ids if k.startswith(prefixes)]
        require(meta["name"] == name and meta["build"] == build and meta["command"] == COMMAND
                and meta["prefixes"] == ",".join(prefixes) and meta["reverse"] is reverse
                and meta["cases"] == expected, f"{name} metadata or selection")
        require(list(times) == (list(pool_review.cases(True)) if reverse else expected),
                f"{name} case order")
        require(0 < meta["start"] < meta["end"], f"{name} timestamps")
        periods.append((meta["start"], meta["end"], name))
        rev, binary, settings = meta["revision"], meta["binary"], meta["settings"]
        require(re.fullmatch("[0-9a-f]{40}", rev) and re.fullmatch("[0-9a-f]{64}", binary),
                f"{name} malformed revision or binary hash")
        # SC46 added the pool harness after all cross-revision measurements.
        allowed = {"benchmark sources"} if build == "c46" else set()
        require(settings.keys() == baseline.keys() and
                all(settings[k] == baseline[k] for k in baseline.keys() - allowed),
                f"{name} unmatched environment or sources")
        if build not in seen:
            subprocess.run(["git", "merge-base", "--is-ancestor", rev, "HEAD"], check=True)
            sources(rev, settings)
            seen[build] = rev, binary, settings
        require(seen[build] == (rev, binary, settings), f"{name} changed build")
        values[name] = times
    periods.sort()
    for (_, end, first), (start, _, second) in zip(periods, periods[1:]):
        require(end <= start, f"overlap between {first} and {second}")
    require(len({rev for rev, _, _ in seen.values()}) == len(seen), "duplicate build revisions")
    for step in range(37, 47):
        build = {37: "base37", 43: "c43b", 44: "c44b"}.get(step, f"c{step}")
        require(seen[build][0] == revisions[step], f"SC{step} report and build disagree")
    for name, rev in (("heap37", HEAP_BASE), ("heap45", revisions[45])):
        manifest, _ = heap_diff.read(name)
        require(manifest["revision"] == rev and manifest["rustc"].strip() == baseline["rustc"],
                f"{name} allocator provenance")
    subprocess.run(["git", "merge-base", "--is-ancestor", HEAP_BASE, "HEAD"], check=True)
    sources(HEAP_BASE, baseline)
    return values


def screenings(values):
    """Check all eleven SC37-relative tables and the SC39–44 grouped summaries."""
    expected = {f"sc37-a-{factors.original(build)}.tsv" for build in SCREENS}
    require({p.name for p in ROOT.glob("sc37-a-*.tsv")} == expected, "screening inventory")
    summaries = defaultdict(list)
    for build in SCREENS:
        name = factors.original(build)
        compare("sc37-a", name, audit=True)
        step = int(build[1:3])
        if step == 38:
            continue
        groups = defaultdict(list)
        for case, new in values[name].items():
            group = "/".join(case.split("/")[1:3])
            # Historical screening summaries used the published five-place TSV ratios.
            groups[group].append(float(f"{values['sc37-a'][case]/new:.5f}"))
        for group, ratios in sorted(groups.items()):
            summaries[step].append(
                f"| sc37-a-{name} {group} | {len(ratios)} | {median(ratios):.3f}× | "
                f"{sum(x >= 1.05 for x in ratios)} | {sum(x <= 1/1.05 for x in ratios)} |")
    for step, expected in summaries.items():
        lines = (ROOT / f"{step+6:03}-sc{step}.md").read_text().splitlines()
        require([line for line in lines if line.startswith("| sc37-a-")] == expected,
                f"SC{step} screening summary")


def main():
    """Run the read-only archive checks and count the verified observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", action="store_true", help="compare original target snapshots")
    args = parser.parse_args()
    schedule = inventory(args.raw)
    values = timing_runs(schedule, documents())
    screenings(values)
    count = sum(map(len, values.values()))
    require(count == 10995, "unexpected case total")
    print(f"PASS {len(values)} timing runs, {count:,} cases, {10*count:,} blocks, "
          "2 allocator records and 11 screening tables")


if __name__ == "__main__":
    main()
