#!/usr/bin/env python3
"""Regenerate the SC46 scoped and persistent worker comparison, or verify its archive."""

import argparse
import hashlib
from itertools import product
from pathlib import Path
import re
from statistics import median
import subprocess

from review import COMMAND, FEATURES, RUNS, samples

OUT = RUNS.parent.parent
SHAPES = ("product", "cubic", "mixed", "affine", "square")
SIZES = (8, 16, 18, 20)
COUNTS = (2, 4, 8)
CUTOFFS = (256, 2048, 8192)
FORMATS = ("full", "compressed")
METHODS = ("pooled", "scoped")
RUN_IDS = ("sc46-a", "sc46-b")


def cases(reverse=False):
    """Enumerate the complete matrix in the benchmark's actual execution order."""
    methods = METHODS[::-1] if reverse else METHODS
    for n, shape, count, cutoff, packet, method in product(
        SIZES, SHAPES, COUNTS, CUTOFFS, FORMATS, methods
    ):
        yield f"pool/{shape}/{count}/{cutoff}/{packet}/{method}/{n}"


def historical_sources(revision, settings):
    """Check all manifest and benchmark hashes against the measured commit."""
    if not re.fullmatch(r"[a-f0-9]{40}", revision):
        raise ValueError("invalid measured revision")
    tree = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", revision, "Cargo.toml", "Cargo.lock",
         "crates", "benches/common"], text=True
    ).splitlines()
    sources = {p for p in tree if re.fullmatch(r"(?:benches/common|crates/[^/]+/benches)/.+\.rs", p)}
    manifests = {p for p in tree if re.fullmatch(r"(?:crates/[^/]+/)?Cargo\.toml", p)}
    if not {"crates/sumcheck/benches/review/main.rs",
            "crates/sumcheck/benches/review/pool.rs"}.issubset(sources):
        raise ValueError("missing review benchmark")
    for key, names in [("benchmark sources", sources), ("Cargo manifests", manifests),
                       ("Cargo.lock", {"Cargo.lock"})]:
        hashes = {}
        for path in sorted(names):
            contents = subprocess.check_output(["git", "show", f"{revision}:{path}"])
            hashes[path] = hashlib.sha256(contents).hexdigest()
        expected = hashes["Cargo.lock"] if key == "Cargo.lock" else hashes
        if settings[key] != expected:
            raise ValueError(f"{key} differ from {revision}")


def load():
    """Require one matched build, opposite arm order and a full set of valid raw blocks."""
    expected = list(cases())
    if len(set(expected)) != 720 or len(expected) != 720:
        raise ValueError("bad experiment definition")
    runs = []
    for reverse, name in enumerate(RUN_IDS):
        root = RUNS / name
        meta, times = samples(root)
        if (meta["name"] != name or meta["cases"] != expected or meta["command"] != COMMAND
                or meta["reverse"] is not bool(reverse) or meta["prefixes"] != "pool/"
                or not re.fullmatch(r"[a-f0-9]{64}", meta["binary"])
                or not meta["end"] > meta["start"]):
            raise ValueError(f"unexpected scope or provenance in {name}")
        # samples() checks each block's count, elapsed time, sequence and SHA.
        # Independently pin actual row order to catch a silently ignored --reverse.
        with (root / "raw.tsv").open() as stream:
            for case in cases(reverse):
                for block in range(10):
                    row = stream.readline()
                    if not row.startswith(f"{case}\t{block}\t"):
                        raise ValueError(f"{name} expected {case}, block {block}")
            if stream.read():
                raise ValueError(f"extra rows in {name}")
        runs.append((meta, times))
    (a, first), (b, second) = runs
    for key in ["revision", "binary", "build", "settings"]:
        if a[key] != b[key]:
            raise ValueError(f"unmatched {key}")
    settings = a["settings"]
    if (settings["Cargo features"] != FEATURES
            or settings["measurement options"] != dict(blocks=10, minimum_ns=1000000, warmup=1)
            or b["start"] < a["end"]):
        raise ValueError("invalid sampling settings or overlapping runs")
    historical_sources(a["revision"], settings)
    return a, first, second


def compare(first, second):
    """Pair medians by fixture without pooling the two directional samples."""
    for n, shape, count, cutoff, packet in product(SIZES, SHAPES, COUNTS, CUTOFFS, FORMATS):
        prefix = f"pool/{shape}/{count}/{cutoff}/{packet}"
        scoped = f"{prefix}/scoped/{n}"
        pooled = f"{prefix}/pooled/{n}"
        sa, pa = first[scoped], first[pooled]
        sb, pb = second[scoped], second[pooled]
        a, b = sa / pa, sb / pb
        limit = max(1, min(count, (1 << (n - 2)) // cutoff))
        shards = 1 << (limit.bit_length() - 1)
        yield dict(shape=shape, n=n, count=count, cutoff=cutoff, packet=packet, shards=shards,
                   scoped_a_ns=sa, pooled_a_ns=pa, scoped_b_ns=sb, pooled_b_ns=pb,
                   speedup_a=a, speedup_b=b,
                   winner="pool" if min(a, b) > 1 else "scoped" if max(a, b) < 1 else "split")


def table(rows):
    """Keep every paired measurement, including unsplit controls and reversals."""
    lines = ["\t".join(rows[0])]
    for row in rows:
        lines.append("\t".join(f"{x:.9f}" if isinstance(x, float) else str(x)
                               for x in row.values()))
    return "\n".join(lines) + "\n"


def summary(name, group):
    """Count wins in both orders and report the two medians of speedups."""
    a = [r["speedup_a"] for r in group]
    b = [r["speedup_b"] for r in group]
    counts = [sum(r["winner"] == key for r in group) for key in ("pool", "scoped", "split")]
    robust = sum(min(x, y) >= 1.05 for x, y in zip(a, b))
    losses = sum(max(x, y) <= 1 / 1.05 for x, y in zip(a, b))
    return (f"| {name} | {len(group)} | {counts[0]} | {counts[1]} | {counts[2]} | "
            f"{robust} | {losses} | {median(a):.3f}× / {median(b):.3f}× |")


def report(meta, rows):
    """Generate an auditable summary with both representative gains and losses."""
    platform = meta["settings"]["platform"]
    host = platform["native_cpu"].partition("(currently ")[-1].rstrip(").") or platform["processor"]
    players = [r for r in rows if r["shards"] > 1]
    controls = [r for r in rows if r["shards"] == 1]
    lines = [
        "# SC46 · Persistent worker comparisons",
        "",
        f"Measured `{meta['revision']}` with `{host}` on `{platform['os']}`.",
        "The [first run](runs/review/sc46-a/run.json) measures the pool first in every pair.",
        "The [second run](runs/review/sc46-b/run.json) measures scoped workers first.",
        "Both runs use the same release benchmark executable and fixtures.",
        "The [complete table](pool-results.tsv) lists all 360 matched pairs in nanoseconds.",
        "",
        "Each time is the median of ten block averages after one warm-up and a full transcript check.",
        "Each block runs complete proofs for at least 1 ms and includes clock polling.",
        "No observations were removed. Speedup is scoped time divided by pooled time.",
        "A win requires the same faster method in both orders. Split includes ties.",
        "The two 1.05× columns require that margin in both orders.",
        "These counts summarize the chosen grid on one host. They are not confidence intervals.",
        "",
        "| Group | Pairs | Pool wins | Scoped wins | Split | Pool ≥1.05× | Scoped ≥1.05× | Median ratios A / B |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
        summary("All", rows),
        summary("Persistent ranges", players),
        summary("No persistent ranges", controls),
    ]
    for key, labels in [("n", SIZES), ("shape", SHAPES), ("packet", FORMATS),
                        ("count", COUNTS), ("cutoff", CUTOFFS)]:
        for label in labels:
            lines.append(summary(f"{key} {label}", [r for r in rows if r[key] == label]))
    lines += [
        "",
        "Requests too small to create persistent ranges retain the existing scoped path.",
        "The first round can still use scoped workers. The other rows compare complete",
        "schedules, including the cost of splitting and joining tables.",
        "",
        "## Four workers, a 2,048-pair minimum and full messages",
        "",
        "| Inputs | Variables | Scoped A / B, ms | Pooled A / B, ms | Speedup A / B |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for r in rows:
        if r["count"] == 4 and r["cutoff"] == 2048 and r["packet"] == "full":
            lines.append(f"| {r['shape']} | {r['n']} | "
                         f"{r['scoped_a_ns']/1e6:.6f} / {r['scoped_b_ns']/1e6:.6f} | "
                         f"{r['pooled_a_ns']/1e6:.6f} / {r['pooled_b_ns']/1e6:.6f} | "
                         f"{r['speedup_a']:.3f}× / {r['speedup_b']:.3f}× |")
    lines += [
        "",
        "## Reproduction",
        "",
        "The product, cubic and square use Binary64 inputs. The mixed cubic uses",
        "F2, Binary64 and Quadratic128. The affine case scales that cubic by",
        "`1 + Y` and adds the same constant. Each size restarts SplitMix64 at",
        "`0xffc7451a8e63019b`. Witnesses, challenges, independent openings and",
        "full convolution checks are prepared outside timing. Both arms include",
        "typed SIMD preparation, allocation, conversion, all folds, worker creation",
        "and joins, message delivery, verification, opening comparison and teardown.",
        "",
        "From the measured revision, build in a clean worktree under the shared",
        "build lock. Hold the exclusive timing lock for both runs. The run IDs",
        "below require fresh local destinations. To verify the committed results",
        "run the final command on the report branch with the measured commit available.",
        "",
        "```sh",
        "python3 -B reports/sumcheck/review.py build replay46",
        "python3 -B reports/sumcheck/review.py run sc46-a replay46 pool/",
        "python3 -B reports/sumcheck/review.py run sc46-b replay46 pool/ --reverse",
        "python3 -B reports/sumcheck/pool_review.py --audit",
        "```",
    ]
    return "\n".join(lines) + "\n"


def main():
    """Write derived files by default. Audit mode only reads existing files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true")
    args = parser.parse_args()
    meta, first, second = load()
    rows = list(compare(first, second))
    for name, contents in [("pool-results.tsv", table(rows)), ("pool-results.md", report(meta, rows))]:
        path = OUT / name
        if args.audit:
            if path.read_bytes() != contents.encode():
                raise ValueError(f"stale {path}")
        else:
            path.write_bytes(contents.encode())
    print(f"SC46 verified {len(rows)} pairs, {len(first) + len(second)} cases, 14,400 blocks")


if __name__ == "__main__":
    main()
