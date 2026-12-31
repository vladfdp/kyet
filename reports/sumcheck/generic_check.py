#!/usr/bin/env python3
"""Archive SC47 Criterion samples or audit the committed results offline."""

import argparse
import hashlib
import json
from pathlib import Path
from statistics import median, quantiles

OUT = Path(__file__).resolve().parent
RAW = Path("target/bench-runs")
REVISION = "39c474b302f16fe4b9f2d5042e14a392708df714"
PAIRS = {"check": ("previous", "selected"), "scale": ("scale_generic4", "scale_threads4")}
MODES = PAIRS["check"] + PAIRS["scale"]
# Combined digest of the recorder's three source settings at f4d99a5.
DEFINITIONS = "f7eda0df8edb371950466ecf302272abcb7a9b7ee707740a1ec3765f85df276a"


def check(ok, label):
    """Reject missing or inconsistent evidence, including under python -O."""
    if not ok:
        raise ValueError(label)


def cases(suite):
    """Enumerate the complete grids from support/selection.rs and support/scale.rs."""
    big = ("product", "cubic", "mixed", "mixed10")
    if suite == "check":
        shapes = big + ("square", "unused", "extension", "permuted", "constant",
                        "shared_square", "degree8")
        return sorted(f"sumcheck/check_{s}/{stage}/{n}" for s in shapes
                      for stage in ("total", "supplied", "prepare")
                      for n in (7, 8, 12, 16, 18) if n < 18 or s in big)
    return sorted(f"sumcheck/scale_{s}/total/{n}" for s in big + ("extension",)
                  for n in (8, 12, 16, 18, 20) if n >= 16 or s.startswith("mixed"))


def runs():
    """Yield the operator's forward and reverse recording schedule."""
    for order, modes in (("a", MODES), ("b", MODES[::-1])):
        for mode in modes:
            suite = "check" if mode in PAIRS["check"] else "scale"
            yield f"sc47-{order}-{mode}", order, mode, suite


def encode(obj):
    """Serialize a snapshot exactly as benches/record.py does."""
    return (json.dumps(obj, sort_keys=True, indent=2) + "\n").encode()


def archive(raw):
    """Factor out common settings and compact flat batches without dropping samples."""
    metadata = {"runs": []}
    lines = ["run\tbenchmark\titers_per_batch\telapsed_ns_by_batch"]
    for name, _, _, _ in runs():
        data = (raw / name / "run.json").read_bytes()
        run = json.loads(data)
        settings = run.pop("settings")
        check(settings == metadata.setdefault("settings", settings), f"{name} settings")
        for key, sample in sorted(run.pop("samples").items()):
            times = ",".join(str(int(t)) for t in sample["times"])
            lines.append(f"{name}\t{key}\t{int(sample['iters'][0])}\t{times}")
        metadata["runs"].append(dict(run, sha256=hashlib.sha256(data).hexdigest()))
    return encode(metadata), ("\n".join(lines) + "\n").encode()


def verify(meta, compact, raw):
    """Rebuild the eight original snapshots and calculate per-case Tukey medians."""
    settings = meta["settings"]
    frozen = {k: settings[k] for k in ("benchmark sources", "Cargo manifests", "Cargo.lock")}
    check(hashlib.sha256(json.dumps(frozen, sort_keys=True).encode()).hexdigest() == DEFINITIONS,
          "unexpected benchmark sources, manifests or lockfile")
    check(settings["Cargo features"] == ["kyet-sumcheck/parallel"], "parallel feature")
    check(not settings["Cargo config"] and not settings["build environment"], "build overrides")
    check(settings["measurement options"] == {
        "sample-size": 10, "measurement-time": 0.06, "warm-up-time": 0.02, "nresamples": 1000,
    }, "sampling settings")
    size = settings["measurement options"]["sample-size"]
    lines = iter(compact.decode().splitlines())
    check(next(lines) == "run\tbenchmark\titers_per_batch\telapsed_ns_by_batch", "header")
    stats = {}
    for run, (name, order, mode, suite) in zip(meta["runs"], runs(), strict=True):
        check(run["source"] == dict(revision=REVISION, status="", sumcheck=mode)
              and run["filter"] == f"^sumcheck/{suite}_" and run["name"] == name
              and run["schema_version"] == 1, f"{name} source or filter")
        samples = {}
        for key in cases(suite):
            rid, bench, count, times = next(lines).split("\t")
            k, ns = int(count), list(map(int, times.split(",")))
            check((rid, bench) == (name, key) and k > 0 and len(ns) == size and min(ns) > 0, key)
            elements = 1 << int(key.split("/")[-1])
            samples[key] = dict(iters=[float(k)] * size, times=list(map(float, ns)),
                                sampling_mode="Flat", throughput={"Elements": elements})
            costs = [t / k for t in ns]
            lo, _, hi = quantiles(costs, n=4, method="inclusive")
            fence = 3 * (hi - lo)
            kept = [v for v in costs if lo - fence <= v <= hi + fence]
            stats[order, mode, key] = median(costs), median(kept), len(kept)
        record = dict(run, settings=settings, samples=samples)
        checksum = record.pop("sha256")
        data = encode(record)
        check(hashlib.sha256(data).hexdigest() == checksum, f"{name} SHA-256")
        if raw:
            check(data == (raw / name / "run.json").read_bytes(), f"{name} original")
    check(next(lines, None) is None, "extra samples")
    return stats


def compare(stats):
    """Pair filtered medians within each ordering, retaining unfiltered times and counts."""
    for suite, (base, candidate) in PAIRS.items():
        for key in cases(suite):
            _, shape, stage, n = key.split("/")
            row = dict(benchmark=key, suite=suite, shape=shape.removeprefix(suite + "_"),
                       stage=stage, n=int(n), baseline=base, candidate=candidate)
            for order in "ab":
                for role, mode in (("base", base), ("new", candidate)):
                    for stat, x in zip(("raw_ns", "filtered_ns", "kept"), stats[order, mode, key]):
                        row[f"{role}_{order}_{stat}"] = x
                row[f"speedup_{order}"] = (row[f"base_{order}_filtered_ns"]
                                           / row[f"new_{order}_filtered_ns"])
            a, b = row["speedup_a"], row["speedup_b"]
            row["winner"] = candidate if min(a, b) > 1 else base if max(a, b) < 1 else "split"
            yield row


def summary(label, rows):
    """Count wins, losses and ratios meeting a symmetric margin in both orders."""
    a = [r["speedup_a"] for r in rows]
    b = [r["speedup_b"] for r in rows]
    wins, losses = [sum(r["winner"] == r[key] for r in rows) for key in ("candidate", "baseline")]
    gains = sum(min(x, y) >= 1.05 for x, y in zip(a, b))
    drops = sum(max(x, y) <= 1 / 1.05 for x, y in zip(a, b))
    return (f"| {label} | {len(rows)} | {wins} | {losses} | {len(rows)-wins-losses} | "
            f"{gains} | {drops} | {median(a):.3f}× / {median(b):.3f}× |")


def report(meta, rows):
    """Describe the comparisons, preserve both orders and give replay commands."""
    settings = meta["settings"]
    host = settings["platform"]
    options = settings["measurement options"]
    flags = " ".join(f"--{k} {v}" for k, v in options.items())
    lines = [
        "# SC47 · Generic prover comparisons", "",
        f"Measured `{meta['runs'][0]['source']['revision']}` on `{host['os']}`",
        f"with `{host['native_cpu'].partition('(currently ')[-1].rstrip(').')}` and "
        f"`{settings['rustc'].splitlines()[0]}` in the locked bench profile.",
        "The [metadata](runs/generic/metadata.json) records settings and snapshot hashes.",
        "The [flat batches](runs/generic/samples.tsv) reproduce all eight snapshots.",
        "The [paired table](generic-results.tsv) gives raw and filtered medians in ns per proof,",
        "retained counts and filtered baseline ÷ candidate ratios for orders A and B.", "",
        f"Each raw median uses {options['sample-size']} batch averages. Filtered medians retain",
        "averages in [Q1 − 3×IQR, Q3 + 3×IQR] using inclusive quartiles. A measures the baseline",
        "first and B measures the candidate first. Wins and losses require agreement in both",
        "orders. Split includes ties. Margin wins require both ratios ≥1.05 and margin losses",
        "require both ratios ≤1/1.05. Wins favor the selected or SIMD candidate.",
        "The last column reports the median of case ratios separately for each order.", "",
        "| Group | Pairs | Wins | Losses | Split | Wins ≥1.05× | Losses ≥1.05× | Median A / B |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for suite in PAIRS:
        group = [r for r in rows if r["suite"] == suite]
        lines.append(summary(suite, group))
        for key in (("stage", "n") if suite == "check" else ("n",)):
            for val in sorted({r[key] for r in group}):
                lines.append(summary(f"{suite} {key} {val}", [r for r in group if r[key] == val]))
    lines += [
        "", "## Timed work", "",
        "Check compares one-worker `previous` (generic) with `selected` (automatic),",
        "using seed `0x71b4983a26d51ce7`. Total computes the initial claim separately,",
        "supplied starts from an existing claim and prepare computes it during preparation.",
        "Scale compares `scale_generic4` with `scale_threads4` (SIMD) at four requested",
        "workers, including preparation and ordered opening checks, seed `0x6a09e667c39d52f1`.",
        "For mixed10 the SIMD path groups eight selectors and recovers their original openings.",
        "These are whole-proof comparisons. Both suites include allocation, conversion,",
        "binding, full messages and verification. Fixture generation, reference checks and",
        "independent opening computation are outside timing.", "",
        "Inputs are dense low-bit-first tables. Extension uses three Quadratic128 columns.",
        "Mixed, mixed10, constant and permuted use F2, Binary64 and Quadratic128.",
        "Other shapes use Binary64. All challenges are Quadratic128.", "",
        "## Reproduction", "",
        "Use the measured clean revision, fresh destinations and the exclusive timing lock.",
        "The recorder has no timestamps. The loop gives the operator’s recorded order.", "",
        "```sh",
        "(",
        "for order in a b; do",
        f"  set -- {' '.join(MODES)}",
        f"  if [ \"$order\" = b ]; then set -- {' '.join(MODES[::-1])}; fi",
        '  for mode in "$@"; do',
        "    case $mode in scale_*) suite=scale ;; *) suite=check ;; esac",
        '    KYET_SUMCHECK=$mode python3 -B benches/record.py --run "sc47-$order-$mode" \\',
        '      --features kyet-sumcheck/parallel --filter "^sumcheck/${suite}_" \\',
        f"      {flags} || exit 1",
        "  done",
        "done", ")", "```", "",
        "On the report branch run `python3 -B reports/sumcheck/generic_check.py --audit`",
        "to verify the committed evidence offline. Add `--raw` to check the original local",
        "snapshots byte for byte. Add `--git` to verify benchmark sources, manifests and",
        "the lockfile at the recorded revision. Omit all flags to regenerate the archive.", "",
    ]
    return "\n".join(lines).encode()


def main():
    """Validate all evidence before writing any file. Audit mode only reads."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--audit", action="store_true", help="read only the committed evidence")
    parser.add_argument("--git", action="store_true", help="also check historical sources via Git")
    parser.add_argument("--raw", type=Path, nargs="?", const=RAW, help="directory with sc47-* runs")
    args = parser.parse_args()
    folder = OUT / "runs/generic"
    info, batches = folder / "metadata.json", folder / "samples.tsv"
    raw = args.raw if args.audit else args.raw or RAW
    metadata, compact = (info.read_bytes(), batches.read_bytes()) if args.audit else archive(raw)
    meta = json.loads(metadata)
    stats = verify(meta, compact, raw)
    if args.git:
        from matrix import sources
        sources(REVISION, meta["settings"])
    rows = list(compare(stats))
    table = ["\t".join(rows[0])]
    for row in rows:
        table.append("\t".join(f"{x:.9f}" if isinstance(x, float) else str(x) for x in row.values()))
    results = {OUT / "generic-results.tsv": ("\n".join(table) + "\n").encode(),
               OUT / "generic-results.md": report(meta, rows)}
    if args.audit:
        for path, data in results.items():
            check(path.read_bytes() == data, f"stale {path}")
    else:
        folder.mkdir(parents=True, exist_ok=True)
        for path, data in {info: metadata, batches: compact, **results}.items():
            path.write_bytes(data)
    print(f"SC47 verified {len(rows)} pairs, {len(stats)} cases, "
          f"{len(stats) * meta['settings']['measurement options']['sample-size']} batches")


if __name__ == "__main__":
    main()
