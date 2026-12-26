#!/usr/bin/env python3
"""Run the challenge in two mirrored orders and reduce each same-input round."""

import argparse
import csv
import hashlib
import itertools
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

RELEASE = Path(__file__).parent / "target/release"
COLUMNS = ["profile", "representation", "bits", "log_rows", "width", "shifted"]
MEDIAN = statistics.median


def demand(valid, message):
    """Stop on a malformed or incomplete comparison, even under python -O."""
    if not valid:
        raise ValueError(message)


def write_table(prefix, suffix, header, rows):
    """Write a deterministic TSV, leaving the original observations untouched."""
    with open(f"{prefix}-{suffix}.tsv", "w", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(header)
        for row in rows:
            writer.writerow(round(x, 6) if isinstance(x, float) else x for x in row)


def run(prefix, profiles, flags):
    """Launch each build once per order and keep a single header per pass."""
    prefix.parent.mkdir(parents=True, exist_ok=True)
    demand(len(profiles) == len(set(profiles)), "duplicate build name")
    demand(not set(flags).intersection({"--check", "--reverse", "--profile"}), "invalid run flags")
    binaries = {name: RELEASE / f"challenge-{name}" for name in profiles}
    write_table(prefix, "builds", ["profile", "sha256"], [
        [name, hashlib.sha256(path.read_bytes()).hexdigest()] for name, path in binaries.items()
    ])
    for side, names, order in (("a", profiles, []), ("b", reversed(profiles), ["--reverse"])):
        header = None
        with open(f"{prefix}-{side}.tsv", "w") as output:
            for name in names:
                print(f"{prefix} pass {side} build {name}", file=sys.stderr, flush=True)
                cmd = [binaries[name], "--profile", name, *order, *flags]
                result = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True)
                headline, body = result.stdout.split("\n", 1)
                if header is None:
                    header = headline
                    print(header, file=output)
                demand(header == headline and body, f"invalid output from {name}")
                output.write(body)
                output.flush()


def collect(prefix):
    """Group per-transform timings by matching input and validate both orders."""
    groups = defaultdict(lambda: defaultdict(dict))
    shapes = defaultdict(set)
    for reverse, side in enumerate(("a", "b")):
        with open(f"{prefix}-{side}.tsv", newline="") as source:
            for row in csv.DictReader(source, delimiter="\t"):
                # The initial compiler screen had only polynomial-basis cases.
                group = (row["profile"], row.get("representation", "binary"),
                         *(int(row[k]) for k in COLUMNS[2:]))
                shapes[group[0]].add(group[1:])
                trial = (reverse, int(row["round"]))
                who = (row["role"], row["runner"])
                slot = groups[group][trial]
                demand(who not in slot and int(row["reverse"]) == reverse, f"bad key {group}")
                repeat, ns = int(row["iters"]), int(row["ns"])
                expected = max(1, 65536 // (group[4] << group[3]))
                demand(repeat == expected and ns > 0, f"bad timing {group}")
                slot[who] = (int(row["position"]), ns / repeat)
    demand(groups and len(set(map(frozenset, shapes.values()))) == 1, "profile shapes differ")
    rounds = max(i for group in groups.values() for _, i in group)
    expected_trials = set(itertools.product((0, 1), range(1, rounds + 1)))
    rosters = {}
    for group, samples in groups.items():
        demand(set(samples) == expected_trials, f"missing rounds {group}")
        roster = rosters.setdefault(group[1:], set(samples[0, 1]))
        demand({("local", "kyet"), ("peer", "p3-lch"), ("peer", "p3-basis")} <= roster,
               f"missing control {group}")
        if group[1] == "binary" and group[2] == 128 and group[5] == 0:
            demand(all(("peer", f"binius-{lanes}x-10") in roster for lanes in (1, 2, 4)),
                   f"missing Binius packing {group}")
        for trial, slot in samples.items():
            demand(set(slot) == roster, f"inconsistent participants {group}")
            demand(sorted(p for p, _ in slot.values()) == list(range(len(slot))), "bad positions")
            mirror = samples[1 - trial[0], trial[1]]
            demand(all(slot[k][0] + mirror[k][0] == len(roster) - 1 for k in roster),
                   f"unbalanced order {group}")
    return groups


def reduce_tables(prefix):
    """Compute matched ratios, fastest peers and cross-profile sensitivity."""
    times, best, pairs = [], [], []
    cross = defaultdict(list)
    for group, samples in sorted(collect(prefix).items()):
        order = sorted(samples)
        runs = {who: [samples[t][who][1] for t in order] for who in samples[order[0]]}
        medians = {k: MEDIAN(v) for k, v in runs.items()}
        count = len(order)
        for key in sorted(runs):
            values = runs[key]
            times.append([*group, *key, count, medians[key],
                          MEDIAN(values[:count // 2]), MEDIAN(values[count // 2:])])
        peers = sorted(k for k in runs if k[0] == "peer")
        winner = min(peers, key=medians.get)
        for local in sorted(k for k in runs if k[0] == "local"):
            stats = {}
            for peer in peers:
                ratios = [a / b for a, b in zip(runs[peer], runs[local])]
                q1, q3 = MEDIAN(sorted(ratios)[:count // 2]), MEDIAN(sorted(ratios)[count // 2:])
                stats[peer] = [MEDIAN(ratios), q1, q3,
                               MEDIAN(ratios[:count // 2]), MEDIAN(ratios[count // 2:])]
                pairs.append([*group, local[1], peer[1], count, medians[local],
                              medians[peer], *stats[peer]])
            strict = min(peers, key=lambda k: stats[k][0])
            best.append([*group, local[1], winner[1], count, medians[local],
                         medians[winner], *stats[winner], strict[1], stats[strict][0]])
            cross[(*group[1:], local[1])].append(
                (group[0], medians[local], winner[1], medians[winner],
                 stats[winner][0], stats[strict][0])
            )

    # Minima across builds need not occur in the same process, so label these
    # comparisons separately from the paired within-build ratios.
    minima = []
    for shape, rows in sorted(cross.items()):
        local = min(rows, key=lambda x: x[1])
        peer = min(rows, key=lambda x: x[3])
        minima.append([*shape, local[0], local[1], peer[0], peer[2], peer[3],
                       peer[3] / local[1], min(x[4] for x in rows), max(x[4] for x in rows),
                       min(x[5] for x in rows)])
    write_table(prefix, "times", COLUMNS + [
        "role", "runner", "samples", "median_ns", "a_ns", "b_ns",
    ], times)
    paired = COLUMNS + ["local", "peer", "pairs", "local_ns", "peer_ns",
                        "speedup", "q1", "q3", "a_speedup", "b_speedup"]
    write_table(prefix, "pairs", paired, pairs)
    write_table(prefix, "best", paired + ["strict_peer", "strict_speedup"], best)
    write_table(prefix, "minima", COLUMNS[1:] + [
        "local", "local_profile", "local_min_ns", "peer_profile", "peer",
        "peer_min_ns", "unpaired_ratio", "lowest_paired", "highest_paired", "lowest_any_peer",
    ], minima)
    print(f"{prefix}  {len(times)} timed cases, {sum(x[8] for x in times)} samples, "
          f"{len(pairs)} comparisons, {len(minima)} shapes and algorithms")


def main():
    """Run binaries then reduce, or regenerate summaries from saved observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["run", "summarize"])
    parser.add_argument("prefix", type=Path)
    parser.add_argument("--profiles", default="thin1,thin,fat1,fat")
    args, flags = parser.parse_known_args()
    if args.command == "run":
        run(args.prefix, args.profiles.split(","), flags)
    else:
        demand(not flags, "summarize accepts no benchmark flags")
    reduce_tables(args.prefix)


if __name__ == "__main__":
    main()
