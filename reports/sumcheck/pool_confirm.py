#!/usr/bin/env python3
"""Regenerate the SC48 held-out worker comparison or audit both published files."""

import argparse
from itertools import product
import re
from statistics import median
import subprocess

from matrix import BLOCKS, require, sources
from pool_review import COUNTS, CUTOFFS, FORMATS, METHODS, OUT, SHAPES, SIZES
from pool_review import cases, compare, summary, table
from review import COMMAND, FEATURES, samples

PREFIX = "poolconfirm/"
SEED = "0xa43d81bc27e9f065"
RUNS = OUT / "runs" / "confirmation"
PICK = ("pooled", 4, 256)
SETTINGS = tuple(product(METHODS, COUNTS, CUTOFFS))
LARGE = (16, 18, 20)


def read(name, reverse):
    """Check all blocks against the forward catalog and the actual execution order."""
    folder = RUNS / name
    meta, times = samples(folder)
    catalog = [case.replace("pool/", PREFIX, 1) for case in cases()]
    require(len(catalog) == len(set(catalog)) == 720, "unexpected experiment design")
    require(meta["name"] == name and meta["prefixes"] == PREFIX and meta["reverse"] is reverse
            and meta["cases"] == catalog and meta["command"] == COMMAND, f"{name} selection")
    require(re.fullmatch(r"[a-f0-9]{40}", meta["revision"]) and meta["build"]
            and re.fullmatch(r"[a-f0-9]{64}", meta["binary"]), f"{name} build identity")
    require(0 < meta["start"] < meta["end"], f"{name} timestamps")
    # The catalog stays in listing order. In B, reverse cases but never their blocks.
    with (folder / "raw.tsv").open(encoding="utf-8") as lines:
        for case in reversed(catalog) if reverse else catalog:
            for index in range(BLOCKS):
                require(lines.readline().startswith(f"{case}\t{index}\t"),
                        f"{name} expected {case}, block {index}")
        require(not lines.read(), f"{name} extra blocks")
    return meta, {case.replace(PREFIX, "pool/", 1): value for case, value in times.items()}


def load():
    """Require one matched executable, the held-out seed and disjoint recordings."""
    a, first = read("sc48-a", False)
    b, second = read("sc48-b", True)
    for key in ("revision", "binary", "build", "settings"):
        require(a[key] == b[key], f"unmatched {key}")
    require(a["end"] <= b["start"], "overlapping or reordered recordings")
    settings = a["settings"]
    require(settings["Cargo features"] == FEATURES and settings["measurement options"]
            == dict(blocks=BLOCKS, minimum_ns=1_000_000, warmup=1), "unexpected settings")
    sources(a["revision"], settings)
    benchmark = subprocess.check_output(
        ["git", "grep", "-i", "-E", r"0x[a-f0-9_]+", a["revision"], "--",
         "crates/sumcheck/benches/review"], text=True
    )
    require(re.search(rf"{SEED}(?![a-f0-9])", benchmark.lower().replace("_", "")),
            "missing confirmation seed in measured benchmark")
    rows = list(compare(first, second))
    for row in rows:
        pairs = (1 << (row["n"] - 2)) // row["shards"]
        row["scans"] = (pairs // row["cutoff"]).bit_length() if row["shards"] > 1 else 0
    require(len(rows) == 360, "unexpected number of pairs")
    return a, rows


def by_scans(rows):
    """Separate unsplit controls, one-scan shards and longer worker lifetimes."""
    lines = [
        "## Scoped time divided by pooled time", "",
        "After the first fold each of s ranges starts with 2ⁿ/(4s) pairs. Count one scan "
        "each time this meets the minimum, halving after each scan. A single range stays "
        "on the scoped path and counts as zero. These are scheduled scans per range.",
        "",
        "Wins require the same faster method in both orders. Split includes ties. "
        "The two margin columns require at least 1.05× in both orders in the stated direction.",
        "",
        "| Group | Pairs | Pool wins | Scoped wins | Split | Pool ≥1.05× | Scoped ≥1.05× | Median ratios A / B |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
        summary("All", rows),
        summary("Persistent ranges", [r for r in rows if r["scans"]]),
        summary("At least two scans", [r for r in rows if r["scans"] >= 2]),
    ]
    for scans in sorted({r["scans"] for r in rows}):
        label = "1 scan" if scans == 1 else f"{scans} scans"
        lines.append(summary(label, [r for r in rows if r["scans"] == scans]))
    for n in SIZES:
        lines.append(summary(f"n = {n}", [r for r in rows if r["n"] == n]))
    for count, cutoff in (PICK[1:], (4, 2048), (8, 2048)):
        group = [r for r in rows if r["n"] in LARGE
                 and (r["count"], r["cutoff"]) == (count, cutoff)]
        lines.append(summary(f"{count}/{cutoff}, n ≥ 16", group))
    return lines


def paired(values, scale=1, unit=""):
    """Format two order-specific durations or ratios without combining orders."""
    return " / ".join(f"{v / scale:.3f}{unit}" for v in values)


def absolute(grid):
    """Rank the preselected setting against all alternatives on identical fixtures."""
    best = [tuple(min(t[i] for t in options.values()) for i in (0, 1))
            for options in grid.values()]
    lines = [
        "## Absolute time across the 18 settings", "",
        "For each size the table shows the median of ten proof times across five shapes "
        "and two packet formats, in milliseconds. Rank settings separately on each "
        "shape, size, packet and order before taking any cross-fixture medians. "
        "Fastest includes ties. Within 5% means time ≤ 1.05 times the fastest. "
        "The last column counts fixtures where each setting was fastest in both orders.",
        "",
        "| Method | Workers/minimum | n = 16 A / B | n = 18 A / B | n = 20 A / B | Fastest / 60 | Within 5% / 60 | Fastest twice / 30 |",
        "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for setting in SETTINGS:
        times = [options[setting] for options in grid.values()]
        durations = []
        for n in LARGE:
            sample = [options[setting] for key, options in grid.items() if key[0] == n]
            durations.append(paired(map(median, zip(*sample)), 1e6))
        wins = sum(t == b for ts, bs in zip(times, best) for t, b in zip(ts, bs))
        close = sum(t <= 1.05 * b for ts, bs in zip(times, best) for t, b in zip(ts, bs))
        twice = sum(ts == bs for ts, bs in zip(times, best))
        method, count, cutoff = setting
        lines.append(f"| {method} | {count}/{cutoff} | " + " | ".join(durations)
                     + f" | {wins} | {close} | {twice} |")
    lines += [
        "", "### Individual pooled proofs", "",
        "Times are in milliseconds. The last column compares the preselected 4/256 "
        "with the fastest of all 18 choices for that fixture and order. Ratios above "
        "one mean 4/256 took longer.",
        "",
        "| n | Shape | Packet | 4/256 A / B | 4/2048 A / B | 8/2048 A / B | 4/256 time ÷ fastest A / B |",
        "| ---: | --- | --- | ---: | ---: | ---: | ---: |",
    ]
    for ((n, shape, packet), options), fastest in zip(grid.items(), best):
        choices = (PICK, ("pooled", 4, 2048), ("pooled", 8, 2048))
        times = " | ".join(paired(options[c], 1e6) for c in choices)
        ratios = paired((t / b for t, b in zip(options[PICK], fastest)), unit="×")
        lines.append(f"| {n} | {shape} | {packet} | {times} | {ratios} |")
    return lines


def fewer_workers(grid):
    """Compare eight and four pooled workers at each one-scan minimum."""
    details = []
    lines = [
        "## Reducing the worker limit at a fixed minimum", "",
        "At these two settings eight workers have one persistent scan each. "
        "Four have two. Both arms use the pool. Divide eight-worker time by four-worker "
        "time, so ratios above one favor four. Changing the limit affects the first "
        "scan, fold, partitioning and serial tail as well as worker reuse.", "",
        "| n | Minimum | Pairs | Four faster twice | Eight faster twice | Split | Four ≥1.05× | Eight ≥1.05× | Median ratios A / B |",
        "| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for n, cutoff in ((16, 2048), (18, 8192)):
        ratios = []
        for shape, packet in product(SHAPES, FORMATS):
            options = grid[n, shape, packet]
            four = options["pooled", 4, cutoff]
            eight = options["pooled", 8, cutoff]
            pair = tuple(t8 / t4 for t8, t4 in zip(eight, four))
            ratios.append(pair)
            details.append(f"| {n} | {cutoff} | {shape} | {packet} | {paired(eight, 1e6)} | "
                           f"{paired(four, 1e6)} | {paired(pair, unit='×')} |")
        wins = sum(min(pair) > 1 for pair in ratios)
        losses = sum(max(pair) < 1 for pair in ratios)
        clear = sum(min(pair) >= 1.05 for pair in ratios)
        regressions = sum(max(pair) <= 1 / 1.05 for pair in ratios)
        lines.append(f"| {n} | {cutoff} | {len(ratios)} | {wins} | {losses} | "
                     f"{len(ratios) - wins - losses} | {clear} | {regressions} | "
                     f"{paired(map(median, zip(*ratios)), unit='×')} |")
    return lines + [
        "", "| n | Minimum | Shape | Packet | Eight A / B, ms | Four A / B, ms | Speedup A / B |",
        "| ---: | ---: | --- | --- | ---: | ---: | ---: |",
        *details,
    ]


def report(meta, rows):
    """Describe the held-out experiment and preserve both orders and all regressions."""
    settings = meta["settings"]
    platform = settings["platform"]
    host = platform["native_cpu"].partition("(currently ")[-1].rstrip(").") or platform["processor"]
    grid = {(n, shape, packet): {} for n, shape, packet in product(LARGE, SHAPES, FORMATS)}
    for row in rows:
        if row["n"] in LARGE:
            options = grid[row["n"], row["shape"], row["packet"]]
            for method in METHODS:
                options[method, row["count"], row["cutoff"]] = (
                    row[f"{method}_a_ns"], row[f"{method}_b_ns"]
                )
    require(all(set(g) == set(SETTINGS) for g in grid.values()), "incomplete settings grid")
    lines = [
        "# SC48 · Held-out comparison of CPU workers", "",
        "The [SC46 measurements](052-sc46.md) led to a preselected candidate of four "
        "pooled workers with a 256-pair minimum. This confirmation changes the seed "
        "and reverses the complete case order. It compares times within SC48 only.",
        "",
        f"Revision `{meta['revision']}` on `{host}` with `{platform['os']}` "
        f"and `{settings['rustc'].splitlines()[0]}`. Each size restarts SplitMix64 at `{SEED}`. "
        "The [forward run](runs/confirmation/sc48-a/run.json) starts each pair with the pool. "
        "The [reverse run](runs/confirmation/sc48-b/run.json) reverses all 720 cases. "
        "The [complete table](confirmation.tsv) includes all 360 matched pairs in nanoseconds.",
        "",
        "Each time is the unfiltered median of ten block means from the same executable. "
        "Blocks run for at least 1 ms after a transcript check and one warm-up. "
        "Both arms request `Direct::Simd` and time claim preparation, allocation, conversion, "
        "all folds, thread creation and joins, message delivery, verification and teardown. "
        "Witness and challenge generation, independent opening evaluation and the reference "
        "transcript are outside timing. Two orders on this host describe the tested grid only.",
        "",
        *by_scans(rows), "", *absolute(grid), "", *fewer_workers(grid),
        "", "## Reproduction", "",
        "From the measured revision, build under the shared lock and record under the "
        "exclusive timing lock using fresh destinations. Run the audit from the report "
        "revision with the measured commit available.", "",
        "```sh",
        "python3 -B reports/sumcheck/review.py build replay48",
        "python3 -B reports/sumcheck/review.py run sc48-a replay48 poolconfirm/",
        "python3 -B reports/sumcheck/review.py run sc48-b replay48 poolconfirm/ --reverse",
        "python3 -B reports/sumcheck/pool_confirm.py --audit",
        "```",
    ]
    return "\n".join(lines) + "\n"


def main():
    """Write both derived files or verify that the published bytes match."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    meta, rows = load()
    for name, result in (("confirmation.tsv", table(rows)), ("confirmation.md", report(meta, rows))):
        path = OUT / name
        data = result.encode("utf-8")
        if args.audit:
            require(path.read_bytes() == data, f"stale {path}")
        else:
            path.write_bytes(data)
    print(f"SC48 verified {len(rows)} pairs, {4 * len(rows)} cases, {4 * len(rows) * BLOCKS:,} blocks")


if __name__ == "__main__":
    main()
