#!/usr/bin/env python3
"""Check archived two-order Criterion comparisons from the workspace root.

Run with --stage 27 28 to read only completed stages. The default checks
all five. Use --cases for the ratios and decisions behind each subtotal.
This is descriptive sensitivity analysis of deterministic fixtures. Two
orders do not establish independent replicates or confidence bounds.
"""

import argparse
import csv
import json
import math
import re
import shlex
import statistics
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path

ROOT = Path("reports/sumcheck")
BATCH = ("serial", "batch", "factored_batch", "dots")
MODES = {
    27: "partscan1 partscan2 partscan4 partscan8 partscan4_fine partscan4_coarse",
    28: "reference direct_sum " + " ".join(f"{m} {m}_direct_sum" for m in BATCH),
    29: "reference default prepared scale_simd scale_threads4 scale_threads8 scale_generic4",
    32: "reference default with_claim prepared",
    33: ("reference prepared scale_simd scale_threads4 scale_threads8 scale_masks3 scale_masks4 "
         "scale_masks3_threads4 scale_masks3_threads8 scale_masks4_threads4 scale_masks4_threads8"),
}
SHAPES = ("linear holdout extension degree0 product square shared_square cubic factored "
          "shared expanded unused degree8 flat mixed mixed10 permuted constant")
HEADER = "benchmark raw_ns filtered_ns kept total ns_per_unit unit".split()


def require(condition, message):
    """Report the first incompatible input without relying on assertions."""
    if not condition:
        raise ValueError(message)


def catalog(stage, mode):
    """Enumerate expected IDs independently of the archived filters and samples."""
    def grid(prefix, shapes, phases, sizes):
        """Expand a complete fixture grid."""
        return {f"sumcheck/{prefix}{s}/{p}/{n}" for s in shapes.split()
                for p in phases.split() for n in sizes}

    if stage == 27:
        return grid("partscan_", "product cubic mixed extension", "prepare supplied", (12, 16, 18))
    if stage == 28:
        singles = "product square cubic mixed permuted extension constant"
        ids = grid("claimscan_", singles, "claim total", (8, 12, 16, 18))
        batch = grid("claimbatch_", "shared disjoint", "total", (8, 12, 16, 18))
        if mode == "reference":
            return ids | batch
        return ids if mode == "direct_sum" else batch
    if stage == 29:
        return grid("scale_", "product cubic mixed extension mixed10", "total", (16, 18, 20))
    if stage == 32:
        phases = "total" if mode == "prepared" else "total supplied"
        return grid("", SHAPES, phases, (8, 12, 16)) | grid("", "mixed10", phases, (18,))
    return grid("scale_", "mixed mixed10", "total", (8, 12, 16, 18, 20))


def manifest(stage):
    """Read the recorded order from the report without executing its commands."""
    reports = list(ROOT.glob(f"*-sc{stage}.md"))
    require(len(reports) == 1, f"expected one *-sc{stage}.md report")
    body = reports[0].read_text()
    revision, = re.findall(r"^Implementation `([0-9a-f]{40})", body, re.MULTILINE)
    entries = []
    for line in body.splitlines():
        if line.startswith("KYET_SUMCHECK=") and "benches/record.py" in line:
            args = shlex.split(line)
            mode = args[0].split("=", 1)[1]
            name = args[args.index("--run") + 1]
            pattern = args[args.index("--filter") + 1]
            require(re.fullmatch(f"sc{stage}-[a-z0-9_-]+", name), f"unexpected run {name}")
            entries.append((mode, name, pattern))
    names = {name for _, name, _ in entries}
    modes = [m for m, _, _ in entries]
    n = len(MODES[stage].split())
    require(len(names) == len(entries) == 2 * n and set(modes) == set(MODES[stage].split())
            and modes[:n] == modes[n:][::-1], f"{reports[0]} needs two mirrored series")
    for ext in ("json", "tsv"):
        actual = {p.stem for p in (ROOT / "runs").glob(f"sc{stage}-*.{ext}")}
        require(names == actual, f"{ext} run mismatch {sorted(names ^ actual)}")
    return revision, entries


def verify_row(row, sample, count):
    """Check all TSV cells using per-iteration times and inclusive outer Tukey fences."""
    key = row[0]
    elements = 1 << int(key.split("/")[-1])
    iters, times = sample["iters"], sample["times"]
    require(sample["sampling_mode"] == "Flat" and sample["throughput"] == {"Elements": elements}
            and len(iters) == len(times) == count >= 10 and len(set(iters)) == 1
            and all(math.isfinite(x) and x > 0 for x in iters + times)
            and int(iters[0]) == iters[0], f"incompatible samples for {key}")
    values = [t / i for t, i in zip(times, iters)]
    q1, _, q3 = statistics.quantiles(values, method="inclusive")
    fence = 3 * (q3 - q1)
    kept = [v for v in values if q1 - fence <= v <= q3 + fence]
    raw, filtered = statistics.median(values), statistics.median(kept)
    require(row[1:] == [f"{raw:.4f}", f"{filtered:.4f}", str(len(kept)), str(count),
                        f"{filtered / elements:.4f}", "elements"], f"TSV disagrees with JSON for {key}")
    return Fraction(row[1]), Fraction(row[2])


def read_samples(record, ids):
    """Match expected benchmark IDs to every row in the exported TSV and JSON."""
    name, pattern = record["name"], record["filter"]
    base = ROOT / "runs" / name
    samples = record["samples"]
    require(ids == samples.keys() and all(re.search(pattern, k) for k in ids),
            f"{name} coverage mismatch {sorted(ids ^ samples.keys())[:5]}")
    count = record["settings"]["measurement options"]["sample-size"]
    rows = {}
    with base.with_suffix(".tsv").open(newline="") as f:
        reader = csv.reader(f, delimiter="\t")
        require(next(reader, None) == HEADER, f"unexpected header in {name}")
        for row in reader:
            require(row and row[0] in ids and row[0] not in rows, f"{name} unexpected row {row}")
            rows[row[0]] = verify_row(row, samples[row[0]], count)
    require(rows.keys() == ids, f"{name} missing rows {sorted(ids - rows.keys())[:5]}")
    return rows


def read_stage(stage):
    """Load both orders only after checking coverage, revision and identical settings."""
    revision, entries = manifest(stage)
    settings = None
    data = defaultdict(list)
    for mode, name, pattern in entries:
        base = ROOT / "runs" / name
        record = json.loads(base.with_suffix(".json").read_text())
        require(record["name"] == name and record["schema_version"] == 1 and record["filter"] == pattern
                and record["source"] == {"sumcheck": mode, "revision": revision, "status": ""},
                f"incompatible provenance for {name}")
        if settings is None:
            settings = record["settings"]
            features = ["kyet-sumcheck/parallel"] if stage in (27, 29, 33) else []
            require(settings["Cargo features"] == features, f"unexpected features for {name}")
        require(record["settings"] == settings, f"mismatched settings for {name}")
        ids = catalog(stage, mode)
        data[mode].append(read_samples(record, ids))
    return revision, data


def contrasts(stage):
    """Select matched controls, including fixed worker counts for both mask delays."""
    modes = MODES[stage].split()
    if stage != 33:
        for mode in modes[1:]:
            yield modes[0], mode
    if stage == 27:
        for mode in modes[-2:]:
            yield "partscan4", mode
    elif stage == 28:
        for mode in BATCH:
            yield mode, mode + "_direct_sum"
        for mode in BATCH[1:]:
            for suffix in ("", "_direct_sum"):
                yield "serial" + suffix, mode + suffix
    elif stage == 29:
        yield "default", "prepared"
        for mode in modes[3:]:
            yield "prepared", mode
        for mode in modes[4:6]:
            yield "scale_simd", mode
        yield "scale_threads4", "scale_threads8"
        yield "scale_generic4", "scale_threads4"
    elif stage == 32:
        yield "default", "with_claim"
        yield "default", "prepared"
        yield "with_claim", "prepared"
    elif stage == 33:
        yield "reference", "prepared"
        yield "prepared", "scale_simd"
        for base, suffix in (("scale_simd", ""), ("scale_threads4", "_threads4"),
                             ("scale_threads8", "_threads8")):
            three, four = "scale_masks3" + suffix, "scale_masks4" + suffix
            yield base, three
            yield base, four
            yield three, four
        for serial, workers in (("scale_simd", "scale"), ("scale_masks3", "scale_masks3"),
                                ("scale_masks4", "scale_masks4")):
            yield serial, workers + "_threads4"
            yield serial, workers + "_threads8"
            yield workers + "_threads4", workers + "_threads8"


def family(stage, key):
    """Keep control sizes, claim phases, layouts and fallback cases visible."""
    _, shape, phase, size = key.split("/")
    if stage == 27:
        return "n" + size
    if stage == 28:
        if shape.startswith("claimbatch_"):
            return shape
        return phase + ("_fallback" if shape == "claimscan_constant" else "_typed")
    return phase if stage == 32 else shape


def decision(ratios, margin):
    """Apply a symmetric ratio cutoff to both orders including the exact 5% boundary."""
    if margin:
        gain, loss = min(ratios) >= Fraction(21, 20), max(ratios) <= Fraction(20, 21)
    else:
        gain, loss = min(ratios) > 1, max(ratios) < 1
    return "G" if gain else "L" if loss else "S"


def summarize(stage, details):
    """Count paired decisions per family, exposing every change of classification."""
    revision, data = read_stage(stage)
    yield f"# SC{stage} {revision}"
    for base, candidate in contrasts(stage):
        groups = defaultdict(list)
        for key in sorted(data[base][0].keys() & data[candidate][0].keys()):
            ratios = [tuple(x[key][i] / y[key][i] for x, y in zip(data[base], data[candidate]))
                      for i in (0, 1)]
            outcomes = [decision(r, margin) for margin in (False, True) for r in ratios]
            groups[family(stage, key)].append((key, ratios, outcomes))
        require(groups, f"no common cases for {base} and {candidate}")
        for label, rows in groups.items():
            prefix = f"SC{stage}\t{base}\t{candidate}\t{label}"
            if details:
                for key, ratios, outcomes in rows:
                    values = [f"{float(x):.6f}" for pair in ratios for x in pair]
                    yield "\t".join([prefix, key, *values, *outcomes])
            else:
                counts = []
                for i in range(4):
                    tally = Counter(row[i] for _, _, row in rows)
                    counts.append("/".join(str(tally[c]) for c in "GLS"))
                changed = [sum(row[i] != row[i+1] for _, _, row in rows) for i in (0, 2)]
                yield "\t".join([prefix, str(len(rows)), *counts, *map(str, changed)])


def main():
    """Emit a single TSV to stdout after every requested stage passes validation."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stage", nargs="+", action="extend", choices=list(MODES),
                        type=lambda s: int(re.sub("^SC", "", s.upper())))
    parser.add_argument("--cases", action="store_true", help="show ratios and decisions for each case")
    args = parser.parse_args()
    lines = []
    for stage in dict.fromkeys(args.stage or MODES):
        try:
            lines.extend(summarize(stage, args.cases))
        except (ValueError, KeyError, OSError, TypeError, IndexError, ArithmeticError, csv.Error, re.error) as error:
            parser.error(f"SC{stage} unavailable or incompatible ({error})")
    print("# G/L/S = both gain / both lose / split, tie or inside margin")
    print("# Each order uses baseline/candidate. G or L requires >1 or <1, at 5% >=1.05 or <=1/1.05.")
    print("# Changed counts compare raw and filtered decisions at the same margin.")
    columns = ["stage", "baseline", "candidate", "family"]
    columns += ["id", "raw_A", "raw_B", "filtered_A", "filtered_B"] if args.cases else ["cases"]
    columns += ["raw", "filtered", "raw_5%", "filtered_5%"]
    if not args.cases:
        columns += ["changed", "changed_5%"]
    print("\t".join(columns))
    print("\n".join(lines))


if __name__ == "__main__":
    main()
