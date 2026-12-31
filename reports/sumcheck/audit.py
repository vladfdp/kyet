#!/usr/bin/env python3
"""Check sumcheck benchmark tables against the committed samples and implementation.

From the workspace root use Python 3.10+ and Git with the implementation history.
The default reads only Git objects. Add --raw on the measuring host to compare
the original Criterion batches, snapshots and run order. No timings are rerun.
The checks cover the numbered observation tables, leaving prose for review.
"""

import argparse
import csv
import hashlib
import io
import json
import math
import re
import shlex
import subprocess
from collections import Counter
from functools import cache
from pathlib import Path
from statistics import median

ROOT = "reports/sumcheck"
RAW = Path("target/bench-runs")


def check(ok, *details):
    """Report the affected run or observation when an invariant fails."""
    if not ok:
        raise ValueError(" ".join(map(str, details)))


def git(*args):
    """Read Git objects without checking out the selected revision."""
    return subprocess.check_output(["git", *args])


def read(rev, path):
    """Read one file exactly as stored at a revision."""
    return git("show", f"{rev}:{path}")


@cache
def definitions(rev):
    """Hash the harness, manifests and dependency lock at the measured revision."""
    paths = git("ls-tree", "-r", "--name-only", rev).decode().splitlines()

    def digests(pattern):
        """Hash complete file contents for all paths matching a definition."""
        return {p: hashlib.sha256(read(rev, p)).hexdigest() for p in paths if re.fullmatch(pattern, p)}

    return {
        "benchmark sources": digests(r"(?:benches/common|crates/[^/]+/benches)/.+\.rs"),
        "Cargo manifests": digests(r"(?:crates/[^/]+/)?Cargo\.toml"),
        "Cargo.lock": digests(r"Cargo\.lock")["Cargo.lock"],
    }


def raw_check(run):
    """Check the local snapshot and every original Criterion sample by full ID."""
    folder = RAW / run["name"]
    check(json.loads((folder / "run.json").read_bytes()) == run, folder, "snapshot differs")
    native = {}
    for path in (folder / "criterion").rglob("new/sample.json"):
        meta = json.loads(path.with_name("benchmark.json").read_bytes())
        key = meta["full_id"]
        check(key not in native, folder, key, "duplicate case")
        native[key] = dict(json.loads(path.read_bytes()), throughput=meta["throughput"])
    check(native == run["samples"], folder, "Criterion batches differ")


def summarize(sample, count, label):
    """Recompute medians after dividing batch durations by iteration counts."""
    times, iters = sample["times"], sample["iters"]
    check(len(times) == len(iters) == count, label, "sample count")
    check(sample["sampling_mode"] == "Flat" and len(set(iters)) == 1, label, "sampling")
    check(all(math.isfinite(x) and x > 0 for x in times + iters), label, "invalid batch")
    values = sorted(t / n for t, n in zip(times, iters))

    def quartile(q):
        """Interpolate the inclusive quartile on sorted iteration times."""
        i, r = divmod((count - 1) * q, 4)
        return (values[i] * (4 - r) + values[i + 1] * r) / 4

    lo, hi = quartile(1), quartile(3)
    margin = (hi - lo) * 3
    kept = [v for v in values if lo - margin <= v <= hi + margin]
    return median(values), median(kept), len(kept), count, hi - lo


def number(display, exact, label, slack=0):
    """Check published decimal precision, including a possible earlier TSV rounding."""
    value = display.rstrip("×").replace(",", "")
    places = len(value.partition(".")[2])
    check(abs(float(value) - exact) <= .5000001 * 10**(-places) + slack,
          label, "published", display, "expected", exact)


def option(command, flag):
    """Read a documented argument without executing any report command."""
    return command[command.index(flag) + 1]


def verify_run(tip, name, rev, command, raw):
    """Match recorded inputs, sampling flags and each TSV row to the committed data."""
    prefix = f"{ROOT}/runs/{name}"
    run = json.loads(read(tip, prefix + ".json"))
    check(run["name"] == name and run["schema_version"] == 1, name, "name or schema")
    src, settings, samples = run["source"], run["settings"], run["samples"]
    check(src["status"] == "" and src["revision"] == rev, name, "source revision or status")
    for key, expected in definitions(rev).items():
        check(settings[key] == expected, name, key, "definition mismatch")
    check(command[0] == "KYET_SUMCHECK=" + src.get("sumcheck", "reference"), name, "variant")
    check(option(command, "--filter") == run["filter"], name, "filter")
    for key, value in settings["measurement options"].items():
        check(float(option(command, "--" + key)) == value, name, key)
    if raw:
        raw_check(run)

    tsv = io.StringIO(read(tip, prefix + ".tsv").decode())
    rows = list(csv.DictReader(tsv, delimiter="\t"))
    check([r["benchmark"] for r in rows] == sorted(samples), name, "TSV case list")
    stats = {}
    for row in rows:
        key = row["benchmark"]
        sample = samples[key]
        label = f"{name} {key}"
        check(re.search(run["filter"], key), label, "outside filter")
        stats[key] = summarize(sample, settings["measurement options"]["sample-size"], label)
        center, filtered, kept, count, _ = stats[key]
        number(row["raw_ns"], center, label)
        number(row["filtered_ns"], filtered, label)
        check(int(row["kept"]) == kept and int(row["total"]) == count, label, "retained count")
        (unit, units), = sample["throughput"].items()
        check(unit.lower() == row["unit"], label, "unit")
        number(row["ns_per_unit"], filtered / units, label)
    return run, stats


def comparisons(text, runs):
    """Derive comparable rows from the declared left and right runs in either order."""
    expected = set()
    for line in text.splitlines():
        if not line.startswith("python3 benches/report.py --run ") or "--against" not in line:
            continue
        command = shlex.split(line)
        a, b = option(command, "--against"), option(command, "--run")
        pattern = option(command, "--filter") if "--filter" in command else "."
        check(runs[a]["settings"] == runs[b]["settings"], a, b, "paired settings")
        x, y = runs[a]["samples"], runs[b]["samples"]
        left, right = [{k for k in s if re.search(pattern, k)} for s in (x, y)]
        check(left and left == right, a, b, "case sets", left ^ right)
        for key in left:
            check(x[key]["throughput"] == y[key]["throughput"], a, b, key, "throughput")
            expected.add((a, b, key))
    if not expected:
        first = next(iter(runs))
        # The SC17 matrix and both directions are independently
        # verified by search_report.py. The main table prints controls.
        return {(first, None, key) for key in runs[first]["samples"]
                if first != "sc17-forward" or "/mask000/" in key}
    return expected


def observations(text, runs, stats):
    """Verify all Markdown times, retained counts and baseline/candidate ratios."""
    missing = comparisons(text, runs)
    size = len(missing)
    for line in text.split("## All observations", 1)[1].splitlines():
        if not line.startswith("| ") or line.startswith(("| Trial ", "| Case ", "| ---")):
            continue
        cells = [x.strip() for x in line.strip("|").split("|")]
        if " → " in cells[0]:
            names, short, before, after, ratio = cells
            a, b = names.split(" → ")
        else:
            short, filtered, original, retained = cells
            a, b = next(iter(runs)), None
        key = short if short in stats[a] else "sumcheck/" + short
        triple = (a, b, key)
        check(triple in missing, "unexpected or duplicate observation", triple)
        missing.remove(triple)
        x, y, kept, count, _ = stats[a][key]
        # The TSV rounds to four decimal places in nanoseconds.
        if b:
            z = stats[b][key][1]
            number(before, y / 1000, triple, 5.1e-8)
            number(after, z / 1000, triple, 5.1e-8)
            number(ratio, y / z, triple, (1 + y / z) * 5.1e-5 / z)
        else:
            number(filtered, y / 1000, triple, 5.1e-8)
            number(original, x / 1000, triple, 5.1e-8)
            check(retained == f"{kept}/{count}", key, "retained count")
    check(not missing, "missing observations", missing)
    return size


def verify_report(tip, path, text, raw):
    """Check the pinned implementation, run links, optional timestamps and tables."""
    rev = re.search("Implementation \x60([0-9a-f]{40})\x60", text).group(1)
    check(git("merge-base", rev, tip).decode().strip() == rev, path, "unrelated revision")
    runs, stats = {}, {}
    for line in text.splitlines():
        if "python3 benches/record.py --run " not in line:
            continue
        command = shlex.split(line)
        name = option(command, "--run")
        check(re.fullmatch(r"[\w.-]+", name) and name not in runs, path, "run name", name)
        runs[name], stats[name] = verify_run(tip, name, rev, command, raw)
        link = f"[{name}](runs/{name}.json) ({len(stats[name])} case"
        check(link in text and f"(runs/{name}.tsv)" in text, name, "run links or case count")
    if raw:
        stamps = [(RAW / n / "run.json").stat().st_mtime_ns for n in runs]
        check(stamps == sorted(stamps), path, "snapshot timestamps differ from command order")
    if "sc02-base" in stats:
        noisy = {k for k, row in stats["sc02-base"].items() if row[4] > row[0] * .1}
        check(noisy == stats["sc02-noise"].keys(), path, "noise repeats")
    checked = observations(text, runs, stats)
    cases = sum(len(s) for s in stats.values())
    samples = sum(row[3] for s in stats.values() for row in s.values())
    print(path, rev[:10], cases, "case rows,", samples, "samples,", checked, "observations")
    return set(runs), Counter(cases=cases, samples=samples, observations=checked)


def main():
    """Audit the selected revision from the workspace root."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rev", default="HEAD", help="published report revision")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--compact-only", action="store_false", dest="raw", help="Git data only (default)")
    modes.add_argument("--raw", action="store_true", help="also check target/bench-runs")
    parser.set_defaults(raw=False)
    args = parser.parse_args()
    tip = git("rev-parse", "--verify", "--end-of-options", args.rev + "^{commit}").decode().strip()
    tree = git("ls-tree", "-r", "--name-only", tip, ROOT).decode().splitlines()
    names, totals = set(), Counter()
    for path in sorted(tree):
        if re.fullmatch(ROOT + r"/\d{3}-[^/]+\.md", path):
            text = read(tip, path).decode()
            if "python3 benches/record.py --run " in text:
                runs, counts = verify_report(tip, path, text, args.raw)
                names.update(runs)
                totals.update(counts)
    # Separate audit tools cover review, generic controls, pool confirmation and circuits.
    files = {p for p in tree if p.startswith(ROOT + "/runs/")
             and not p.startswith(tuple(ROOT + "/runs/" + group + "/"
                                      for group in ("review", "generic", "confirmation", "circuits")))
             and p.endswith((".tsv", ".json"))}
    expected = {f"{ROOT}/runs/{n}.{ext}" for n in names for ext in ("json", "tsv")}
    check(names and files == expected, "unlinked or missing run files", files ^ expected)
    print("PASS", tip[:12], len(names), "runs", dict(totals))


if __name__ == "__main__":
    main()
