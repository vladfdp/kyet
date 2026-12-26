#!/usr/bin/env python3
"""Verify and render the paired whole-proof measurements for SC19."""

import argparse
import csv
import hashlib
import io
import json
import math
import re
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import median

ROOT = Path("reports/sumcheck")
DATA = ROOT / "interleaved"
REPORT = ROOT / "025-sc19.md"
BATCHES = 10
ORDERS = ("ABBA", "BAAB")
RAW_COLUMNS = "case repeat order it0 ns0 it1 ns1 it2 ns2 it3 ns3".split()
SUMMARY_COLUMNS = (
    "case baseline_ns candidate_ns ratio_of_medians paired_speedup "
    "abba_speedup baab_speedup paired_mad candidate_faster_pairs"
).split()


def require(ok, *message):
    """Reject missing samples, stale metadata or inconsistent report rows."""
    if not ok:
        raise ValueError(" ".join(map(str, message)))


def digest(blob):
    """Compute a stable fingerprint over the original bytes."""
    return hashlib.sha256(blob).hexdigest()


def git(*args):
    """Read the recorded revision without touching the worktree."""
    return subprocess.check_output(["git", *args])


def expected_cases(features, pattern):
    """Independently reconstruct the workload matrix in execution order."""
    names = (
        "linear holdout extension degree0 product square shared_square cubic factored "
        "shared expanded unused degree8 flat mixed mixed10 permuted constant"
    ).split()
    ids = []
    for name in names:
        for n in [8, 12, 16, 18]:
            if n == 18 and name != "mixed10":
                continue
            prefix = f"{name}/{n}/"
            ids.extend(prefix + s for s in (
                "reference/default", "default/default", "reference/prepared", "default/prepared"
            ))
            if name in "product square unused cubic mixed permuted extension".split():
                ids.extend(prefix + f"prepared/{s}_prepare" for s in ("scalar", "deferred", "simd"))
            if {"parallel", "kyet-sumcheck/parallel"} & set(features):
                ids.extend(prefix + f"prepared/prepared{count}" for count in (2, 4, 8))
            if name == "mixed10":
                ids.append(prefix + "prepared/selector")
                ids.extend(f"stream10/{n}/reference/{s}" for s in ("packed", "delay2", "delay4", "stream"))
    return [case for case in ids if re.search(pattern, case)]


def check_meta(meta, name):
    """Check execution constraints, clean revision and harness source hashes."""
    require(meta["name"] == name and meta["format"] == "kyet-paired-v1" and meta["complete"], name)
    revision = meta["source"]["revision"]
    require(re.fullmatch(r"[a-f0-9]{40}", revision), revision)
    require(meta["source"]["status"] == "" and meta["source"]["sumcheck"] == "interleaved", "dirty or wrong mode")
    settings = meta["settings"]
    measurement = settings["measurement options"]
    require(measurement["stage"] == "total" and measurement["directions"] == list(ORDERS), measurement)
    require(measurement["alternate first direction"] and measurement["repeats per direction"] == BATCHES,
            "unbalanced order")
    require(measurement["minimum block ns"] == 1_000_000, "short blocks")
    require(measurement["seed"] == "0xffc7451a8e63019b"
            and measurement["complemented seed"] == ["holdout", "extension"], "seed")
    features = settings["Cargo features"]
    cargo = ["cargo", "bench", "--locked", "-p", "kyet-sumcheck", "--bench", "sumcheck"]
    if features:
        cargo.extend(["--features", ",".join(features)])
    require(meta["cargo"] == [*cargo, "--"], "cargo options")
    cases = expected_cases(features, meta["filter"])
    require(cases and cases == meta["cases"], "case list differs from expected matrix")
    paths = git("ls-tree", "-r", "--name-only", revision).decode().splitlines()
    for key, pattern in [
        ("benchmark sources", r"(benches/common|crates/[^/]+/benches)/.+\.rs"),
        ("Cargo manifests", r"(crates/[^/]+/)?Cargo\.toml"),
    ]:
        expected = {p: digest(git("show", f"{revision}:{p}")) for p in paths if re.fullmatch(pattern, p)}
        require(expected == settings[key], "fingerprint mismatch", key)
    require(digest(git("show", f"{revision}:Cargo.lock")) == settings["Cargo.lock"], "lockfile mismatch")
    require("benches/interleaved.py" in paths, "missing recorder")


def rows(blob, columns):
    """Parse tab-separated data and verify the exact column order."""
    reader = csv.DictReader(io.StringIO(blob.decode()), delimiter="\t")
    require(reader.fieldnames == columns, "unexpected fields", reader.fieldnames)
    return reader


def calculate(case, reader):
    """Recompute all speedups directly from the 80 counted blocks of one case."""
    by_arm = {"A": [], "B": []}
    by_order = {order: [] for order in ORDERS}
    paired = []
    proof_count = 0
    elapsed = 0
    for repeat in range(BATCHES):
        for order in ORDERS if repeat % 2 == 0 else ORDERS[::-1]:
            row = next(reader, None)
            require(row and None not in row and row["case"] == case and row["order"] == order
                    and row["repeat"] == str(repeat), "unexpected block", case, repeat, order)
            per_proof = []
            for j in range(4):
                count = int(row[f"it{j}"])
                ns = int(row[f"ns{j}"])
                require(count > 0 and count & (count + 1) == 0 and ns >= 1_000_000,
                        "invalid count or duration", case, repeat, order, j)
                proof_count += count
                elapsed += ns
                per_proof.append(ns / count)
            outside = (per_proof[0] + per_proof[3]) / 2
            inside = (per_proof[1] + per_proof[2]) / 2
            a, b = (outside, inside) if order == "ABBA" else (inside, outside)
            by_arm["A"].append(a)
            by_arm["B"].append(b)
            by_order[order].append(a / b)
        paired.append(math.sqrt(by_order["ABBA"][-1] * by_order["BAAB"][-1]))
    a, b = median(by_arm["A"]), median(by_arm["B"])
    center = median(paired)
    return dict(zip(SUMMARY_COLUMNS, [
        case, a, b, a / b, center, median(by_order["ABBA"]), median(by_order["BAAB"]),
        median(abs(r - center) for r in paired), sum(r > 1 for r in paired)
    ])), proof_count, elapsed


def verify(meta, raw, summary):
    """Verify all per-order results, including controls and slowdowns."""
    raw_reader = rows(raw, RAW_COLUMNS)
    summary_reader = rows(summary, SUMMARY_COLUMNS)
    results = []
    total = duration = 0
    for case in meta["cases"]:
        expected, count, elapsed = calculate(case, raw_reader)
        record = next(summary_reader, None)
        require(record and None not in record and record["case"] == case, "missing result", case)
        for key in SUMMARY_COLUMNS[1:]:
            require(math.isclose(float(record[key]), expected[key], rel_tol=1e-13, abs_tol=1e-15),
                    case, key, record[key], expected[key])
        results.append(expected)
        total += count
        duration += elapsed
    require(next(raw_reader, None) is None and next(summary_reader, None) is None, "extra measurements")
    return results, total, duration


def load(name, published, compare_raw):
    """Load captured files and audit them before preparing publication copies."""
    require(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]*", name), "bad name")
    local = Path("target/bench-runs") / name
    files = {}
    for filename in ["metadata.json", "raw.tsv", "summary.tsv"]:
        blob = ((DATA if published else local) / filename).read_bytes()
        if compare_raw:
            require(blob == (local / filename).read_bytes(), "differs from original", filename)
        for private in [b"/Users/", b"/home/", b"/private/", b"/tmp/"]:
            require(private not in blob, "private path", filename)
        files[DATA / filename] = blob
    meta = json.loads(files[DATA / "metadata.json"])
    check_meta(meta, name)
    for stem in ["raw", "summary"]:
        require(digest(files[DATA / (stem + ".tsv")]) == meta[stem + "_sha256"], "digest mismatch", stem)
    stats = verify(meta, files[DATA / "raw.tsv"], files[DATA / "summary.tsv"])
    return files, meta, stats


def fields(case):
    """Describe borrowed columns, before conversions or extra packing."""
    graph, n, _, _ = case.split("/")
    if graph in ("mixed10", "stream10"):
        types = "8 F2, B, Q"
    elif graph in ("mixed", "constant"):
        types = "F2, B, Q"
    elif graph == "permuted":
        types = "Q, F2, B"
    elif graph == "extension":
        types = "3 Q"
    else:
        count = {"square": 1, "degree0": 1, "holdout": 4, "shared_square": 3, "cubic": 3,
                 "factored": 6, "shared": 6, "expanded": 6, "degree8": 8, "flat": 6}.get(graph, 2)
        types = f"{count} B"
    return f"{types} × 2^{n}"


def family(row):
    """Group comparable timings by baseline and candidate."""
    return "/".join(row["case"].split("/")[2:])


def table(stats, compact=False):
    """Render baseline and candidate medians with direction-specific ratios."""
    head = "| Workload | Field and size | A µs | B µs | A/B | Paired |"
    line = "| --- | --- | ---: | ---: | ---: | ---: |"
    if not compact:
        head += " ABBA | BAAB | MAD | B faster |"
        line += " ---: | ---: | ---: | ---: |"
    lines = [head, line]
    for r in stats:
        graph, _, base, candidate = r["case"].split("/")
        label = f"{graph} · {base} → {candidate}" if compact else graph
        text = (f"| {label} | {fields(r['case'])} | {r['baseline_ns']/1000:.4f} | "
                f"{r['candidate_ns']/1000:.4f} | {r['ratio_of_medians']:.4f}× | "
                f"{r['paired_speedup']:.4f}× |")
        if not compact:
            text += (f" {r['abba_speedup']:.4f}× | {r['baab_speedup']:.4f}× | "
                     f"{r['paired_mad']:.4f} | {r['candidate_faster_pairs']}/10 |")
        lines.append(text)
    return "\n".join(lines)


def sensitivity(stats):
    """Estimate same-engine spread on a multiplicative scale without dropping observations."""
    controls = [r for r in stats if family(r) == "default/default"]
    if not controls:
        return None, "This selection contains no identical-engine control."
    deviations = sorted(max(r["paired_speedup"], 1 / r["paired_speedup"]) - 1 for r in controls)
    p95 = deviations[math.ceil(0.95 * len(deviations)) - 1]
    worst = max(controls, key=lambda x: abs(math.log(x["paired_speedup"])))
    text = (f"The {len(controls)} default/default controls run the same engine on both sides. "
            f"Their median multiplicative deviation from parity was {median(deviations):.2%}, "
            f"the nearest-rank 95th percentile was {p95:.2%} and the largest was "
            f"{deviations[-1]:.2%} on {worst['case']}. Small differences inside this empirical "
            "band can reflect ordinary timing noise. This sensitivity check gives no confidence "
            "interval and cannot isolate clock frequency, thermal effects or scheduler variation.")
    return p95, text


def grouped_summary(groups, band):
    """Show direction agreement and sensitivity for every family."""
    lines = ["| Baseline → candidate | Cases | Faster | Slower | Orders disagree | Above band | Below band |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for key, rows_for_case in groups.items():
        ratios = [r["paired_speedup"] for r in rows_for_case]
        disagree = sum((r["abba_speedup"] - 1) * (r["baab_speedup"] - 1) < 0 for r in rows_for_case)
        high = sum(x > 1 + band for x in ratios) if band is not None else "—"
        low = sum(x < 1 / (1 + band) for x in ratios) if band is not None else "—"
        lines.append(f"| {key.replace('/', ' → ')} | {len(ratios)} | {sum(x>1 for x in ratios)} | "
                     f"{sum(x<1 for x in ratios)} | {disagree} | {high} | {low} |")
    return "\n".join(lines)


def representative(stats):
    """Choose named controls and workload comparisons, adding observed losses explicitly."""
    selected = {}
    named = {
        "linear/8/default/default", "product/16/reference/default", "mixed10/18/default/prepared",
        "mixed10/18/prepared/selector", "mixed10/18/prepared/prepared4", "stream10/18/reference/stream",
        "mixed/16/prepared/simd_prepare", "cubic/16/prepared/deferred_prepare",
    }
    for row in stats:
        if row["case"] in named:
            selected[row["case"]] = row
    regular = [r for r in stats if family(r) != "default/default"]
    for rows_for_case in [regular, [r for r in regular if not r["case"].startswith("stream10/")]]:
        if rows_for_case:
            worst = min(rows_for_case, key=lambda r: r["paired_speedup"])
            selected[worst["case"]] = worst
    return list(selected.values()) or stats[:4]


def render(meta, stats, proof_count, duration, checks):
    """Produce the report, a PR draft and a compact tracker aid."""
    rev = meta["source"]["revision"]
    settings = meta["settings"]
    platform = settings["platform"]
    native = platform["native_cpu"] or platform["processor"] or "unknown CPU"
    match = re.search(r"currently ([^)]+)", native)
    cpu = match[1] if match else native
    flags = settings["build environment"].get("RUSTFLAGS", "unset")
    features = ", ".join(settings["Cargo features"]) or "default features"
    groups = defaultdict(list)
    for result in stats:
        groups[family(result)].append(result)
    band, control_text = sensitivity(stats)
    overview = grouped_summary(groups, band)
    title = "SC19 · Paired whole-proof timing"
    count = len(stats)
    regular = [r for r in stats if family(r) != "default/default"]
    faster = sum(r["paired_speedup"] > 1 for r in regular)
    slower = sum(r["paired_speedup"] < 1 for r in regular)
    split = sum((r["abba_speedup"] - 1) * (r["baab_speedup"] - 1) < 0 for r in regular)
    summary = (f"Measured {count} comparisons in one executable, with {count*80:,} timed blocks "
               f"covering {proof_count:,} proofs and {duration/1e9:.2f} seconds of timed work. "
               f"Across {len(regular)} comparisons of different settings the paired estimate favored "
               f"the candidate in {faster} and the baseline in {slower}. The two order medians "
               f"favored different arms in {split}. Each row describes one concrete workload and size.")
    machine = (f"Both arms used clean revision `{rev}` on {cpu}, {platform['logical_cpus']} logical CPUs, "
               f"{platform['os']}. {settings['rustc'].splitlines()[0]}, {settings['cargo']}. "
               f"Locked Cargo bench profile with {features}, RUSTFLAGS {flags}. The manifest records "
               "all captured build settings and harness hashes.")
    scope = ("These are whole interactive proofs with a required initial sum, fresh prover and verifier "
             "states, conversion, allocation, rounds, challenges, reconstruction of input values, "
             "terminal checking against independent openings and teardown. The same seeded originals, "
             "challenge point and openings serve both arms. Fixture creation and checking are outside timing. "
             "Before each case the harness compares every message to reference convolution, checks the "
             "terminal evaluations and runs one additional untimed proof per arm.")
    conventions = ("A is the baseline and B the candidate. Each repeat measures ABBA and BAAB, alternating "
                   "which direction comes first. Each of the four blocks measures at least one millisecond "
                   "of complete proofs in chunks of 1, 2, 4 and so on. Divide elapsed nanoseconds by actual "
                   "iterations for each block. Within each order average the two per-proof block times per "
                   "arm, then divide A by B. The columns ABBA and BAAB give medians across ten repeats. "
                   "The paired estimate takes the geometric mean of the two order ratios in each repeat "
                   "and the median across repeats. MAD gives its median absolute deviation. The last "
                   "column counts repeats with a paired ratio above one. The two time columns are arm "
                   "medians across all twenty orders. Their ratio appears under A/B. Ratios below one "
                   "indicate losses. No warm-up blocks, outliers or unfavorable orders were removed "
                   "from the raw timings. The warm-up proof runs before the first block.")
    modes = ("The two-pass reference and default compute a separate initial sum. Preparation obtains it "
             "from the first full message's endpoints. Typed product scans use scalar, deferred-reduction "
             "or two-suffix arithmetic. Worker modes include scoped thread startup, synchronization and "
             "reduction with a 2,048-pair cutoff per worker. They run serially at n = 8 and 12. The selector "
             "comparison includes forming the parity column, deferred preparation and reconstructing "
             "all eight selectors with split weights. The stream comparisons include packing eight "
             "columns and computing the original sum, with 0, 2, 4 or n skipped materializations. "
             "The fields column uses B for Binary64, Q for Quadratic128 and F2 for Boolean inputs. "
             "The seed is `0xffc7451a8e63019b`, complemented for holdout and extension.")
    cost = ("Pairing changes the observation schedule only. The arms execute in sequence, sharing the "
            "borrowed fixture and retaining separate opening and descriptor vectors. Validation may keep "
            "a second reference prover live. No concurrent proof from the other arm runs during a block. "
            "The dense working payload remains 8Nk bytes for k columns with N entries. A partial delay "
            "of t divides this payload by 2^t, while full streaming retains no working columns. "
            "The selector variant folds three columns instead of ten. Per-worker scratch and thread "
            "stacks remain additional costs. This experiment supplies a within-process sensitivity "
            "check for the separate Criterion runs. It cannot certify reproducibility on other hosts.")
    interpretation = ("Faster and slower counts use the paired estimate. Orders disagree when the ABBA "
                      "and BAAB medians fall strictly on opposite sides of parity. Above and below band "
                      "use one plus the 95th percentile control deviation and its reciprocal. "
                      "Treat small or order-sensitive differences as inconclusive.")
    command = "```sh\n" + meta["command"] + "\n```"
    checks_section = [checks] if checks else []
    report = ["# " + title, *checks_section, "## Observations", summary, control_text, interpretation,
              overview, "## Method", machine, scope, conventions, modes, cost,
              "## Reproduction",
              "Use a clean checkout at the implementation revision, a fresh run name and the exclusive "
              "timing lock described in [the reproduction guide](final.md). "
              "The [benchmark guide](../../benches/README.md) describes the standalone recorder.",
              command,
              "[Run metadata](interleaved/metadata.json) · [Raw blocks](interleaved/raw.tsv) · "
              "[Unrounded summaries](interleaved/summary.tsv)",
              "## Every comparison"]
    for key, items in groups.items():
        report.extend(["### " + key.replace("/", " → "), table(items)])
    pr = ["### " + title, summary, control_text, machine, scope,
          "The same proof runs in both positions of each ABBA and BAAB comparison. The table shows "
          "the ratio of separate medians and the paired median across ten balanced repeats. Ratios "
          "below one are regressions. B in the field column means Binary64 and Q means Quadratic128. "
          "The sample includes the slowest candidate overall and the slowest outside streaming.",
          table(representative(stats), compact=True), *checks_section, command,
          "[Complete comparisons and raw data]"
          "(https://github.com/vladfdp/kyet/blob/REPORTCOMMIT/reports/sumcheck/025-sc19.md)."]
    tracker = [f"SC19 · `{rev}` · `{meta['name']}` · [Paired timing](025-sc19.md)",
               summary, control_text, overview]
    return tuple("\n\n".join(x) + "\n" for x in (report, pr, tracker))


def main():
    """Preview by default. Write only fresh files or verify published samples and Markdown."""
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--write", action="store_true")
    action.add_argument("--audit", action="store_true")
    parser.add_argument("--raw", action="store_true", help="compare publication with the original local run")
    parser.add_argument("--run", default="sc19")
    parser.add_argument("--checks", default="", help="additional reviewed check results")
    args = parser.parse_args()
    if args.raw and not args.audit:
        parser.error("--raw requires --audit")
    files, meta, stats = load(args.run, args.audit, args.raw)
    report, pr, tracker = render(meta, *stats, args.checks)
    if args.audit:
        header = "## Observations\n"
        published = REPORT.read_text()
        require(published.count(header) == 1 and published.splitlines()[0] == report.splitlines()[0],
                "invalid publication heading")
        require(published.split(header, 1)[1] == report.split(header, 1)[1],
                "published timing report differs")
        print("PASS SC19", len(stats[0]), "rows", len(stats[0]) * 80, "blocks", stats[1], "proofs")
    elif args.write:
        files[REPORT] = report.encode()
        files[Path("target/SC19.pr")] = pr.encode()
        files[Path("target/SC19.tracker")] = tracker.encode()
        for path, data in files.items():
            require(not path.exists() or path.read_bytes() == data, "existing file differs", path)
        DATA.mkdir(parents=True, exist_ok=True)
        for path, data in files.items():
            path.write_bytes(data)
        print("Prepared", *files)
    else:
        print(report)


if __name__ == "__main__":
    main()
