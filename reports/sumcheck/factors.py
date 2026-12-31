#!/usr/bin/env python3
"""Regenerate isolated and combined SC45 comparisons from the repository root."""

import argparse
import csv
import io
import math
import re
from collections import Counter, defaultdict
from fractions import Fraction
from statistics import median

from matrix import catalog, classify, require, sources
from review import RUNS, samples

ROOT = RUNS.parents[1]
TABLE = ROOT / "factors.tsv"
REPORT = ROOT / "factors.md"

# Insertion order gives the forward executable sequence. Reverse runs must
# invert the executable sequence and preserve the original order of cases.
BUILDS = {
    "squares": ("c38", "c39"),
    "wrappers": ("c39", "c40"),
    "workers": ("c40", "c41"),
    "buffers": ("c41", "c42"),
    "dots": ("c42", "c43s", "c43m", "c43b"),
    "masks": ("c43b", "c44h", "c44m", "c44b"),
    "packed": ("c43b", "c44b"),
    "pending": ("c44b", "c45"),
}
PREFIXES = {
    "squares": ("dense/square/plain/", "dense/ext_square/plain/", "dense/bit_square/plain/"),
    "wrappers": ("dense/mixed/offset/", "dense/cubic/scale/", "dense/square/both/",
                 "dense/product/both/", "dense/extension/offset/"),
    "workers": ("dense/cubic/plain/", "dense/product/plain/", "dense/mixed/plain/",
                "dense/extension/plain/", "dense/mixed/offset/"),
    "buffers": ("storage/forms/", "storage/stream/"),
    "dots": ("storage/dots/",),
    "masks": ("storage/masked/",),
    "packed": ("storage/packed/",),
    "pending": ("dense/square/", "dense/ext_square/", "dense/bit_square/", "dense/product/plain/"),
}
COUNTS = dict(squares=108, wrappers=180, workers=180, buffers=48, dots=30, masks=24, packed=6, pending=468)


def pairs(builds):
    """Compare every arm to its control, then each isolated change to both."""
    result = [(builds[0], b) for b in builds[1:]]
    return result + [(b, builds[-1]) for b in builds[1:-1]]


def run_name(label, order, build):
    """Map a treatment, order and saved binary to its recording."""
    return f"factor-{label}-{order}-{build}"


def original(build):
    """Find the initial SC38–45 measurement of the saved binary."""
    return f"s{build[:3]}-{build[3:] or 'a'}"


def origins():
    """Pin each executable to its earlier archive and recheck all source digests."""
    reference, _ = samples(RUNS / "sc37-a")
    require(reference["command"] == ["cargo", "bench", "--locked", "--bench", "review",
                                     "--features", "kyet-sumcheck/parallel", "--no-run",
                                     "--message-format=json"], "baseline command")
    settings = reference["settings"]
    require(settings["measurement options"] == dict(blocks=10, minimum_ns=1000000, warmup=1)
            and settings["Cargo features"] == ["kyet-sumcheck/parallel"], "baseline settings")
    saved = {}
    for build in sorted({b for seq in BUILDS.values() for b in seq}):
        name = original(build)
        info, _ = samples(RUNS / name)
        require(info["build"] == build and info["name"] == name, f"wrong source for {build}")
        require(info["settings"] == settings and info["command"] == reference["command"],
                f"unmatched source settings for {build}")
        require(re.fullmatch(r"[a-f0-9]{64}", info["binary"])
                and re.fullmatch(r"[a-f0-9]{40}", info["revision"]), f"invalid {build} digests")
        sources(info["revision"], settings)
        saved[build] = info
    require(len({info["revision"] for info in saved.values()}) == len(saved), "repeated revisions")
    return saved


def read(label, order, build, cases, saved):
    """Check all blocks independently using exact per-invocation times."""
    name = run_name(label, order, build)
    folder = RUNS / name
    meta, times = samples(folder)
    require(meta["name"] == name, f"{name} identity")
    for field in ("build", "revision", "binary", "command", "settings"):
        require(meta[field] == saved[field], f"{name} changed {field}")
    require(sorted(meta["prefixes"].split(",")) == sorted(PREFIXES[label]), f"{name} filter")
    require(meta["cases"] == cases == list(times), f"{name} case selection or traversal")
    require(0 < meta["start"] < meta["end"], f"{name} timestamps")
    medians = {}
    with (folder / "raw.tsv").open(encoding="utf-8") as lines:
        for case in cases:
            values = []
            for block in range(10):
                case_id, index, count, elapsed = next(lines).split("\t")
                require((case_id, int(index)) == (case, block), f"{name} order at {case}")
                require(int(elapsed) >= 1_000_000 and int(count) > 0, f"{name} short sample")
                values.append(Fraction(int(elapsed), int(count)))
            medians[case] = median(values)
            require(math.isclose(medians[case], times[case], rel_tol=1e-14), f"{name} median {case}")
        require(not lines.read(), f"{name} extra samples")
    return meta, medians


def load(label, saved):
    """Require the prescribed full case set in both executable orders."""
    cases = [case for case in catalog() if case.startswith(PREFIXES[label])]
    require(len(cases) == COUNTS[label], f"{label} catalog changed")
    builds = BUILDS[label]
    values = {}
    end = 0
    for order, sequence in (("f", builds), ("r", reversed(builds))):
        for build in sequence:
            meta, times = read(label, order, build, cases, saved[build])
            require(end <= meta["start"], f"overlapping or reordered run {meta['name']}")
            end = meta["end"]
            values[order, build] = times
    return cases, values


def group(label, case):
    """Disaggregate controls and affected subgroups within each treatment."""
    parts = case.split("/")
    if label == "workers":
        return f"{parts[3]} / {parts[4]} / {parts[-1]}"
    if label == "masks":
        return f"{parts[2]} / {parts[3]} / {parts[-1]}"
    if label == "dots":
        return parts[2]
    if label == "buffers":
        return parts[2] if parts[1] == "forms" else parts[3]
    return "/".join(parts[1:3])


def summarize(rows):
    """Report unweighted medians of case ratios and the four disjoint outcome counts."""
    forward, reverse, statuses = zip(*rows)
    count = Counter(statuses)
    return (f"{len(rows)} | {float(median(forward)):.3f}× / {float(median(reverse)):.3f}× | "
            f"{count['win']} | {count['loss']} | {count['split']} | {count['other']}")


def breakdown(label, by_group):
    """Tabulate all five contrasts of a paired two-switch experiment, or worker settings."""
    contrasts = pairs(BUILDS[label])
    title = {"workers": "Method / worker limit / variables", "dots": "Dot shape",
             "masks": "Delay / worker limit / variables"}[label]
    headings = [f"{a} → {b}" for a, b in contrasts]
    lines = ["", f"| {title} | Cases | " + " | ".join(headings) + " |",
             "| --- | ---: |" + " ---: |" * len(contrasts)]
    for key, counts in by_group.items():
        sizes = {sum(counts[p].values()) for p in contrasts}
        require(len(sizes) == 1, f"missing contrast in {label} {key}")
        cells = [f"{counts[p]['win']} / {counts[p]['loss']}" for p in contrasts]
        lines.append(f"| {key} | {sizes.pop()} | " + " | ".join(cells) + " |")
    return lines


def render(saved):
    """Generate the full table and summary, including losses and both incremental contrasts."""
    table = io.StringIO()
    writer = csv.writer(table, delimiter="\t", lineterminator="\n")
    writer.writerow(["label", "control", "candidate", "case", "group",
                     "control_f_ns", "candidate_f_ns", "candidate_r_ns", "control_r_ns",
                     "speedup_f", "speedup_r", "class"])
    lines = [
        "# SC45 isolated and combined changes", "",
        "These [matched cases](factors.tsv) compare successive implementations in two executable "
        "orders. F runs the listed builds left to right and R runs them right to left. "
        "The order inside each executable stays fixed. Times are unfiltered medians of ten "
        "block means, each covering at least one millisecond. Ratios divide control by candidate.",
        "",
        "A win requires at least 1.05× twice. A loss requires the reciprocal or less twice. "
        "Split means the faster executable changed. Other includes smaller effects, ties and "
        "one-order changes. All decisions use exact values before display rounding. "
        "Contrasts reuse observations. Counts across rows are not independent.",
        "",
        "| Group | Control → candidate | Cases | Median ratio F / R | Wins | Losses | Split | Other |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    detail = []
    links = []
    for label, builds in BUILDS.items():
        cases, values = load(label, saved)
        counts = defaultdict(lambda: defaultdict(Counter))
        for a, b in pairs(builds):
            rows = []
            for case in cases:
                row = [values[o, build][case] for o, build in
                       (("f", a), ("f", b), ("r", b), ("r", a))]
                f, r = row[0] / row[1], row[3] / row[2]
                outcome = classify(f, r)
                key = group(label, case)
                counts[key][a, b][outcome] += 1
                rows.append((f, r, outcome))
                writer.writerow([label, a, b, case, key, *(f"{float(x):.6f}" for x in (*row, f, r)),
                                 outcome])
            lines.append(f"| {label} | {a} → {b} | {summarize(rows)} |")
        if label in ("workers", "dots", "masks"):
            detail.extend(breakdown(label, counts))
        records = []
        for build in builds:
            paths = [f"runs/review/{run_name(label, o, build)}" for o in ("f", "r")]
            records.append(f"{build} [F]({paths[0]}/run.json) [R]({paths[1]}/run.json)")
        links.append(f"| {label} | " + " · ".join(records) + " |")
    require(len(table.getvalue().splitlines()) == 1261, "expected 1260 contrasts")
    lines += [
        "", "## Wins / losses by group", "",
        "For workers the one-worker and explicit SIMD arms are controls. At eight variables "
        "the cutoff prevents thread creation. Dots use c43s for squares, c43m for merging and "
        "c43b for both. Masks use c44h for handoff, c44m for marginal sums and c44b for both. "
        "The handoff change applies only at depth four. Packed openings use the shared marginal "
        "reduction from 256 bytes per column. The pending-message comparison covers three square fields with every wrapper and a plain product control. Buffers cover both materialized forms and streamed final pairs.",
        *detail,
        "", "## Evidence", "",
        "See the [timing boundaries](043-sc37.md) and each build’s original manifest for the "
        "commit, compiler and flags. The records below each have a sibling raw.tsv. "
        "Recheck the 40 runs, 43,920 blocks and both output files with "
        "`python3 -B reports/sumcheck/factors.py --audit`.", "",
        " · ".join(f"[{b} at {m['revision'][:10]}](runs/review/{original(b)}/run.json)"
                   for b, m in saved.items()),
        "", "| Group | Builds, in forward order |", "| --- | --- |", *links,
    ]
    return table.getvalue(), "\n".join(lines) + "\n"


def main():
    """Write the two report files, preview the summary or verify them byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--audit", action="store_true")
    mode.add_argument("--preview", action="store_true")
    args = parser.parse_args()
    expected = {run_name(label, o, b) for label, seq in BUILDS.items() for b in seq for o in "fr"}
    actual = {p.name for p in RUNS.glob("factor-*") if p.is_dir()}
    require(len(expected) == 40 and actual == expected, f"factor recording inventory {actual ^ expected}")
    table, report = render(origins())
    if args.preview:
        print(report, end="")
        return
    for path, text in ((TABLE, table), (REPORT, report)):
        if args.audit:
            require(path.read_bytes() == text.encode("utf-8"), f"stale {path}")
        else:
            path.write_bytes(text.encode("utf-8"))
    print("PASS 40 factor recordings, 43,920 blocks, 1,260 paired comparisons")


if __name__ == "__main__":
    main()
