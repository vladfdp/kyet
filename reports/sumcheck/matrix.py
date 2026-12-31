#!/usr/bin/env python3
"""Regenerate the matched SC37 and SC45 comparison from the repository root."""

import argparse
import csv
import hashlib
import io
import math
import re
import subprocess
from collections import Counter, defaultdict
from fractions import Fraction
from itertools import product
from statistics import median

from review import RUNS, samples

ROOT = RUNS.parents[1]
TABLE = ROOT / "review-matrix.tsv"
REPORT = ROOT / "review-matrix.md"
ORDER = ("sc37-a", "sc45-a", "sc45-b", "sc37-b")
BASELINE = "ba3a7eb955302a7adebc7206f1e355df9ec29128"
THRESHOLD = Fraction(21, 20)
BLOCKS = 10
SIZES = (8, 16, 18)
SHAPES = ("square", "ext_square", "bit_square", "product", "cubic", "mixed", "extension")


def require(ok, message):
    """Stop at the first discrepancy, including under python -O."""
    if not ok:
        raise ValueError(message)


def catalog():
    """Enumerate case IDs from the design, independently of the recorded lists."""
    cases = {f"dead/{depth}/10": f"dead/{depth}" for depth in (0, 4, 9)}
    for n, shape, wrap, mode, workers, packet in product(
        SIZES, SHAPES, ("plain", "offset", "scale", "both"),
        ("prepare", "claim", "simd"), (1, 4), ("full", "compressed")
    ):
        cases[f"dense/{shape}/{wrap}/{mode}/{workers}/{packet}/{n}"] = f"dense/{wrap}"
    formats = ("full", "compact")
    for n in SIZES:
        for mode, packet in product(("materialize", "recompute"), formats):
            cases[f"storage/forms/{mode}/{packet}/{n}"] = "forms"
        for mode, packet in product(("distinct", "duplicates", "cancel", "square", "mixed"), formats):
            cases[f"storage/dots/{mode}/{packet}/{n}"] = "dots"
        for layout, delay, packet in product(
            ("dense", "packed"), ("immediate", "penultimate", "all"), formats
        ):
            cases[f"storage/stream/{layout}/{delay}/{packet}/{n}"] = "stream"
        for depth, workers, packet in product((3, 4), (1, 4), formats):
            cases[f"storage/masked/d{depth}/w{workers}/{packet}/{n}"] = "masked"
        for k in (1, 8):
            cases[f"storage/packed/open{k}/{n}"] = "packed"
    require(len(cases) == 1119, "unexpected size of independently enumerated matrix")
    return cases


def sources(revision, settings):
    """Compare every benchmark, manifest and lockfile digest against the Git tree."""
    paths = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", revision, "--",
         "Cargo.lock", "Cargo.toml", "crates", "benches/common"], text=True
    ).splitlines()
    hashes = {"Cargo.lock": settings["Cargo.lock"]}
    patterns = {
        "Cargo manifests": r"(crates/[^/]+/)?Cargo\.toml",
        "benchmark sources": r"(crates/[^/]+/benches|benches/common)/.+\.rs",
    }
    for key, pattern in patterns.items():
        expected = {p for p in paths if re.fullmatch(pattern, p)}
        require(expected and settings[key].keys() == expected, f"{revision} {key} coverage")
        hashes.update(settings[key])
    for path, digest in hashes.items():
        data = subprocess.check_output(["git", "show", f"{revision}:{path}"])
        require(hashlib.sha256(data).hexdigest() == digest, f"{revision} hash for {path}")


def read(name, cases):
    """Verify provenance, then recompute all block medians using exact fractions."""
    folder = RUNS / name
    meta, times = samples(folder)
    require(meta["name"] == name, f"{name} identity")
    require(re.fullmatch(r"[a-f0-9]{40}", meta["revision"]), f"{name} revision")
    require(re.fullmatch(r"[a-f0-9]{64}", meta["binary"]), f"{name} executable")
    require(0 < meta["start"] < meta["end"], f"{name} timestamps")
    require(meta["cases"] == list(cases) == list(times), f"{name} coverage or order")
    exact = {}
    with (folder / "raw.tsv").open(encoding="utf-8") as lines:
        for case in cases:
            observations = []
            for block in range(BLOCKS):
                label, index, count, elapsed = next(lines).split("\t")
                require((label, int(index)) == (case, block), f"{name} block order at {case}")
                observations.append(Fraction(int(elapsed), int(count)))
            exact[case] = median(observations)
            require(math.isclose(exact[case], times[case], rel_tol=1e-14), f"{name} median {case}")
        require(not lines.read(), f"{name} extra samples")
    return meta, exact


def comparison(cases):
    """Require the same settings, paired executable IDs and opposite build order."""
    manifests, values = zip(*(read(name, cases) for name in ORDER))
    first, after, again, last = manifests
    require(first["revision"] == BASELINE != after["revision"], "unexpected baseline or candidate")
    for left, right in zip(manifests, manifests[1:]):
        require(left["end"] <= right["start"], "overlapping or reordered recordings")
        require(left["settings"] == right["settings"], "unmatched environment or benchmark settings")
        require(left["command"] == right["command"], "unmatched build commands")
    for a, b in ((first, last), (after, again)):
        for key in ("revision", "binary", "build"):
            require(a[key] == b[key], f"{a['name']} and {b['name']} differ in {key}")
        sources(a["revision"], a["settings"])
    settings = first["settings"]
    require(settings["measurement options"] == dict(blocks=BLOCKS, minimum_ns=1000000, warmup=1),
            "unexpected block timing")
    require(settings["Cargo features"] == ["kyet-sumcheck/parallel"], "unexpected features")
    require(first["command"] == ["cargo", "bench", "--locked", "--bench", "review", "--features",
                                "kyet-sumcheck/parallel", "--no-run", "--message-format=json"],
            "unexpected build command")
    return after["revision"], values


def classify(a, b):
    """Require a 1.05-fold change in both orders for a repeat win or loss."""
    if min(a, b) >= THRESHOLD:
        return "win"
    if max(a, b) <= 1 / THRESHOLD:
        return "loss"
    if min(a, b) < 1 < max(a, b):
        return "split"
    return "other"


def render(cases, candidate, times):
    """Return a detailed table and its Markdown rollup without rounding decisions."""
    table = io.StringIO()
    writer = csv.writer(table, delimiter="\t", lineterminator="\n")
    writer.writerow(["case", "group", *(name + "_ns" for name in ORDER),
                     "speedup_a", "speedup_b", "class"])
    groups = defaultdict(list)
    for case, group in cases.items():
        row = tuple(run[case] for run in times)
        a, b = row[0] / row[1], row[3] / row[2]
        result = classify(a, b)
        writer.writerow([case, group, *(f"{float(x):.6f}" for x in (*row, a, b)), result])
        groups[group].append(result)
        groups["all"].append(result)

    lines = [
        "# SC37 and SC45 matched comparison", "",
        f"Baseline `{BASELINE}` and candidate `{candidate}`. "
        "Both orders divide baseline by candidate. A value above one favors the candidate.",
        "",
        "In order A the baseline ran first. In order B the candidate ran first. "
        "Cases kept the same order within each executable. Each time is the unfiltered median "
        "of ten block means of at least one millisecond each. The "
        "[detailed table](review-matrix.tsv) gives all four times in nanoseconds and both ratios.",
        "",
        "A win requires at least 1.05× in both orders. A loss requires the reciprocal or less "
        "in both. Split means the faster executable changed. Other includes smaller effects, "
        "ties and changes that passed the margin only once. Classification uses unrounded ratios.",
        "",
        "| Group | Cases | Wins | Losses | Split | Other |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for key in [k for k in groups if k != "all"] + ["all"]:
        counts = Counter(groups[key])
        lines.append(f"| {key} | {sum(counts.values()):,} | {counts['win']} | "
                     f"{counts['loss']} | {counts['split']} | {counts['other']} |")
    lines += [
        "",
        "Compare identical IDs only. The [baseline methods](043-sc37.md) distinguish prover-only "
        "checks, whole proofs and standalone openings. Repeated inputs and short blocks limit "
        "generalization. The two orders test sensitivity to drift.",
        "",
        "Recompute all 44,760 blocks with `python3 -B reports/sumcheck/matrix.py --audit` "
        "in a checkout containing both implementation commits.",
        "",
        " · ".join(f"[{name}](runs/review/{name}/run.json) "
                   f"([blocks](runs/review/{name}/raw.tsv))" for name in ORDER),
    ]
    return table.getvalue(), "\n".join(lines) + "\n"


def main():
    """Generate the two artifacts, preview Markdown or compare both byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--audit", action="store_true")
    mode.add_argument("--preview", action="store_true")
    args = parser.parse_args()
    cases = catalog()
    table, report = render(cases, *comparison(cases))
    if args.preview:
        print(report, end="")
        return
    for path, text in ((TABLE, table), (REPORT, report)):
        if args.audit:
            require(path.read_bytes() == text.encode("utf-8"), f"stale {path}")
        else:
            path.write_bytes(text.encode("utf-8"))
    print("PASS", len(cases), "matched cases,", BLOCKS * len(ORDER) * len(cases), "raw blocks")


if __name__ == "__main__":
    main()
