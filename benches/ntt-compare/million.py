#!/usr/bin/env python3
"""Measure same-input rounds, then verify both orders and select peer schedules."""

import argparse
import csv
from collections import defaultdict
import hashlib
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

RELEASE = Path(os.environ.get("CARGO_TARGET_DIR", Path(__file__).parent / "target")) / "release"
COLUMNS = ["profile", "workers", "bits", "direction"]
median = statistics.median


def demand(valid, error):
    """Stop on invalid timing records, even with Python optimizations enabled."""
    if not valid:
        raise ValueError(error)


def records(prefix, tag):
    """Read one stage of the experiment."""
    with open(f"{prefix}-{tag}.tsv", newline="") as src:
        return list(csv.DictReader(src, delimiter="\t"))


def save(prefix, tag, titles, rows):
    """Write all values with deterministic line endings."""
    with open(f"{prefix}-{tag}.tsv", "w", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(titles)
        for row in rows:
            writer.writerow(round(x, 6) if isinstance(x, float) else x for x in row)


def run(opt, flags):
    """Run each binary in both orders and retain every raw observation."""
    opt.prefix.parent.mkdir(parents=True, exist_ok=True)
    profiles = opt.profiles.split(",")
    demand(len(set(profiles)) == len(profiles), "duplicate profile")
    demand(not set(flags).intersection({"--check", "--reverse", "--profile"}), "invalid run flag")
    bins = {p: RELEASE / f"million-{opt.mode}-{p}" for p in profiles}
    save(opt.prefix, "builds", ["profile", "mode", "sha256"], [
        [p, opt.mode, hashlib.sha256(path.read_bytes()).hexdigest()] for p, path in bins.items()
    ])
    for side, order, extra in (("a", profiles, []), ("b", profiles[::-1], ["--reverse"])):
        header = None
        with open(f"{opt.prefix}-{side}.tsv", "w") as out:
            for name in order:
                print(time.strftime("%H:%M:%S", time.gmtime()), opt.prefix, side, name,
                      file=sys.stderr, flush=True)
                cmd = [bins[name], "--profile", name, *flags, *extra]
                result = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True)
                title, rows = result.stdout.split("\n", 1)
                if header is None:
                    print(title, file=out)
                    header = title
                demand(header == title and rows, "incomplete output")
                out.write(rows)
                out.flush()


def collect(prefix):
    """Check that every paired ratio will use the same input and opposite runner positions."""
    profiles = [r["profile"] for r in records(prefix, "builds")]
    groups = defaultdict(lambda: defaultdict(dict))
    shapes = defaultdict(set)
    for rev, side in enumerate(("a", "b")):
        data = records(prefix, side)
        demand(list(dict.fromkeys(r["profile"] for r in data)) == profiles[::1-2*rev],
               "wrong profile order")
        for r in data:
            group = r["profile"], int(r["workers"]), int(r["bits"]), r["direction"]
            trial = rev, int(r["round"])
            key = r["role"], r["runner"]
            pos, ns = int(r["position"]), int(r["ns"])
            slot = groups[group][trial]
            demand(key not in slot and int(r["reverse"]) == rev and ns > 0, f"invalid row {r}")
            slot[key] = (pos, ns)
            shapes[group[0]].add(group[1:])
    demand(len(set(map(frozenset, shapes.values()))) == 1, "profile shapes differ")
    rounds = max(i for group in groups.values() for _, i in group)
    rosters = {}
    for group, samples in groups.items():
        demand(set(samples) == {(side, i) for side in [0, 1] for i in range(1, rounds + 1)},
               f"missing samples {group}")
        roster = rosters.setdefault(group[1:], set(samples[0, 1]))
        demand({("peer", "p3-lch"), ("peer", "p3-basis")} <= roster, "missing Plonky3")
        demand(any(role == "local" for role, _ in roster), "missing local benchmarks")
        if group[2:] == (128, "forward"):
            demand(any(name.startswith("binius-") for _, name in roster), "missing Binius64")
        for (side, i), rows in samples.items():
            demand(set(rows) == roster, f"runner set differs {group}")
            demand(sorted(p for p, _ in rows.values()) == list(range(len(roster))), "bad position")
            mirror = samples[1-side, i]
            demand(all(rows[k][0] + mirror[k][0] == len(roster)-1 for k in roster),
                   f"unbalanced order {group}")
    return groups


def paired_ratios(baseline, candidate):
    """Return the paired median, quartiles and medians of both orders."""
    ratios = [a / b for a, b in zip(baseline, candidate)]
    half = len(ratios) // 2
    ordered = sorted(ratios)
    return [median(ratios), median(ordered[:half]), median(ordered[half:]),
            median(ratios[:half]), median(ratios[half:])]


def summarize(prefix):
    """Compute median paired ratios, cross-build minima and fastest worker choices."""
    timings, paired, best, internal = [], [], [], []
    choices = defaultdict(list)
    for group, samples in sorted(collect(prefix).items()):
        order = sorted(samples)
        runs = {k: [samples[t][k][1] for t in order] for k in samples[order[0]]}
        n = len(order)
        h = n // 2
        times = {k: median(v) for k, v in runs.items()}
        for k in sorted(runs):
            timings.append([*group, *k, n, times[k], median(runs[k][:h]), median(runs[k][h:])])
        peers = sorted(k for k in runs if k[0] == "peer")
        winner = min(peers, key=times.get)
        locals_here = sorted(k for k in runs if k[0] == "local")
        if len(locals_here) == 2:
            ordinary, prepared = locals_here
            demand("radix4" in prepared[1] and "radix4" not in ordinary[1], "unexpected local plan")
            internal.append([*group, ordinary[1], prepared[1], n, times[ordinary], times[prepared],
                             *paired_ratios(runs[ordinary], runs[prepared])])
        for local in locals_here:
            rows = {}
            for peer in peers:
                rows[peer] = [*group, local[1], peer[1], n, times[local], times[peer],
                              *paired_ratios(runs[peer], runs[local])]
                paired.append(rows[peer])
            strict = min(peers, key=lambda p: rows[p][9])
            best.append([*rows[winner], strict[1], rows[strict][9]])
            choices[(*group[1:], local[1])].append(
                (group[0], times[local], winner[1], times[winner], rows[winner][9], rows[strict][9])
            )
    minima = []
    for shape, builds in sorted(choices.items()):
        local = min(builds, key=lambda x: x[1])
        peer = min(builds, key=lambda x: x[3])
        minima.append([*shape, local[0], local[1], peer[0], peer[2], peer[3], peer[3] / local[1],
                       min(b[4] for b in builds), max(b[4] for b in builds), min(b[5] for b in builds)])
    overall = []
    for bits, direction in sorted({tuple(r[2:4]) for r in timings}):
        rows = [r for r in timings if r[2:4] == [bits, direction]]
        winner = lambda role: min((r for r in rows if r[4] == role), key=lambda r: r[7])
        local, peer = winner("local"), winner("peer")
        overall.append([bits, direction, local[0], local[1], local[5], local[7],
                        peer[0], peer[1], peer[5], peer[7], peer[7]/local[7]])
    save(prefix, "times", COLUMNS + ["role", "runner", "samples", "median_ns", "a_ns", "b_ns"], timings)
    stats = ["speedup", "q1", "q3", "a_speedup", "b_speedup"]
    if internal:
        names = ["ordinary", "prepared", "pairs", "ordinary_ns", "prepared_ns"]
        save(prefix, "internal", COLUMNS + names + stats, internal)
    columns = COLUMNS + ["local", "peer", "pairs", "local_ns", "peer_ns"] + stats
    save(prefix, "pairs", columns, paired)
    save(prefix, "best", columns + ["strict_peer","strict_speedup"], best)
    save(prefix, "minima", COLUMNS[1:] + [
        "local", "local_profile", "local_ns", "peer_profile", "peer", "peer_ns", "unpaired_ratio",
        "min_paired", "max_paired", "lowest_any_peer",
    ], minima)
    save(prefix, "overall", ["bits","direction","local_profile","local_workers","local","local_ns",
                             "peer_profile","peer_workers","peer","peer_ns","unpaired_ratio"], overall)
    print(f"{prefix}  {len(timings)} runner cases, {sum(r[6] for r in timings)} samples, "
          f"{len(paired)} pairings", flush=True)


def shortlist(prefix, refine=False):
    """Keep the fastest of each context and packing, plus standard schedule controls."""
    grouped = defaultdict(dict)
    for r in records(prefix, "times"):
        if r["runner"].startswith("binius-") and r["direction"] == "forward":
            workers = int(r["workers"])
            grouped[workers, r["profile"]][r["runner"]] = float(r["median_ns"])
    choices = set()
    winners = {}
    generic = {}
    for (workers, _), runs in grouped.items():
        for context in ("generic", "prefix"):
            for width in (1, 2, 4):
                tag = f"binius-{context}-{width}x-"
                fast = min((n for n in runs if n.startswith(tag)), key=runs.get)
                choices.add((workers, fast))
                standard = tag + f"c10-s{(workers-1).bit_length()}"
                if standard in runs and context == "generic":
                    choices.add((workers, standard))
                key = workers, context
                candidate = runs[fast], fast
                if key not in winners or candidate < winners[key]:
                    winners[key] = candidate
                packing = workers, width
                if context == "generic" and (packing not in generic or candidate < generic[packing]):
                    generic[packing] = candidate
    demand(choices, "no Binius schedules")
    if refine:
        # Test nearby base cases and push beyond the initial upper share count.
        for (workers, _), (_, name) in winners.items():
            if workers == 1:
                continue
            tag, cut, share = name.rsplit("-", 2)
            for other in (8, 11):
                choices.add((workers, f"{tag}-c{other}-{share}"))
            for other in (6, 7):
                choices.add((workers, f"{tag}-{cut}-s{other}"))
        # Compare the split twiddle adapter with the strongest matching
        # unmodified upstream schedule of each packing and worker count.
        for (workers, _), (_, name) in generic.items():
            choices.add((workers, name.replace("-generic-", "-split-")))
    suffix = "finalists" if refine else "leaders"
    with open(f"{prefix}-{suffix}.tsv", "w") as out:
        for workers, name in sorted(choices):
            print(workers, name, sep="\t", file=out)
    print(f"{prefix}  {len(choices)} shortlisted schedules", flush=True)


def main():
    """Run, recheck, or prepare a shortlist of external schedules."""
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("command", choices=["run", "summarize", "shortlist", "refine"])
    parser.add_argument("prefix", type=Path)
    parser.add_argument("--profiles", default="thin1,fat1,thin,fat")
    parser.add_argument("--mode", choices=["serial", "parallel"], default="serial")
    opt, flags = parser.parse_known_args()
    if opt.command == "run":
        run(opt, flags)
    else:
        demand(not flags, "unexpected flags")
    if opt.command in ("shortlist", "refine"):
        shortlist(opt.prefix, refine=opt.command == "refine")
    else:
        summarize(opt.prefix)


if __name__ == "__main__":
    main()
