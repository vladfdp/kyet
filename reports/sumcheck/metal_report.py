#!/usr/bin/env python3
"""Audit the two SC16 raw snapshots. Preview by default, add --write for report files."""

import argparse
import csv
import hashlib
import io
import json
import re
import statistics
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path("reports/sumcheck")
DEVICE = ROOT / "device"
PATH = ROOT / "020-sc16.md"
RAW = Path("target/bench-runs")
METAL = "crates/sumcheck/benches/metal"
CASES = [(n, k) for k in (2, 10) for n in (8, 12, 16, 18)]
MODES = ["cpu", "u32_full", "u32_resident", "u64_full", "u64_resident"]
NAMES = ["sc16-forward", "sc16-reverse"]
HEADER = "variables columns mode sample elapsed_ns alloc_ns pack_ns submit_ns wait_ns readback_ns gpu_ns".split()


def require(condition, *details):
    """Stop when a build, benchmark or reporting invariant is inconsistent."""
    if not condition:
        raise ValueError(" ".join(map(str, details)))


def sha(data):
    """Return a hexadecimal digest of source or captured bytes."""
    return hashlib.sha256(data).hexdigest()


def git(*args):
    """Inspect local Git objects without modifying the checkout."""
    return subprocess.check_output(["git", *args])


def sources(revision):
    """Reconstruct fingerprints at the implementation revision, including both shader sources."""
    require(re.fullmatch("[0-9a-f]{40}", revision), revision)
    paths = git("ls-tree", "-r", "--name-only", revision).decode().splitlines()
    result = {}
    for p in paths:
        if re.fullmatch(r"Cargo\.(toml|lock)|crates/(field|polynomial|sumcheck)/(Cargo\.toml|src/.+\.rs)", p):
            key = p
        elif p.startswith(METAL + "/") and Path(p).name in ("run.py", "fold.rs", "fold.swift", "fold.metal"):
            key = Path(p).name
        else:
            continue
        result[key] = sha(git("show", revision + ":" + p))
    require("fold.swift" in result and "fold.rs" in result and "fold.metal" in result, "missing SC16 sources")
    return result


def summarize(rows):
    """Compute unfiltered medians and a sensitivity check using inclusive outer Tukey fences."""
    times = [int(r["elapsed_ns"]) for r in rows]
    low, raw, high = statistics.quantiles(times, n=4, method="inclusive")
    margin = 3 * (high - low)
    kept = [v for v in times if low - margin <= v <= high + margin]
    result = {"raw": raw, "filtered": statistics.median(kept), "kept": len(kept),
              "count": len(times), "spread": (high - low) / raw}
    for key in HEADER[5:]:
        data = [int(r[key]) for r in rows if r[key]]
        result[key] = statistics.median(data) if data else None
    return result


def audit(name, meta, raw):
    """Validate identities, exact case order, host and GPU timings, and output counts."""
    reverse = name == NAMES[1]
    require(meta["name"] == name == meta["options"]["run"], name, "name")
    require(meta["options"]["reverse"] is reverse, name, "reverse")
    require(meta["status"] == "" and meta["seed"] == "0xffc7451a8e63019b", name, "status or seed")
    require(meta["samples_sha256"] == sha(raw.replace(b'\t""\n', b'\t\n')), name, "sample digest")
    require(set(meta["cases"]) == {f"{n}/{k}" for n, k in CASES}, name, "case list")
    count = meta["options"]["samples"]
    require(count >= 10 and meta["options"]["warmup"] >= 1, name, "sampling options")
    expected = []
    for n, k in CASES[::-1] if reverse else CASES:
        case = meta["cases"][f"{n}/{k}"]
        require(re.fullmatch("[0-9a-f]{64}", case["fixture_sha256"]), name, n, k, "fixture")
        modes = ["cpu"]
        if "unavailable" not in case:
            require(case["device"] and int(case["device_queue_ns"]) > 0, name, n, k, "device")
            modes = MODES[:3] if "unsupported_u64" in case else MODES
            for mode in modes[1:]:
                width = mode[:3]
                require(int(case[f"width_{width}"]) > 0 and int(case[f"pipeline_{width}_ns"]) > 0,
                        name, n, k, width, "pipeline")
                require(int(case[f"verified_{mode}"]) == k << (n - 1), name, n, k, mode, "outputs")
        for mode in modes[::-1] if reverse else modes:
            expected.extend((n, k, mode, j) for j in range(count))
    reader = csv.DictReader(io.StringIO(raw.decode()), delimiter="\t")
    require(reader.fieldnames == HEADER, name, "TSV header")
    rows = list(reader)
    require(len(rows) == len(expected), name, "expected", len(expected), "rows", len(rows))
    by_mode = defaultdict(list)
    for r, key in zip(rows, expected):
        n, k, mode, i = key
        require(None not in r and (int(r["variables"]), int(r["columns"]), r["mode"], int(r["sample"])) == key,
                name, "case ordering", key)
        total = int(r["elapsed_ns"])
        require(total > 0, name, key, "elapsed time")
        for field in HEADER[5:]:
            value = r[field]
            if mode == "cpu" or (mode.endswith("resident") and field in ("alloc_ns", "pack_ns", "readback_ns")):
                require(value == "", name, key, field)
            elif field != "gpu_ns" or value:
                require(value.isdigit(), name, key, field)
        components = sum(int(r[f] or 0) for f in HEADER[5:10])
        require(components <= total, name, key, "components exceed elapsed time")
        if mode.endswith("_full"):
            require(components == total, name, key, "full interval coverage")
        by_mode[n, k, mode].append(r)
    return {key: summarize(values) for key, values in by_mode.items()}


def load(published):
    """Compare the two recordings and quote the final empty TSV field for publication."""
    files, meta, stats = {}, [], []
    for name in NAMES:
        j, t = [(DEVICE / f"{name}.{ext}") for ext in ("json", "tsv")]
        files[j] = (j if published else RAW / name / "run.json").read_bytes()
        files[t] = (t if published else RAW / name / "samples.tsv").read_bytes()
        files[t] = files[t].replace(b'\t\n', b'\t""\n')
        data = json.loads(files[j])
        for private in (b"/Users/", b"/private/", b"/home/"):
            require(private not in files[j], name, "private path in snapshot")
        meta.append(data)
        stats.append(audit(name, data, files[t]))
    a, b = meta
    for field in ("revision", "settings", "platform", "cpu", "ram", "seed"):
        require(a[field] == b[field], "incompatible paired settings", field)
    for field in ("samples", "warmup"):
        require(a["options"][field] == b["options"][field], field)
    require(a["settings"]["sources"] == sources(a["revision"]), "harness or crate fingerprint mismatch")
    for key, first in a["cases"].items():
        second = b["cases"][key]
        for field in ("fixture_sha256", "device", "unified_memory", "width_u32", "width_u64"):
            require(first.get(field) == second.get(field), key, field)
    require(stats[0].keys() == stats[1].keys(), "different engine availability")
    return files, meta, stats


def micros(value):
    """Display timing fields as microseconds with missing counters clearly marked."""
    return "—" if value is None else f"{value/1000:.4f}"


def render(meta, stats, checks):
    """Render the review report and a standalone PR comment with all full-boundary rows."""
    first = meta[0]
    rev = first["revision"]
    settings = first["settings"]
    opts = first["options"]
    devices = ", ".join(sorted({case.get("device","unavailable") for case in first["cases"].values()}))
    swift = settings["swift"].splitlines()[0]
    rustc = settings["rustc"].splitlines()[0]
    title = "SC16 · First binding on Metal"
    hardware = (f"Both sides used clean revision `{rev}` on {first['cpu']}, {first['ram']/2**30:g} GiB, "
                f"{first['platform']}. Metal device **{devices}**. {rustc}, {swift}, macOS SDK {settings['sdk']}. "
                "The Rust libraries use locked release builds, the driver uses `rustc -C opt-level=3` "
                "and the host uses `swiftc -O`. The two run manifests record build commands, flags, source "
                "and executable hashes, device setup and pipeline timings.")
    comparison = ["| Order | Workload | Field and size | CPU µs | Metal µs | Speedup |",
                  "| --- | --- | --- | ---: | ---: | ---: |"]
    counts = []
    for n, k in CASES:
        for mode in ("u32_full", "u64_full"):
            ratios = []
            for order, data in zip(("Forward", "Reverse"), stats):
                base = data[n,k,"cpu"]["raw"]
                row = data.get((n,k,mode))
                candidate = row["raw"] if row else None
                if row:
                    ratios.append(base / candidate)
                speed = f"{base/candidate:.3f}×" if row else "unavailable"
                comparison.append(f"| {order} | First fold {mode[:3]} | Binary64 → Quadratic128, "
                                  f"{k} × 2^{n} | {micros(base)} | {micros(candidate)} | {speed} |")
            if ratios:
                counts.append(sum(x > 1 for x in ratios))
    summary = (f"Across {len(counts)} available size, column and layout combinations, Metal beat the Rust "
               f"CPU twice in {counts.count(2)}, was no faster in either order in {counts.count(0)} and changed "
               f"direction in {counts.count(1)}. This experiment covers the first fold alone. "
               "Keep the portable CPU path available. A faster resident dispatch would still need a plan "
               "for the next sumcheck message before enabling automatic offload.") if counts else (
               "No Metal device was available. CPU measurements remain usable as a standalone baseline. "
               "GPU correctness and timing are unverified and all speedups are unavailable.")
    boundary = ("Rust calls the prover's Binary64 fold primitive on each input. A GPU thread handles one "
                "adjacent pair, computing both coordinates by XOR and reduction with low word 0x1b. "
                "The kernels use pairs of 32-bit limbs or native 64-bit words. Rust starts with ready "
                "columns. The full GPU path starts with contiguous native words and includes fresh shared "
                "buffers, input packing, dispatch, synchronization and an owned host copy. Neither time "
                "includes destruction, generating the seeded fixture, file I/O, verification, pipeline "
                "creation or later protocol rounds. Every timed call checks all results after its clock stops.")
    timing = (f"Per case and mode, {opts['warmup']} warm-ups precede {opts['samples']} single-call samples. "
              f"The seed was `{first['seed']}`. The second run reverses case order, CPU versus GPU, kernel "
              "width and buffer reuse. Ratios divide the raw CPU median by the corresponding raw Metal "
              "median. Values below one indicate regressions. Resident timings omit initial staging and "
              "copying the result back, so they have no paired CPU speedup.")
    flags = f"--samples {opts['samples']} --warmup {opts['warmup']}"
    commands = (f"```sh\ntool={METAL}/run.py\npython3 -B \"$tool\" --build\npython3 -B \"$tool\" --check\n"
                f"python3 -B \"$tool\" --run {NAMES[0]} {flags}\npython3 -B \"$tool\" --run {NAMES[1]} --reverse {flags}\n```")
    model = ("For k columns of N entries and I = 8Nk bytes the CPU uses 2I of table payload. "
             "The full path needs 4I for the flat input, two shared buffers and returned copy. "
             "The resident path retains 3I. Validation retains another I in each case. At k = 10 and "
             "n = 18, I is 20 MiB. The kernel reads I and writes I. Pack and readback each copy I more. "
             "Reported logical bandwidth divides 2I by elapsed time and does not estimate bus traffic.")
    lines = ["# " + title, summary, hardware, boundary, model, timing]
    if checks:
        lines.append(checks)
    lines += ["## Full comparisons", "\n".join(comparison), "## Reproduction",
              "Use a clean checkout at the implementation revision, fresh run names and the exclusive "
              "timing lock described in [the reproduction guide](final.md). "
              "The [harness guide](../../crates/sumcheck/benches/metal/README.md) defines the fixture layout. "
              "The [MSL specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf#page=26) "
              "covers the two integer widths. The host synchronizes "
              "[shared storage](https://developer.apple.com/documentation/metal/mtlresourceoptions/storagemodeshared) "
              "before reading results. [Command timestamps](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime) "
              "overlap the wall-clock intervals.", commands]
    for name in NAMES:
        lines.append(f"[{name} metadata](device/{name}.json) · [Every raw sample](device/{name}.tsv)")
    totals = sum(row["count"] for data in stats for row in data.values())
    kept = sum(row["kept"] for data in stats for row in data.values())
    largest = max((row["spread"],name,*key) for name,data in zip(NAMES,stats) for key,row in data.items())
    spread, run, n, k, mode = largest
    lines += ["## All observations",
              f"All {totals} calls enter the raw medians. A sensitivity check keeps {kept} calls within "
              "three interquartile ranges of the inclusive quartiles. The highest raw IQR relative "
              f"to median was {spread:.1%} for {run}, {mode}, n = {n}, k = {k}. These are screening "
              "measurements. The component medians need not sum to the overall median. GPU time refers "
              "to command execution and overlaps host submission and waiting. A dash means unavailable or inapplicable."]
    for name, data in zip(NAMES, stats):
        table = ["| n | Columns | Mode | Raw µs | Filtered µs | Kept | GB/s | Allocate µs | Pack µs | Submit µs | Wait µs | Readback µs | GPU µs |",
                 "| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"]
        for n,k in CASES:
            for mode in MODES:
                row = data.get((n,k,mode))
                if row:
                    cells = [str(n), str(k), mode, micros(row["raw"]), micros(row["filtered"]),
                             f"{row['kept']}/{row['count']}", f"{(16*k<<n)/row['raw']:.3f}",
                             *[micros(row[col]) for col in HEADER[5:]]]
                    table.append("| " + " | ".join(cells) + " |")
        lines.extend(["### " + name, "\n".join(table)])
    pr = ["### " + title, summary, boundary, model, hardware, timing, checks, "\n".join(comparison),
          commands, "[All trials, components, setup costs and raw samples]"
          "(https://github.com/vladfdp/kyet/blob/REPORTCOMMIT/reports/sumcheck/020-sc16.md)."]
    return "\n\n".join(lines)+"\n", "\n\n".join(x for x in pr if x)+"\n"


def main():
    """Preview, generate fresh files or verify committed device data and report formatting."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--write", action="store_true", help="materialize the report and PR draft only")
    action.add_argument("--audit", action="store_true", help="recompute from reports/sumcheck/device")
    parser.add_argument("--checks", default="", help="additional reviewed check results in prose")
    args = parser.parse_args()
    files, meta, stats = load(args.audit)
    report, pr = render(meta, stats, args.checks)
    if args.audit:
        expected = report.split("## Full comparisons", 1)[1]
        actual = PATH.read_text().split("## Full comparisons", 1)[1]
        require(actual == expected, "published report tables or commands differ")
        print("PASS SC16", len(stats[0]) + len(stats[1]), "case rows")
    elif args.write:
        files[PATH] = report.encode()
        files[Path("target/SC16.pr")] = pr.encode()
        for path, data in files.items():
            require(not path.exists() or path.read_bytes() == data, "existing file differs", path)
        DEVICE.mkdir(parents=True, exist_ok=True)
        for path, data in files.items():
            path.write_bytes(data)
        print("Prepared", *files)
    else:
        print(report)


if __name__ == "__main__":
    main()
