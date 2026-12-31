#!/usr/bin/env python3
"""Verify the frozen review measurements using only the Python standard library."""

import argparse
import csv
import hashlib
import json
import re
import shlex
import statistics
from pathlib import Path

HERE = Path(__file__).resolve().parent
REVISION = "decfd7104923b4f6349e72f005dcb94427adeb53"
METADATA_SHA256 = "d8479fc89ffeb6d54b0a8d8be1f56f4a3ff786007b16f3dd43bf2a68db599c01"


def check(ok, label):
    """Stop at a missing or inconsistent record, even under python -O."""
    if not ok:
        raise ValueError(label)


def digest(data):
    """Hash the unmodified byte sequence of a record."""
    return hashlib.sha256(data).hexdigest()


def read_tsv(name):
    """Return all tab-separated data rows in recording order."""
    with (HERE / name).open(newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def criterion(meta, raw):
    """Rebuild all 16 run.json byte streams and recompute their medians."""
    runs = meta["runs"]
    check(len(runs) == 16 and meta["status"] == "", "run count or dirty tree")
    samples = [{} for _ in runs]
    medians = [{} for _ in runs]
    rows = read_tsv("criterion.tsv")
    check(len(rows) == 102, "case count")
    for row in rows:
        index, key = int(row["run"]), row["benchmark"]
        check(0 <= index < 16 and key not in samples[index], key)
        check(re.fullmatch(runs[index]["filter"], key), key)
        count = int(row["iterations_per_batch"])
        elapsed = list(map(int, row["elapsed_ns_by_batch"].split(",")))
        check(len(elapsed) == 15 and min(elapsed) > 0 and count > 0, key)
        samples[index][key] = {
            "iters": [float(count)] * 15,
            "times": list(map(float, elapsed)),
            "sampling_mode": "Flat",
            "throughput": {"Elements": 1 << int(key.split("/")[-1])},
        }
        costs = [ns / count for ns in elapsed]
        a, _, b = statistics.quantiles(costs, n=4, method="inclusive")
        kept = [v for v in costs if a - 3 * (b - a) <= v <= b + 3 * (b - a)]
        center = statistics.median(kept)
        check(row["raw_ns"] == f"{statistics.median(costs):.4f}", key)
        check(row["filtered_ns"] == f"{center:.4f}" and int(row["kept"]) == len(kept), key)
        medians[index][key.removeprefix("sumcheck/").removeprefix("claimscan_")] = center
    for i, run in enumerate(runs):
        name = f"review4-{i}"
        check(run["name"] == name, name)
        record = {
            "name": name, "schema_version": 1, "filter": run["filter"],
            "samples": samples[i],
            "settings": {**meta["settings"], "Cargo features": run["features"]},
            "source": {"revision": REVISION, "status": "", "sumcheck": run["mode"]},
        }
        data = (json.dumps(record, sort_keys=True, indent=2) + "\n").encode()
        check(digest(data) == run["sha256"], name)
        if raw:
            check(data == (raw / name / "run.json").read_bytes(), name)
    return medians


def dead(meta, raw):
    """Check all six alternating repeats, then normalize by proof count."""
    rows = read_tsv("dead.tsv")
    check(len(rows) == 18, "probe length")
    costs = [[], [], []]
    for i, row in enumerate(rows):
        rep, mode, count, elapsed = map(int, row.values())
        check(rep == i // 3 and mode == (i % 3 if rep % 2 == 0 else 2 - i % 3), row)
        check(count == (1 if mode == 0 else 256) and elapsed > 0, row)
        costs[mode].append(elapsed / count)
    if raw:
        data = (raw / "review4-dead" / "measurement.json").read_bytes()
        check(digest(data) == meta["dead"]["source_sha256"], "original probe")
        probe = json.loads(data)
        check(probe["raw"].replace(",", "\t") == (HERE / "dead.tsv").read_text(), "dead.tsv")
        check(probe["source"] == (HERE / "dead.rs").read_text(), "dead.rs")
    return [statistics.median(values) for values in costs]


def comparisons(m, probe):
    """Recreate paired medians and forward/reverse ratios for the review table."""
    a, b, c = probe
    yield f"| Unused gates, automatic / scheduled | {a/1e3:.3f} | {b/1e3:.3f} | {a/b:.3f}× |"
    yield f"| Unused gates, automatic / compact | {a/1e3:.3f} | {c/1e3:.3f} | {a/c:.3f}× |"
    for indices in [(1, 0, 6, 7), (2, 3, 5, 4)]:
        keys = sorted(m[indices[0]])
        check(all(sorted(m[i]) == keys for i in indices), "unmatched cases")
        for key in keys:
            yield pair(key, *(m[i][key] for i in indices))
    for label, indices in [("serial / generic4", (8, 9, 15, 14)),
                           ("serial / SIMD4", (8, 10, 15, 13))]:
        yield pair(label, *(m[i]["scale_cubic/total/20"] for i in indices))
    for stage in ("claim", "total"):
        yield pair(f"offset / plain {stage}", *(
            m[i][f"{shape}/{stage}/18"] for i in [11, 12] for shape in ["constant", "mixed"]
        ))


def pair(label, a, b, c, d):
    """Show timings in µs, with both orderings reported separately."""
    return (f"| {label} | {a/1e3:.3f} / {c/1e3:.3f} | {b/1e3:.3f} / {d/1e3:.3f} "
            f"| {a/b:.3f}× / {c/d:.3f}× |")


def main():
    """Verify local evidence and optionally show commands or compare original records."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raw", type=Path, help="directory containing review4-* runs")
    parser.add_argument("--commands", action="store_true", help="print replay commands only")
    args = parser.parse_args()
    data = (HERE / "metadata.json").read_bytes()
    check(digest(data) == METADATA_SHA256, "metadata checksum")
    meta = json.loads(data)
    check(meta["revision"] == meta["dead"]["revision"] == REVISION, "wrong revision")
    for name, checksum in meta["sha256"].items():
        check(digest((HERE / name).read_bytes()) == checksum, name)
    table = list(comparisons(criterion(meta, args.raw), dead(meta, args.raw)))
    lines = (HERE / "review.md").read_text().splitlines()
    check([s for s in lines if s.startswith("| ")][2:] == table, "report table")
    if args.commands:
        for i, run in enumerate(meta["runs"]):
            cmd = ["python3", "-B", "benches/record.py", "--run", f"replay-review4-{i}"]
            for feature in run["features"]:
                cmd += ["--features", feature]
            cmd += ["--filter", run["filter"]]
            for flag, value in meta["settings"]["measurement options"].items():
                cmd += ["--" + flag, str(value)]
            print(f"CARGO_NET_OFFLINE=true KYET_SUMCHECK={run['mode']} {shlex.join(cmd)}")
    else:
        print("PASS", REVISION, "16 Criterion runs, 102 cases, 1530 batches, 18 probe blocks")


if __name__ == "__main__":
    main()
