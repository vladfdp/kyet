#!/usr/bin/env python3
"""Select the SC35 filter from SC34 or verify and summarize the resulting trials.

From the workspace root, use --filter before recording either order. The
default writes the Markdown summary. Use --audit for read-only checks.
"""

import argparse
import csv
import json
import re
from fractions import Fraction
from pathlib import Path

from sensitivity import ROOT, decision, read_samples, require
from worker_report import CASES, FOUR, GROUPS, LIMITS, SERIAL, TABLE, case, counts, fmt, mode, ratio

SUMMARY = Path("target/next/confirmation-table.md")
REPORT = ROOT / "041-sc35.md"


def ranked(method, limits, control, times):
    """Sort by the smaller paired ratio, breaking ties by ascending request label."""
    return sorted(limits, key=lambda x: (-min(ratio(control, times[x])), mode(method, x)))


def selection():
    """Choose three worker requests per family using only exported SC34 times."""
    times, controls = {}, {}
    with TABLE.open(newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            key = row["benchmark"]
            limit = (int(row["workers"]), int(row["min_pairs"]))
            require(key in CASES and key not in times
                    and key == case(row["shape"], row["method"], limit), f"bad SC34 case {key}")
            times[key] = tuple(Fraction(row[c + "_ns"]) for c in ("forward", "reverse"))
            controls[key] = tuple(Fraction(row["serial_simd_" + c + "_ns"])
                                  for c in ("forward", "reverse"))
            require(min(times[key]) > 0, f"invalid SC34 times for {key}")
    require(times.keys() == CASES, f"missing SC34 cases {sorted(CASES - times.keys())[:5]}")
    picks = {}
    for shape, method in GROUPS:
        baseline = times[case(shape, "simd", SERIAL)]
        candidates = {limit: times[case(shape, method, limit)] for limit in LIMITS}
        require(all(controls[case(shape, method, limit)] == baseline for limit in LIMITS),
                f"{shape}/{method} serial SIMD mismatch")
        picks[shape, method] = ranked(method, LIMITS[1:], baseline, candidates)[:3]
    return picks


def key(shape, method, limit):
    """Name an SC35 request on the new 20-variable fixture."""
    return f"sumcheck/confirm_grid/{shape}/{mode(method, limit)}/20"


def manifest(picks):
    """Build the exact filter in registration order, including each control once."""
    ids = []
    for shape, method in GROUPS:
        selected = {SERIAL, FOUR, *picks[shape, method]}
        ids.extend(key(shape, method, x) for x in LIMITS if x in selected)
    pattern = "^sumcheck/confirm_grid/(" + "|".join("/".join(k.split("/")[2:4]) for k in ids) + ")/20$"
    require(36 <= len(ids) == len(set(ids)) <= 45, "invalid SC35 case count")
    return pattern, set(ids)


def read(direction, pattern, ids):
    """Validate the fresh trial without using any screen timing in its ratios."""
    name = "sc35-" + direction
    record = json.loads((ROOT / "runs" / f"{name}.json").read_bytes())
    source, settings = record["source"], record["settings"]
    expected = {"forward": "confirm_grid", "reverse": "confirm_grid_rev"}[direction]
    require(record["name"] == name and record["schema_version"] == 1, f"{name} manifest")
    require(record["filter"] == pattern, f"{name} filter differs from SC34 selection")
    require(source["sumcheck"] == expected and source["status"] == ""
            and re.fullmatch("[0-9a-f]{40}", source["revision"]), f"{name} provenance")
    require(settings["Cargo features"] == ["kyet-sumcheck/parallel"], f"{name} worker feature")
    samples = read_samples(record, ids)
    return source["revision"], settings, {k: v[1] for k, v in samples.items()}


def render(picks, forward, reverse):
    """Compare fixed finalists only against controls in the same fresh recording."""
    require(forward[:2] == reverse[:2], "incompatible SC35 revisions or settings")
    body = ["| Shape | Request | SC34 rank | SC35 rank | Time ms | vs serial SIMD | vs own serial | vs own four |",
            "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    leaders = complete = pair_order = 0
    serial_by_rank = [[], [], []]
    own_by_rank = [[], [], []]
    four_by_rank = [[], [], []]
    leader_rivals = []
    for shape, method in GROUPS:
        shortlist = picks[shape, method]
        requests = list(dict.fromkeys([SERIAL, FOUR, *shortlist]))
        baseline = tuple(d[key(shape, "simd", SERIAL)] for _, _, d in (forward, reverse))
        times = {x: tuple(d[key(shape, method, x)] for _, _, d in (forward, reverse)) for x in requests}
        fresh = ranked(method, shortlist, baseline, times)
        leaders += fresh[0] == shortlist[0]
        complete += fresh == shortlist
        pair_order += sum(fresh.index(a) < fresh.index(b)
                          for i, a in enumerate(shortlist) for b in shortlist[i+1:])
        leader_rivals.extend(ratio(times[x], times[shortlist[0]]) for x in shortlist[1:])
        for limit in requests:
            serial = ratio(baseline, times[limit])
            own = ratio(times[SERIAL], times[limit])
            four = ratio(times[FOUR], times[limit])
            old_rank = new_rank = "—"
            if limit in shortlist:
                i = shortlist.index(limit)
                old_rank, new_rank = i + 1, fresh.index(limit) + 1
                serial_by_rank[i].append(serial)
                own_by_rank[i].append(own)
                if limit != FOUR:
                    four_by_rank[i].append(four)
            body.append(f"| {shape} | `{mode(method, limit)}` | {old_rank} | {new_rank} | "
                        f"{fmt(times[limit], 1_000_000)} | {fmt(serial)} | {fmt(own)} | {fmt(four)} |")

    comparisons = [
        "| SC34 rank | vs serial SIMD | vs own serial | vs own four | Excluded self-comparisons |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for rank, (serial, own, four) in enumerate(zip(serial_by_rank, own_by_rank, four_by_rank), start=1):
        comparisons.append(f"| {rank} | {counts(serial)} | {counts(own)} | {counts(four)} | {len(serial)-len(four)} |")
    all_serial = [p for row in serial_by_rank for p in row]
    all_own = [p for row in own_by_rank for p in row]
    all_four = [p for row in four_by_rank for p in row]
    comparisons.append(f"| All | {counts(all_serial)} | {counts(all_own)} | {counts(all_four)} | {27-len(all_four)} |")
    require(len(all_serial) == 27 and len(all_four) + 18 == len(forward[2]), "SC35 coverage")
    robust = sum(decision(p, True) == "G" for p in all_four)
    paragraphs = [
        "## Worker requests at 20 variables",
        f"Both orders used `{forward[0]}` with seed `0x4a98_213d_feb5_0ca7`. "
        "The [SC34 screen](workers.tsv) fixed three nonserial requests per shape and method. "
        "Each score is the smaller forward or reverse ratio to serial SIMD for that shape. "
        "Rank by decreasing score, breaking ties by ascending request name. Ratios use the "
        "exported filtered medians in nanoseconds to four decimal places, before rounding ratios.",
        "Add each family’s serial control `w01_m2048` and four-worker control `w04_m2048`. "
        f"After removing duplicates each order has {len(forward[2])} cases. Only the original "
        "three finalists receive ranks. SC35 uses its own controls in the same recording and shape. "
        "A gain requires a ratio above one in both orders. A loss requires both below one. "
        "Counts give gains / losses / splits or ties. Comparisons against four workers hold the "
        "method fixed and exclude a finalist identical to that control.",
        f"The screen leader retained first place in {leaders} of nine families. "
        f"All three ranks held in {complete} of nine. The relative order held for {pair_order} "
        "of 27 finalist pairs. Comparing each screen leader directly against each of its two "
        f"rivals gives {counts(leader_rivals)}. Against the same method’s four-worker control, "
        f"{robust} of {len(all_four)} distinct comparisons reached at least 1.05× in both orders.",
        "\n".join(comparisons),
        "The seed and size both changed. Their effects cannot be separated. A minimum of 16,384 "
        "pairs per worker now permits up to 16 workers on the first scan, up from eight. Rankings cover the "
        "shortlist only. The complete grid below tests the other requests separately. Small differences can "
        "change order with scheduling noise. These counts share fixtures and controls.",
        "Times and control-to-request ratios show forward / reverse. Values below one indicate "
        "regressions. A dash in a rank column marks a control outside the shortlist.",
        "\n".join(body),
    ]
    return "\n\n".join(paragraphs) + "\n"


def main():
    """Print the frozen filter, prepare the report, or check the published evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--filter", action="store_true", help="print the exact Criterion regex")
    action.add_argument("--audit", action="store_true", help="verify the summary in 041-sc35.md")
    args = parser.parse_args()
    picks = selection()
    pattern, ids = manifest(picks)
    if args.filter:
        print(pattern)
        return
    forward = read("forward", pattern, ids)
    reverse = read("reverse", pattern, ids)
    md = render(picks, forward, reverse)
    if args.audit:
        report = REPORT.read_text()
        require(f"Implementation `{forward[0]}`" in report, "SC35 report revision differs")
        require(report.count(md.strip()) == 1, "SC35 report must contain one complete summary")
        print("PASS SC35", len(ids), "paired cases")
    else:
        require(not SUMMARY.exists() or SUMMARY.read_bytes() == md.encode(), f"existing file differs {SUMMARY}")
        if not SUMMARY.exists():
            SUMMARY.parent.mkdir(parents=True, exist_ok=True)
            SUMMARY.write_bytes(md.encode())
        print("Prepared", SUMMARY)


if __name__ == "__main__":
    main()
