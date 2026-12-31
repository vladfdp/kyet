#!/usr/bin/env python3
"""Check the Phase 5 circuit reports and measurements from the workspace root.

Use Python 3.10+ and the branch history containing the implementation commits.
Run with -B for a read-only audit. Use --through 52 for a partial series or
--raw on the measurement host to check the original ignored captures.

The recorder verifies Git source hashes and regenerates the published timings.
Independent audits check every case, block and median. Rebuild the SC55
rankings before checking the SC56 schedule against them. Timestamps check
capture order and overlaps but cannot prove lock ownership. Check other
derived analysis tables and allocator probes separately.
"""

import argparse
import math
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote

import coverage
from coverage import require
import phase5


ROOT = Path("reports/sumcheck")
# Suite, number of tracker entries, run suffixes in capture order.
STEPS = {
    49: ("baseline", 10, ("base",)),
    50: ("rewrite", 32, ("rewrite",)),
    51: ("demand", 6, ("demand",)),
    52: ("forms", 8, ("forms", "repeat")),
    53: ("full", 128, ("full", "repeat")),
    54: ("full", 128, ("fast",)),
    55: ("policies", 256, ("policies",)),
    56: ("holdout", 20, ("holdout",)),
}
FILES = ("run.json", "a.tsv", "b.tsv", "times.tsv")
SETTINGS = {"benchmark sources", "Cargo manifests", "Cargo.lock", "Cargo config",
            "Cargo features", "build environment", "cargo", "rustc", "platform",
            "measurement options"}


def links(path):
    """Check local inline links and Markdown heading fragments in the reports."""
    text = path.read_text(encoding="utf-8")
    prose = re.sub(r"^```.*?^```[ \t]*$", "", text, flags=re.M | re.S)
    for href in re.findall(r"\]\(([^)]+)\)", prose):
        if href.startswith(("http://", "https://", "mailto:")):
            continue
        rel, _, anchor = unquote(href).partition("#")
        target = (path.parent / rel if rel else path).resolve()
        require(target.is_relative_to(Path.cwd()) and target.exists(), f"{path} broken link {href}")
        if anchor and target.suffix == ".md":
            headings = re.findall(r"^#{1,6}\s+(.+)$", target.read_text(encoding="utf-8"), re.M)
            ids = {re.sub(r"[^\w -]", "", h.lower()).strip().replace(" ", "-") for h in headings}
            require(anchor in ids, f"{path} missing heading {href}")
    return text


def rows(text, group):
    """Collect all Markdown table rows for this step, including tracker subcases."""
    return [[c.strip() for c in line.strip("|").split("|")] for line in text.splitlines()
            if re.match(rf"^\|\s*{group}\b", line)]


def documents(steps):
    """Match index, SHA declaration, report, decision, tracker and timing links."""
    index, log, tracker, _ = [links(ROOT / f"{stem}.md")
                              for stem in ("README", "decisions", "experiments", "phase5")]
    revisions, work = {}, {}
    decisions = re.split(r"(?m)(?=^## )", log)
    for step in steps:
        group = f"SC{step}"
        suite, count, suffixes = STEPS[step]
        name = f"{step+6:03}-sc{step}.md"
        require([p.name for p in ROOT.glob(f"{step+6:03}-*.md")] == [name]
                and [p.name for p in ROOT.glob(f"*-sc{step}.md")] == [name],
                f"{group} missing or duplicate report")
        entries = rows(index, group)
        require(len(entries) == 1 and len(entries[0]) == 4, f"{group} index row")
        key, commit, evidence, status = entries[0]
        require(key == group and re.fullmatch(r"`[a-f0-9]{40}`", commit) and status == "checked",
                f"{group} index identity or status")
        rev = revisions[step] = commit[1:-1]
        report = links(ROOT / name)
        title = report.splitlines()[0]
        prefix = f"# {group} · "
        require(title.startswith(prefix) and evidence == f"[{title[len(prefix):]}]({name})",
                f"{group} title or index link")
        require(re.findall(r"^Implementation `([a-f0-9]{40})`", report, re.M) == [rev],
                f"{group} implementation SHA")
        sections = [s for s in decisions if s and re.search(rf"\b{group}\b", s.splitlines()[0])]
        require(len(sections) == 1 and f"]({name})" in sections[0], f"{group} decision")
        entries = rows(tracker, group)
        require(len(entries) == count, f"{group} expected {count} tracker rows, got {len(entries)}")
        work[step] = []
        for i, row in enumerate(entries, 1):
            require(len(row) == 8 and all(row), f"{group} incomplete tracker row {i}")
            case, label, _, _, _, state, short, link = row
            require(case in (f"{group}.{i:02}", f"{group}.{i:03}") and state == "verified"
                    and 7 <= len(short) <= 40 and rev.startswith(short) and f"]({name})" in link,
                    f"{group} tracker row {i} has wrong ID, state, SHA or report")
            work[step].append(label)
        require(len(set(work[step])) == count, f"{group} duplicate tracker work")
        for suffix in suffixes:
            folder = f"runs/circuits/sc{step}-{suffix}"
            for file in FILES:
                require(f"]({folder}/{file})" in report, f"{group} missing {folder}/{file}")
        require(f"`{suite}`" in report, f"{group} missing suite name")
    return revisions, work


def history(revisions):
    """Check every recorded implementation is on the current branch's history."""
    for step, revision in revisions.items():
        check = subprocess.run(["git", "merge-base", "--is-ancestor", revision, "HEAD"])
        require(check.returncode == 0, f"SC{step} implementation {revision} missing from HEAD")


def coverage_labels(step, labels, cases):
    """Match tracker descriptions to independently verified masks and workloads."""
    if step in range(50, 56):
        masks = {case.rsplit("/", 1)[1][4:] for case in cases if "/cold" in case}
        tagged = [re.match(r"(?:mask\s+)?([0-9]{3})\b", label, re.I) for label in labels]
        actual = [match[1] for match in tagged if match]
        require(len(actual) == len(masks) and set(actual) == masks, f"SC{step} tracked masks")
        if step == 52:
            require(any("repeat" in label.lower() for label in labels), "SC52 repeat tracker")
    if step == 49:
        expected = {case.split("/")[0] for case in cases}
        actual = [label.split()[0] for label in labels]
        require(len(actual) == len(expected) and set(actual) == expected, "SC49 tracked families")
    if step == 56:
        expected = {f"{family} {w} n={n} · cold, hot, ordinary"
                    for family, w, n, *_ in (case.split("/") for case in cases)}
        require(len(labels) == len(expected) == 20 and set(labels) == expected,
                f"SC56 tracker differences {set(labels) ^ expected}")


def inventory(steps):
    """Reject missing or extra timing archives, allowing later steps in a partial audit."""
    expected = {f"sc{i}-{s}" for i in steps for s in STEPS[i][2]}
    actual = set()
    for path in phase5.DEST.rglob("run.json"):
        folder = path.parent
        match = re.fullmatch(r"sc(\d+)-[a-z0-9-]+", folder.name)
        require(match and folder.parent == phase5.DEST, f"unexpected manifest {path}")
        if max(steps) == max(STEPS) or int(match[1]) <= max(steps):
            actual.add(folder.name)
    require(expected == actual, f"timing archive differences {expected ^ actual}")


def recording(name, suite, rev, raw):
    """Recompute the table twice and optionally check the local byte-for-byte copies."""
    folder = phase5.DEST / name
    require(not folder.is_symlink(), f"unexpected symlink {folder}")
    for file in FILES:
        path = folder / file
        require(path.is_file() and not path.is_symlink(), f"missing or linked {path}")
        if raw and file != "times.tsv":
            require(path.read_bytes() == (phase5.RAW / name / file).read_bytes(),
                    f"original differs from {path}")
    meta, values = phase5.read(folder)
    require(meta["suite"] == suite and meta["revision"] == rev, f"{name} suite or revision")
    require((folder / "times.tsv").read_bytes() == phase5.table(values), f"stale {name} table")
    if suite == "holdout":
        from holdout5 import choices, read
        selected = choices(phase5.DEST / "sc55-policies" / "winners.tsv")
        held = read(folder / "times.tsv", selected)
        require(len(held) == 60, "expected exactly 60 holdout cases")
    coverage.audit(folder, suite)
    if suite == "policies":
        # Verify the original ranking against the training captures before
        # using it as the sole source of strategy choices for the holdout.
        subprocess.run([sys.executable, "-B", ROOT / "analysis5.py", folder / "times.tsv",
                        "--out", folder, "--independent", "--audit"], check=True)
    for order, record in meta["orders"].items():
        start, end = record["start"], record["end"]
        require(math.isfinite(start) and math.isfinite(end) and 0 < start < end,
                f"{name} {order} invalid timestamps")
    return meta


def audit(steps, revisions, work, raw):
    """Check settings, repeated builds, complete case lists and time intervals."""
    inventory(steps)
    baseline, full, periods = None, None, []
    total = 0
    for step in steps:
        suite, _, suffixes = STEPS[step]
        first = None
        for suffix in suffixes:
            name = f"sc{step}-{suffix}"
            meta = recording(name, suite, revisions[step], raw)
            settings = meta["settings"]
            require(SETTINGS <= settings.keys(), f"{name} missing settings")
            if baseline is None:
                baseline = settings
            require(settings.keys() == baseline.keys()
                    and all(settings[k] == baseline[k] for k in baseline.keys() - {"benchmark sources"}),
                    f"{name} unmatched environment or manifests")
            if suite == "full":
                if full is None:
                    full = settings
                require(settings == full, f"{name} changed full benchmark sources")
            start = meta["orders"]["a"]["start"]
            end = meta["orders"]["b"]["end"]
            if first is None:
                first = meta
                coverage_labels(step, work[step], meta["cases"])
            else:
                for key in ("seed", "cases", "command", "settings", "binary"):
                    require(meta[key] == first[key], f"{name} changed repeat {key}")
            periods.append((start, end, name))
            total += len(meta["cases"])
            print(name, meta["revision"], len(meta["cases"]), "cases")
    # Preserve the declared order, including training before holdout.
    # Each exclusive interval includes the gap between traversals.
    for (_, end, previous), (start, _, current) in zip(periods, periods[1:]):
        require(end <= start, f"{current} overlaps or predates {previous}")
    return len(periods), total


def main():
    """Report totals only after all selected checks have passed."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--through", type=int, choices=STEPS, default=max(STEPS),
                        help="last SC step to require, inclusive")
    parser.add_argument("--raw", action="store_true", help="compare target/bench-runs originals")
    args = parser.parse_args()
    steps = range(min(STEPS), args.through + 1)
    revisions, work = documents(steps)
    history(revisions)
    runs, cases = audit(steps, revisions, work, args.raw)
    print(f"PASS SC{min(steps)}–SC{max(steps)}, {len(steps)} reports, "
          f"{sum(map(len, work.values()))} tracker entries, {runs} runs, "
          f"{cases:,} cases, {2 * phase5.BLOCKS * cases:,} blocks")


if __name__ == "__main__":
    main()
