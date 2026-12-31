#!/usr/bin/env python3
"""Check phase 3–4 coverage, review links, paired orders and non-Criterion artifacts.

Use Python 3.10+ and Git in a checkout with the measured implementation history.
By default only committed data are read. No build, timing or network is needed.
Run alongside audit.py for the Criterion TSV rows, observation tables and hashes.
Use --rev SHA to pin history and --complete to require every group through SC35.
On the original measuring host --raw also compares the ignored run snapshots.
Source checks flag changes to reviewed code. They do not execute the Rust tests.
"""

import argparse
import csv
import hashlib
import io
import json
import math
import posixpath
import re
import shlex
import subprocess
from collections import Counter, defaultdict
from fractions import Fraction
from functools import lru_cache
from pathlib import Path
from statistics import median, quantiles

ROOT = "reports/sumcheck"
RAW = Path("target/bench-runs")
SHAPES = ("linear holdout extension degree0 product square shared_square cubic factored "
          "shared expanded unused degree8 flat mixed mixed10 permuted constant").split()
SIZES = (8, 12, 16, 18)
TRIALS = {
    "SC10D": "reference default with_claim prepared",
    "SC11": "reference default with_claim eq_split eq_stream",
    "SC12": "reference default packed delay2 delay4 stream",
    "SC13": "reference batch factored_batch",
    "SC14": "reference default prepared with_claim scalar deferred simd scalar_hint deferred_hint simd_hint scalar_prepare deferred_prepare simd_prepare",
    "SC15": "reference default prepared workers2 workers4 workers8 fine4 coarse4 prepared2 prepared4 prepared8",
    "SC17": "sweep sweep_rev",
    "SC18": "reference default prepared sel sel_scalar sel_stream sel_split sel_simd sel_dense sel_compact",
    "SC18B": "reference batch factored_batch dots",
    "SC18C": "reference default forms_materialize forms_recompute",
    "SC20": ("reference default prepared eq_split eq_stream forms_materialize forms_recompute "
             "eq_split_prepare eq_stream_prepare forms_materialize_prepare forms_recompute_prepare"),
    "SC21": "reference prepared sel_split sel_packed",
    "SC22": "reference default with_claim prepared monomial_iter monomial_balanced monomial_interp",
    "SC23": "grid grid_rev",
    "SC24": "previous selected",
    "SC26": "reference prepared sel_split sel_simd sel_packed sel_blocks sel_blocks_simd sel_masks3 sel_masks4",
    "SC27": "partscan1 partscan2 partscan4 partscan8 partscan4_fine partscan4_coarse",
    "SC28": ("reference direct_sum serial serial_direct_sum batch batch_direct_sum "
             "factored_batch factored_batch_direct_sum dots dots_direct_sum"),
    "SC29": "reference default prepared scale_simd scale_threads4 scale_threads8 scale_generic4",
    "SC32": "reference default with_claim prepared",
    "SC33": ("reference prepared scale_simd scale_threads4 scale_threads8 scale_masks3 scale_masks4 "
             "scale_masks3_threads4 scale_masks3_threads8 scale_masks4_threads4 scale_masks4_threads8"),
    "SC34": "worker_grid worker_grid_rev",
    "SC35": "confirm_grid confirm_grid_rev confirm_grid confirm_grid_rev",
}
STEPS = {"SC10D", *(f"SC{i}" for i in range(11, 36)), "SC18B", "SC18C"}


def check(condition, *details):
    """Provide context on the first invalid evidence item."""
    if not condition:
        raise ValueError(" ".join(map(str, details)))


def git(*args):
    """Read immutable Git objects without switching the working tree."""
    return subprocess.check_output(["git", *args])


@lru_cache(maxsize=32)
def blob(rev, path):
    """Return one report file stored in the chosen tree."""
    return git("show", f"{rev}:{ROOT}/{path}")


def tsv(data):
    """Read a tab-separated artifact from bytes."""
    return csv.DictReader(io.StringIO(data.decode()), delimiter="\t")


def rows(text):
    """Parse Markdown index and tracker table rows with SC identifiers."""
    return [[x.strip() for x in line.strip("|").split("|")] for line in text.splitlines()
            if re.match(r"^\| SC(?:10D|1[1-9]|2[0-9]|3[0-5])", line)]


def links(rev, paths, name):
    """Resolve local Markdown targets against the pinned tree, including code links."""
    text = blob(rev, name).decode()
    check("/Users/" not in text and "REPORTCOMMIT" not in text, name, "private or unresolved link")
    for href in re.findall(r"\]\(([^)]+)\)", text):
        if href.startswith(("http:", "https:", "#")):
            continue
        rel, _, anchor = href.partition("#")
        target = posixpath.normpath(posixpath.join(ROOT, posixpath.dirname(name), rel))
        check(target in paths or any(p.startswith(target.rstrip("/") + "/") for p in paths),
              name, "broken local link", href)
        if anchor and target.endswith(".md"):
            doc = git("show", f"{rev}:{target}").decode()
            headings = [re.sub(r"[^\w -]", "", h.lower()).strip().replace(" ", "-")
                        for h in re.findall(r"^#+ (.+)$", doc, re.M)]
            check(anchor in headings, name, "missing heading", href)
    return text


def cases(shapes, stages=("total",), large=()):
    """Enumerate valid shape/stage/size IDs before applying the recorded filter."""
    return {f"sumcheck/{shape}/{stage}/{n}" for shape in shapes for stage in stages for n in SIZES
            if n != 18 or shape in large}


def grid_catalog():
    """Enumerate all serial controls and direct requests at sixteen variables."""
    requests = {"base_full_1"}
    for method in ("scalar", "defer", "simd"):
        for delivery in ("full","compact"):
            for workers in (1,2,4,8):
                requests.add(f"{method}_{delivery}_{workers}")
    return {f"sumcheck/grid/{shape}/{claim}_{suffix}/16" for suffix in requests
            for shape in ("product","cubic","extension","mixed") for claim in ("none","hint","prepare")}


def grid_table(rev, pair):
    """Match every published grid request to its own claim-path control on both orders."""
    required = grid_catalog()
    seen = set()
    for row in tsv(blob(rev,"grid.tsv")):
        name = "_".join(row[k] for k in ("claim","method","delivery","workers"))
        base = row["claim"] + "_base_full_1"
        key = f"sumcheck/grid/{row['shape']}/{name}/16"
        control = f"sumcheck/grid/{row['shape']}/{base}/16"
        check(name == row["mode"] and base == row["control"] and key in required and key not in seen,
              key, "variant or control")
        seen.add(key)
        ratios = []
        for label,mode in (("forward","grid"),("reverse","grid_rev")):
            measured = pair[mode]
            ratio = measured[control]/measured[key]
            ratios.append(ratio)
            check(row[label+"_control_us"] == f"{measured[control]/1000:.7f}", key,label,"control")
            check(row[label+"_us"] == f"{measured[key]/1000:.7f}", key,label,"time")
            check(row[label+"_x"] == f"{ratio:.6f}", key,label,"ratio")
        check(row["min_x"] == f"{min(ratios):.6f}", key,"minimum ratio")
    check(seen == required and len(seen) == 300, "SC23 incomplete grid")


def selection_catalog():
    """Enumerate all held-out defaults, pre-threshold inputs and fallback controls."""
    shapes = "product square unused cubic extension mixed permuted constant shared_square degree8 mixed10".split()
    larger = {"product", "cubic", "mixed", "mixed10"}
    return {f"sumcheck/check_{shape}/{stage}/{n}" for shape in shapes
            for stage in ("total", "supplied", "prepare")
            for n in (7, 8, 12, 16, 18) if n != 18 or shape in larger}


def selection_source(impl):
    """Check that the measured arms use the held-out seed and explicit serial controls."""
    root = impl + ":crates/sumcheck/benches/"
    support = git("show", root + "support/selection.rs").decode()
    harness = git("show", root + "sumcheck.rs").decode()
    compact = re.sub(r"\s+", "", support)
    check("0x71b4983a26d51ce7" in compact.replace("_", "") and
          all("Engine::" + name in compact for name in ("Default", "WithClaim", "Prepared", "OldHint")),
          "SC24 held-out seed or claim controls")
    check("Engine::Workers{count:1," in compact and "prepare:engine.prepares()" in compact and
          "Engine::OldHint" in harness and ".with_workers(1)" in re.sub(r"\s+", "", harness),
          "SC24 changed previous-policy control")
    check(len(selection_catalog()) == 144, "SC24 held-out catalog size")


def driver_source(impl):
    """Check SC25 for the public entry point, its guide and callback coverage."""
    root = impl + ":crates/sumcheck/"
    source = git("show", root + "src/driver.rs").decode()
    exports = git("show", root + "src/lib.rs").decode()
    guide = git("show", root + "README.md").decode()
    tests = git("show", root + "tests/driver.rs").decode()
    check(all(name in source and name in exports and name in guide and name in tests
              for name in ("Delivery", "run_interactive")), "SC25 missing driver API, guide or tests")
    check("pub fn run_interactive" in source and "pub enum Delivery" in source and
          "Delivery::Full" in tests and "Delivery::Compressed" in tests and tests.count("#[test]") >= 4,
          "SC25 missing driver delivery coverage")
    limits = git("show", root + "tests/limits.rs").decode()
    public = git("grep", "-l", "-E", r"pub (const )?fn first_fold_bytes\(", impl, "--",
                 ":(top,glob)crates/sumcheck/src/**/*.rs").decode().splitlines()
    check(public and "first_fold_bytes" in guide and "first_fold_bytes" in limits
          and "ResourceLimit" in limits and limits.count("#[test]") >= 3,
          "SC25 missing capacity estimator, guide or boundary coverage")
    print("SC25", tests.count("#[test]"), "driver tests,", limits.count("#[test]"),
          "capacity tests in source, no timing series")


def new_catalog(group, mode):
    """Enumerate SC26–29 dense selector, parallel scan, independent claim and scaling workloads."""
    if group == "SC34":
        shapes = ("product", "cubic", "mixed", "extension", "mixed10")
        variants = [(s, "simd") for s in shapes]
        variants += [(s, m) for s in ("mixed", "mixed10") for m in ("masks3", "masks4")]
        limits = [(1, 2048)] + [(w, 1 << exponent) for w in range(2, 17) for exponent in range(8, 15)]
        ids = {f"sumcheck/worker_grid/{shape}/{method}_w{w:02}_m{minimum}/18"
               for shape, method in variants for w, minimum in limits}
        check(len(ids) == 954, group, "worker grid cardinality")
        return ids
    if group == "SC26":
        return cases(["fast_selectors"], large=["fast_selectors"])
    if group == "SC27":
        return {f"sumcheck/partscan_{shape}/{stage}/{n}"
                for shape in ("product","cubic","mixed","extension")
                for stage in ("prepare","supplied") for n in (12,16,18)}
    if group == "SC28":
        singles = ["claimscan_" + s for s in "product square cubic mixed permuted extension constant".split()]
        batches = ["claimbatch_shared", "claimbatch_disjoint"]
        individual = cases(singles, ("claim", "total"), singles)
        batch = cases(batches, large=batches)
        if mode == "reference":
            return individual | batch
        return individual if mode == "direct_sum" else batch
    if group == "SC33":
        return {f"sumcheck/scale_{shape}/total/{n}" for shape in ("mixed", "mixed10")
                for n in (8, 12, 16, 18, 20)}
    if group == "SC29":
        return {f"sumcheck/scale_{shape}/total/{n}"
                for shape in ("product","cubic","mixed","extension","mixed10") for n in (16,18,20)}
    return None


def expected_ids(group, mode, pattern):
    """Derive expected coverage without trusting any sampled ID list."""
    both = ("total", "supplied")
    forms = "forms_factored forms_shared forms_expanded".split()
    prepared_shapes = (["equality"] if mode.startswith("eq_") else forms if mode.startswith("forms_")
                       else ["equality", *forms])
    monomials = [f"monomial{n}" for n in (4,5,8,12,16)]
    new = new_catalog(group, mode)
    if group == "SC32":
        # Restrict the final measurement to the original 18 fixtures. Other
        # benchmarks now share these stage names and variable counts.
        catalog = cases(SHAPES, both, ["mixed10"])
    elif new is not None:
        catalog = new
    elif group == "SC24":
        catalog = selection_catalog()
    elif group == "SC22":
        catalog = cases(monomials, ("total",) if mode == "prepared" else both)
    elif group == "SC23":
        catalog = grid_catalog()
    elif group == "SC20":
        catalog = cases(["equality", *forms], large=["equality", *forms])
    elif group == "SC21":
        catalog = cases(["packed_selectors"], ("total","ready"), ["packed_selectors"])
    elif mode in ("sweep", "sweep_rev"):
        catalog = {f"sumcheck/search/{shape}/mask{m:03}/{n}" for shape in SHAPES
                   for m in range(768) for n in SIZES if n != 18 or shape == "mixed10"}
    elif group == "SC11" or "equality" in pattern:
        catalog = cases(["equality"], both, ["equality"])
    elif group == "SC12":
        catalog = cases(["stream10"], both, ["stream10"])
    elif group in ("SC13", "SC18B") or "batch" in pattern:
        catalog = cases(["batch_shared", "batch_disjoint"], both)
    elif group == "SC18" or "selectors" in pattern:
        catalog = cases(["selectors"], ["total"], ["selectors"])
    elif group == "SC18C" or "forms_" in pattern:
        names = ["forms_" + x for x in ("factored", "shared", "expanded")]
        catalog = cases(names, both, names)
    else:
        stages = ["total"] if mode.startswith("prepared") or mode.endswith("_prepare") else [
            "total", "supplied", "first", "bind", "claim", "later", "delivery", "convert", "terminal"]
        catalog = cases(SHAPES, stages, ["mixed10"])
    selected = re.compile(pattern).search
    chosen = {key for key in catalog if selected(key)}
    direct = "product square cubic extension mixed permuted unused constant".split()
    prepared = mode.startswith("prepared") or mode.endswith("_prepare")
    workers = "product cubic mixed10 degree8 shared_square".split()
    mandatory = {
        "SC10D": cases(SHAPES, large=["mixed10"]),
        "SC32": cases(SHAPES, ("total",) if mode == "prepared" else both, ["mixed10"]),
        "SC11": cases(["equality"], both, ["equality"]),
        "SC12": cases(["stream10"], both, ["stream10"]),
        "SC13": cases(["batch_shared", "batch_disjoint"], both),
        "SC14": cases(direct, ("total",) if prepared else both),
        "SC15": cases(workers, large=["mixed10"]),
        "SC18": cases(["selectors"], large=["selectors"]),
        "SC18B": cases(["batch_shared", "batch_disjoint"], both),
        "SC18C": cases(forms, both, forms),
        "SC20": cases(prepared_shapes, large=prepared_shapes),
        "SC21": cases(["packed_selectors"], ("total","ready"), ["packed_selectors"]),
        "SC22": cases(monomials, ("total",) if mode == "prepared" else both),
        "SC23": grid_catalog(),
        "SC24": selection_catalog(),
    }
    if group == "SC32":
        check(len(SHAPES) == 18 and len(chosen) == (55 if mode == "prepared" else 110),
              group, mode, "original fixture coverage")
        others = ("equality", "selectors", "stream10", "packed_selectors", "fast_selectors",
                  "batch_shared", "forms_factored", "monomial8", "claimscan_product", "check_product")
        check(not any(selected(k) for k in cases(others, both, others)),
              group, mode, "filter also selects other fixtures")
    if group == "SC17" and any(k.endswith("/8") for k in chosen):
        check(len(chosen) == 768 * len(SHAPES) and all(k.endswith("/8") for k in chosen),
              group, mode, "incomplete sweep or extra dimensions")
    if new is not None:
        mandatory[group] = new
    if group in mandatory:
        check(chosen == mandatory[group], group, mode, "stage or dimension omitted")
    return chosen


def median_ns(s):
    """Reconstruct filtered medians independently for the configuration sweep."""
    values = [t/n for t,n in zip(s["times"], s["iters"])]
    q1, _, q3 = quantiles(values, n=4, method="inclusive")
    margin = 3 * (q3 - q1)
    return median(v for v in values if q1 - margin <= v <= q3 + margin)


def acceptance(rev):
    """Check original coverage and isolated combinations against the acceptance workloads."""
    baseline = json.loads(blob(rev, "runs/sc02-base.json"))
    names = set(SHAPES) - {"holdout","extension","degree0"}
    stages = ("total","supplied","claim","first","bind","later","terminal","convert")
    expected = cases(names, stages, ["mixed10"])
    expected.update(f"workload/product_sumcheck_round_binary64-quadratic128/{n}" for n in SIZES[:3])
    expected.update(("sumcheck/scaling/base", "sumcheck/scaling/wide"))
    check(set(baseline["samples"]) == expected, "SC02 baseline acceptance stages")
    shapes = {}
    groups = [
        ("reference", "square shared_square mixed mixed10 product cubic permuted constant linear flat expanded factored degree8"),
        ("native", "mixed mixed10 permuted constant flat expanded factored degree8 linear shared_square cubic"),
        ("fused", "mixed mixed10 permuted constant product cubic"),
        ("native+fused", "mixed mixed10 permuted constant"),
        ("schedule squares schedule+squares prune+squares", "square shared_square"),
        ("native+squares", "shared_square"),
        ("q3 q3+compressed q2 q2+compressed q2+fused q2+fused+compressed", "product square"),
        ("c7 c7+compressed c7+fused c7+native c7+native+fused c7+fused+compressed", "cubic mixed permuted"),
        ("alpha alpha+compressed", "cubic"),
    ]
    for methods,work in groups:
        for method in methods.split():
            shapes[method] = cases(work.split(), large=["mixed10"])
    for filename in ("010-sc10a.md", "011-sc10b.md"):
        combo = filename.startswith("010")
        text = blob(rev, filename).decode()
        names = re.findall(r"\]\(runs/([^/)]+)\.json\)", text)
        impl = re.search(r"Implementation .([0-9a-f]{40})", text).group(1)
        order, settings = [], None
        for name in names:
            run = json.loads(blob(rev, "runs/"+name+".json"))
            method = run["source"]["sumcheck"]
            check(run["source"]["revision"] == impl and not run["source"]["status"], name, "source")
            settings = settings or run["settings"]
            check(settings == run["settings"], name, "unmatched combination settings")
            expected = shapes[method] if combo else cases(SHAPES, ("total","supplied"), ["mixed10"])
            check(set(run["samples"]) == expected, name, "combination coverage")
            order.append(method)
        if combo:
            check(len(order) == 50 and set(order[:23]) == set(shapes) and
                  order[:23] == order[23:46][::-1] and order[46:] == ["c7","c7+native","c7+native","c7"],
                  "SC10A combined controls, reversals or repeats")
        else:
            check(order == ["reference","default","with_claim","with_claim","default","reference"],
                  "SC10B paired constructor comparisons")
    print("SC02 373 baseline cases, SC10A 23 methods in both orders + four repeats, SC10B 55 cases × two stages")


def combined_cpu(rev, has_sweep=True):
    """Match the explicit CPU option space to differential tests and the sweep source."""
    def source(relative):
        """Remove formatting trivia while keeping Rust expressions for direct review."""
        raw = git("show", rev + ":crates/sumcheck/" + relative).decode()
        raw = re.sub(r"//[^\n]*", "", raw)
        return re.sub(r",(?=[}\])])", "", re.sub(r"\s+", "", raw))

    def contains(text, *tokens):
        """Require the reviewed matrix, oracle and delivery checks in the specified source."""
        for token in tokens:
            check(token in text, rev[:10], "review changed CPU matrix anchor", token)

    products = "Schoolbook,QuadraticThree,QuadraticClaim,CubicClaim,CubicAlpha,Interpolate"
    bits = "schedule prune squares native fuse".split()
    trials = source("tests/differential.rs")
    contains(trials, "forproductin["+products+"]", "formaskin0..64",
             *(f"{bit}:mask&{1<<j}!=0" for j,bit in enumerate(bits)),
             "(mask&32!=0).then_some(claims[0])", "Prover::with_options(c,n,tables,options,claim)",
             "forjin0..=d", "assert_eq!(g.evaluate(x),evaluate(&prefix))",
             "assert_eq!(g,messages[i]", "full.receive_round(g)", "compact.receive_compressed(",
             "assert_eq!(full.claim(),claims[i+1])", "assert_eq!(compact.claim(),claims[i+1])",
             "assert_eq!(prover.finish().unwrap(),inputs)", "terminal.check(c,&inputs)")
    masks = {(block << 7) + (fmt << 6) + config
             for block in range(len(products.split(","))) for config in range(64) for fmt in (0,1)}
    check(masks == set(range(768)), "uncovered combined modes")
    if not has_sweep:
        print("Source coverage", rev[:10], "384 prover requests × two delivery formats")
        return
    search = source("benches/support/search.rs")
    contains(search, "["+products+"][code>>7]", "letenabled=|bit:usize|code&bit!=0",
             *(f"{bit}:enabled({1<<j})" for j,bit in enumerate(bits)),
             "ifenabled(32){Engine::Explicit(options)}else{Engine::Unhinted(options)}",
             "(engine,enabled(64))", "(0..768)", "workloads.reverse()", "codes.reverse()",
             "Instance::checked(f,engine,compressed)", "initial_claim(x.circuit,n,black_box(&x.tables))",
             "x.proof(sum)")
    harness = source("benches/sumcheck.rs")
    contains(harness, "Engine::Unhinted(options)=>", "Engine::Explicit(options)=>",
             "Prover::with_options(self.circuit,n,&self.tables,options,None)",
             "Prover::with_options(self.circuit,n,&self.tables,options,Some(sum))",
             "assert_eq!(g,reference.round_polynomial().unwrap())",
             "assert_eq!(p.finish().unwrap(),instance.openings)",
             "assert_eq!(reference.finish().unwrap(),instance.openings)",
             "final_claim.check(self.circuit,black_box(&self.openings))")
    for engine, hint in (("Unhinted", "None"), ("Explicit", "Some(sum)")):
        check(re.search(r"Engine::"+engine+r"\(options\)=>\{?Prover::with_options\(self.circuit,n,&self.tables,options,"+
                        re.escape(hint)+r"\)", harness), rev[:10], "hint dispatch", engine)
    print("Source coverage", rev[:10], "all 768 option IDs align with the differential tests")


def matrix(rev, pair):
    """Check all paired masks, bit labels, medians and ratios against the two recordings."""
    rows_seen = set()
    ranked = defaultdict(list)
    products = "schoolbook q3 q2 c7 alpha interpolate".split()
    bits = "schedule prune squares native fuse hint compressed".split()
    for row in tsv(blob(rev, "matrix.tsv")):
        shape, mask = row["shape"], row["mask"]
        code = int(mask[4:])
        key = f"sumcheck/search/{shape}/{mask}/8"
        check(key not in rows_seen and 0 <= code < 768 and mask == f"mask{code:03}", key)
        rows_seen.add(key)
        check(row["product"] == products[code // 128], key, "product")
        check([row[b] for b in bits] == [str((code >> j) & 1) for j in range(7)], key, "flags")
        ratios = []
        for label, mode in (("forward", "sweep"), ("reverse", "sweep_rev")):
            times = pair[mode]
            ratio = times[f"sumcheck/search/{shape}/mask000/8"] / times[key]
            ratios.append(ratio)
            check(row[label + "_us"] == f"{times[key]/1e3:.7f}", key, label, "time")
            check(row[label + "_x"] == f"{ratio:.6f}", key, label, "ratio")
        if code:
            ranked[shape].append((-float(row["min_x"]), mask))
        check(row["min_x"] == f"{min(ratios):.6f}", key, "ranking")
    check(len(rows_seen) == len(SHAPES) * 768, "SC17 incomplete matrix")
    return {f"sumcheck/search/{shape}/{mask}/{n}" for shape in SHAPES
            for mask in {"mask000", *(entry[1] for entry in sorted(ranked[shape])[:3])}
            for n in ((12,16,18) if shape == "mixed10" else (12,16))}


def sweep_tables(text, sweep, confirmation):
    """Recompute every SC17 ranking and SC17B comparison from unrounded per-order medians."""
    bits = "schedule prune squares native fuse hint compressed".split()
    products = "schoolbook q3 q2 c7 alpha interpolate".split()
    descriptive, larger = [], []
    for shape in SHAPES:
        ranking = []
        prefix = f"sumcheck/search/{shape}/"
        for code in range(768):
            mask = f"mask{code:03}"
            key = prefix + mask + "/8"
            values = [sweep[mode][key] for mode in ("sweep","sweep_rev")]
            ratios = [sweep[mode][prefix+"mask000/8"] / value
                      for mode, value in zip(("sweep","sweep_rev"), values)]
            ranking.append((-min(ratios), code, values, ratios))
        for rank, (negative, code, values, ratios) in enumerate(sorted(ranking)[:3], 1):
            flags = [label for j,label in enumerate(bits) if code & (1 << j)]
            descriptive.append((shape, str(rank), f"mask{code:03}", "+".join([products[code//128], *flags]),
                                *(f"{value/1000:.4f}" for value in values),
                                *(f"{ratio:.4f}×" for ratio in [*ratios, -negative])))
    outcomes = Counter()
    for key in confirmation["sweep"]:
        _, _, shape, mask, n = key.split("/")
        if mask == "mask000":
            continue
        control = key.replace(mask, "mask000")
        cells, ratios = [], []
        for mode in ("sweep", "sweep_rev"):
            times = confirmation[mode]
            a, b = times[control], times[key]
            ratios.append(a/b)
            cells.extend((f"{a/1000:.4f}", f"{b/1000:.4f}", f"{a/b:.4f}×"))
        larger.append((shape,n,mask,*cells))
        outcomes["gains" if min(ratios) > 1 else "losses" if max(ratios) < 1 else "split"] += 1
    actual = []
    for line in text.splitlines():
        if line.startswith("| "):
            parts = tuple(s.strip().strip(chr(96)) for s in line.strip("|").split("|"))
            if len(parts) >= 3 and re.fullmatch(r"mask[0-9]{3}", parts[2]):
                actual.append(parts)
    expected = Counter(descriptive + larger)
    check(len(descriptive) == 54 and len(larger) == 111 and expected == Counter(actual),
          "SC17 published mask rows differ", (expected - Counter(actual)).most_common(1),
          (Counter(actual) - expected).most_common(1))
    print("SC17", len(descriptive), "rankings,", len(larger), "larger comparisons,", dict(outcomes))


def recording(rev, name, impl, raw):
    """Require clean source, matching run identities, raw equivalence and complete samples."""
    run = json.loads(blob(rev, "runs/" + name + ".json"))
    check(run["name"] == name and run["schema_version"] == 1, name, "schema")
    source = run["source"]
    check(source["status"] == "" and source["revision"] == impl, name, "revision")
    if raw:
        path = RAW / name / "run.json"
        check(json.loads(path.read_bytes()) == run, name, "raw recording")
    count = run["settings"]["measurement options"]["sample-size"]
    for key, sample in run["samples"].items():
        units = 1 if key.split("/")[-2] in ("delivery", "terminal") else 1 << int(key.split("/")[-1])
        check(sample["throughput"] == {"Elements": units}, name, key, "throughput")
        check(sample["sampling_mode"] == "Flat" and len(set(sample["iters"])) == 1, name, key, "flat")
        check(len(sample["iters"]) == len(sample["times"]) == count >= 10, name, key, "batches")
        check(all(x > 0 and math.isfinite(x) for x in sample["iters"] + sample["times"])
              and all(int(x) == x for x in sample["iters"]), name, key, "invalid batch")
    return run


def confirmation_source(impl):
    """Check that the measured binary registers the new seed, dimension and opposite orders."""
    def source(name):
        """Read the measured source with line comments and formatting removed."""
        text = git("show", impl + ":crates/sumcheck/benches/" + name).decode()
        code = re.sub(r"//[^\n]*", "", text)
        return re.sub(r",(?=[}\])])", "", re.sub(r"\s+", "", code))

    harness = source("sumcheck.rs")
    scale = source("support/scale.rs")
    check('scale::confirm_grid(c,mode=="confirm_grid_rev")' in harness and '"confirm_grid"' in harness,
          "SC35 benchmark registration")
    check("constCONFIRM_SEED:u64=0x4a98_213d_feb5_0ca7;" in scale and
          'pubfnconfirm_grid(c:&mutCriterion,reverse:bool){grid(c,reverse,"confirm_grid",20,CONFIRM_SEED);}' in scale,
          "SC35 confirmation seed or dimension")
    for token in ('grid(c,reverse,"worker_grid",18,GRID_SEED);',
                  'ifreverse{shapes.reverse();cases.reverse();}',
                  'format!("sumcheck/{suite}/{shape}")', 'Fixture::seeded(shape,n,seed)',
                  'Sample::reference(f)', 'sample.proof(method,|i,g|assert_eq!(g,&trace[i]))'):
        check(token in scale, "SC35 grid or preflight changed", token)


@lru_cache(maxsize=1)
def confirmation_ids(rev):
    """Reconstruct the shortlist from the SC34 timings before examining SC35 samples."""
    full = new_catalog("SC34", "worker_grid")
    orders = [json.loads(blob(rev, "runs/sc34-" + direction + ".json"))["samples"]
              for direction in ("forward", "reverse")]
    check(all(samples.keys() == full for samples in orders), "SC35 needs both complete SC34 grids")
    # Match the exported four-decimal nanoseconds. Ranking on rounded ratios can break ties.
    times = {key: tuple(f"{median_ns(order[key]):.4f}" for order in orders) for key in full}
    seen, groups, universe = set(), defaultdict(list), set()
    for row in tsv(blob(rev, "workers.tsv")):
        key = row["benchmark"]
        check(key in full and key not in seen, "SC35 unexpected or duplicate SC34 row", key)
        seen.add(key)
        _, _, shape, request, _ = key.split("/")
        method, limit = request.split("_", 1)
        baseline = f"sumcheck/worker_grid/{shape}/simd_w01_m2048/18"
        check(times[key] == (row["forward_ns"], row["reverse_ns"]) and
              times[baseline] == (row["serial_simd_forward_ns"], row["serial_simd_reverse_ns"]),
              "SC35 SC34 ranking inputs differ", key)
        universe.add(f"sumcheck/confirm_grid/{shape}/{request}/20")
        if limit != "w01_m2048":
            score = min(Fraction(x) / Fraction(y) for x, y in zip(times[baseline], times[key]))
            groups[shape, method].append((-score, request))
    check(seen == full and len(groups) == 9, "SC35 SC34 grid incomplete")
    selected = set()
    for (shape, method), requests in groups.items():
        check(len(requests) == 105, "SC35 family size", shape, method)
        names = {name for _, name in sorted(requests)[:3]}
        names.update((method + "_w01_m2048", method + "_w04_m2048"))
        selected.update(f"sumcheck/confirm_grid/{shape}/{name}/20" for name in names)
    check(36 <= len(selected) <= 45 and selected <= universe, "SC35 deduplicated shortlist")
    return selected, universe


def criterion(rev, group, impl, text, tracker, raw):
    """Require exact permitted cases per run and reversed order across comparable arms."""
    names = list(dict.fromkeys(re.findall(r"\]\(runs/([^/)]+)\.json\)", text)))
    if not names:
        return 0
    commands = {}
    for line in text.splitlines():
        if "benches/record.py --run " in line:
            args = shlex.split(line)
            commands[args[args.index("--run")+1]] = args
    settings, keys, series, modes, sweep = {}, {}, [], set(), {}
    if group == "SC17":
        check(names == ["sc17-forward","sc17-reverse","sc17b-forward","sc17b-reverse"], group, names)
    if group == "SC23":
        check(names == ["sc23-forward","sc23-reverse"], group, names)
    if group == "SC34":
        check(names == ["sc34-forward", "sc34-reverse"], group, "recording names", names)
        check([row[1] for row in tracker] == TRIALS[group].split(), group, "worker grid tracker")
    if group == "SC35":
        check(names == ["sc35-forward", "sc35-reverse", "sc35-full-forward", "sc35-full-reverse"],
              group, "recording names", names)
        check([row[1] for row in tracker] == TRIALS[group].split(), group, "confirmation tracker")
        for name, row in zip(names, tracker):
            check(name in row[-1], group, "wrong tracker recording", name, row[-1])
        confirmation_source(impl)
        shortlist, universe = confirmation_ids(rev)
    grid, confirmation = {}, {}
    by_mode = defaultdict(Counter)
    for name in names:
        run = recording(rev, name, impl, raw)
        mode = run["source"]["sumcheck"]
        modes.add(mode)
        cohort = "larger" if name.startswith("sc17b-") else "primary"
        common = settings.setdefault(cohort, run["settings"])
        check(common == run["settings"], group, name, "incompatible settings")
        if group == "SC32":
            check(common["Cargo features"] == [], name, "final CPU rerun must use default features")
        if group in ("SC15","SC23","SC24","SC27","SC29","SC33"):
            check("kyet-sumcheck/parallel" in common["Cargo features"], name, "worker feature")
        if group == "SC34":
            check(mode == ("worker_grid" if name == "sc34-forward" else "worker_grid_rev"),
                  name, "wrong grid direction", mode)
            check(common["Cargo features"] == ["kyet-sumcheck/parallel"], name, "worker grid features")
        if group == "SC35":
            check(mode == ("confirm_grid_rev" if name.endswith("-reverse") else "confirm_grid"),
                  name, "wrong confirmation direction", mode)
            check(common["Cargo features"] == ["kyet-sumcheck/parallel"], name, "confirmation features")
            check(common["measurement options"] == {
                "measurement-time": 0.06, "warm-up-time": 0.02, "sample-size": 10, "nresamples": 1000,
            }, name, "confirmation sampling settings")
        check(name in commands, name, "missing reproduction command")
        args = commands[name]
        enabled = args[args.index("--features")+1].split(",") if "--features" in args else []
        check(sorted(enabled) == common["Cargo features"], name, "reproduction features")
        check("KYET_SUMCHECK=" + mode in args and args[args.index("--filter")+1] == run["filter"],
              name, "reproduction mode or filter")
        for option, value in common["measurement options"].items():
            if value is not None:
                check(float(args[args.index("--"+option)+1]) == value, name, option)
        if group == "SC35":
            matches = re.compile(run["filter"]).search
            if name.startswith("sc35-full-"):
                check(run["filter"] == "^sumcheck/confirm_grid/", name, "SC35 full grid filter")
                expected = universe
            else:
                expected = shortlist
            check({key for key in universe if matches(key)} == expected, name, "SC35 filtered case set")
        else:
            expected = expected_ids(group, mode, run["filter"])
        actual = set(run["samples"])
        check(actual and expected == actual, name, "wrong case IDs", sorted(actual ^ expected)[:5])
        keys[name] = actual
        by_mode[mode].update(actual)
        if group == "SC17":
            check(mode == ("sweep_rev" if name.endswith("-reverse") else "sweep"), name, "wrong direction")
        if group == "SC23":
            check(mode == ("grid_rev" if name.endswith("-reverse") else "grid"), name, "wrong direction")
            grid[mode] = {k:median_ns(s) for k,s in run["samples"].items()}
        if mode in ("sweep", "sweep_rev"):
            pair = confirmation if cohort == "larger" else sweep
            pair[mode] = {k:median_ns(s) for k,s in run["samples"].items()}
        series.append((mode.removesuffix("_rev"), run["filter"]))
    check(set(TRIALS.get(group,"").split()) <= modes, group, "missing methods",
          set(TRIALS.get(group,"").split()) - modes)
    if group in TRIALS and group not in ("SC17","SC23","SC34","SC35"):
        check(modes == {row[1] for row in tracker} == set(TRIALS[group].split())
              and len(modes) == len(tracker), group, "unexpected or untracked variants")
        first = {"SC24":"previous","SC27":"partscan1"}.get(group,"reference")
        check(series[0][0] == first and all(c == 2 for m in by_mode.values() for c in m.values()),
              group, "expected", first, "first and two observations per variant and case")
    if group == "SC32":
        check(len(names) == 8 and sum(map(len,keys.values())) == 770, group, "final row or run count")
    if group == "SC24":
        selection_source(impl)
    if group in ("SC29", "SC33"):
        source = git("show", impl + ":crates/sumcheck/benches/support/scale.rs").decode()
        code = re.sub(r"//[^\n]*", "", source)
        check("0x6a09e667c39d52f1" in code.lower().replace("_","") and "Fixture::seeded(" in code,
              group, "unexpected scaling fixture or seed")
    if group == "SC17":
        check(set(sweep) == {"sweep","sweep_rev"}, group, "missing sweep direction")
        shortlist = matrix(rev, sweep)
        check(len(shortlist) == 148 and keys[names[2]] == keys[names[3]] == shortlist,
              "SC17B expected three six-decimal top nonbaseline masks and mask000 per shape")
        check(keys[names[0]] == keys[names[1]] == set(sweep["sweep"]), "SC17 screen coverage")
        sweep_tables(text, sweep, confirmation)
        combined_cpu(impl)
    if group == "SC23":
        grid_table(rev, grid)
    if raw:
        stamps = [(RAW / n / "run.json").stat().st_mtime_ns for n in names]
        check(stamps == sorted(stamps), group, "run order differs from metadata")
    # SC17 and SC35 use separate filters for each pair. Only SC17 changes sampling settings.
    cohorts = (series[:2], series[2:]) if group in ("SC17", "SC35") else (series,)
    for items in cohorts:
        half = len(items)//2
        check(items == items[::-1] and len(items) == 2*half and len(set(items[:half])) == half,
              group, "unbalanced variant or filter order", items)
    print(group, len(names), "runs,", sum(map(len, keys.values())), "case rows, matched directions")
    return len(names)


def device(rev, impl, raw):
    """Check the Metal comparison as two complete paired sets, including unavailable arms."""
    pair = []
    sizes = [(n,k) for k in (2,10) for n in SIZES]
    for reverse in (False,True):
        name = "sc16-reverse" if reverse else "sc16-forward"
        # Undo Git-safe quoting of the final empty field before checking the captured bytes.
        data = blob(rev, "device/" + name + ".tsv").replace(b'\t""\n', b'\t\n')
        meta = blob(rev, "device/" + name + ".json")
        run = json.loads(meta)
        check(run["name"] == name and run["revision"] == impl and not run["status"], name, "source")
        check(hashlib.sha256(data).hexdigest() == run["samples_sha256"], name, "TSV checksum")
        check(run["options"]["reverse"] is reverse, name, "direction")
        if raw:
            check(data == (RAW / name / "samples.tsv").read_bytes() and
                  meta == (RAW / name / "run.json").read_bytes(), name, "raw snapshot")
        expected = []
        for n,k in sizes[::-1] if reverse else sizes:
            case = run["cases"][f"{n}/{k}"]
            modes = ["cpu"]
            if "unavailable" not in case:
                for width in (["u32"] if "unsupported_u64" in case else ["u32","u64"]):
                    for suffix in ("full","resident"):
                        mode = width + "_" + suffix
                        check(int(case["verified_"+mode]) == k << (n-1), name, n,k, mode)
                        modes.append(mode)
            for mode in modes[::-1] if reverse else modes:
                expected.extend((n,k,mode,i) for i in range(run["options"]["samples"]))
        recorded = []
        for row in tsv(data):
            total = int(row["elapsed_ns"])
            sections = sum(int(row[key] or 0) for key in ["alloc_ns","pack_ns","submit_ns","wait_ns","readback_ns"])
            check(total > 0 and 0 <= sections <= total, name, "duration")
            if row["mode"].endswith("_full"):
                check(sections == total, name, "incomplete host boundary")
            recorded.append((int(row["variables"]),int(row["columns"]),row["mode"],int(row["sample"])))
        check(recorded == expected, name, "case order or sample coverage")
        pair.append(({k:run[k] for k in ("settings","cpu","platform","ram","seed")},
                     run["options"]["warmup"], set(recorded),
                     {k:(v.get("device"),v["fixture_sha256"]) for k,v in run["cases"].items()}))
    check(pair[0] == pair[1], "SC16 unmatched trial")
    print("SC16", 2*len(pair[0][2]), "device/CPU samples")


def pair_ids(features, pattern):
    """Enumerate the complete ordered interleaved proof catalog before applying the CLI filter."""
    normal = ["reference/default", "default/default", "reference/prepared", "default/prepared"]
    direct = {"product", "square", "unused", "cubic", "mixed", "permuted", "extension"}
    workers = any(flag.split("/")[-1] == "parallel" for flag in features)
    result = []
    for shape in SHAPES:
        for n in SIZES:
            if n == 18 and shape != "mixed10":
                continue
            suffixes = normal.copy()
            if shape in direct:
                suffixes += ["prepared/" + m + "_prepare" for m in ("scalar", "deferred", "simd")]
            if workers:
                suffixes += ["prepared/prepared" + n for n in ("2", "4", "8")]
            if shape == "mixed10":
                suffixes.append("prepared/selector")
            result.extend(f"{shape}/{n}/{suffix}" for suffix in suffixes)
            if shape == "mixed10":
                result.extend(f"stream10/{n}/reference/{mode}" for mode in ("packed", "delay2", "delay4", "stream"))
    return [case for case in result if re.search(pattern, case)]


def paired_samples(keys, blocks, summary):
    """Rebuild all paired statistics directly from individual ABBA and BAAB blocks."""
    raw, stats = tsv(blocks), tsv(summary)
    check(raw.fieldnames == "case repeat order it0 ns0 it1 ns1 it2 ns2 it3 ns3".split(),
          "SC19 raw header")
    check(stats.fieldnames == ("case baseline_ns candidate_ns ratio_of_medians paired_speedup "
                               "abba_speedup baab_speedup paired_mad candidate_faster_pairs").split(),
          "SC19 summary header")
    results = {}
    for case in keys:
        av, bv, ratios, paired = [], [], defaultdict(list), []
        for j in range(10):
            orders = ("BAAB", "ABBA") if j % 2 else ("ABBA", "BAAB")
            for order in orders:
                row = next(raw, None)
                check(row and None not in row and (row["case"], row["repeat"], row["order"]) ==
                      (case, str(j), order), case, j, order, "case sequence")
                it = [int(row[f"it{i}"]) for i in range(4)]
                ns = [int(row[f"ns{i}"]) for i in range(4)]
                check(min(ns) >= 1_000_000 and all(x > 0 and not x & (x + 1) for x in it),
                      case, j, order, "block size or iteration chunk")
                per_call = [t/n for t,n in zip(ns, it)]
                ends, middle = (per_call[0]+per_call[3])/2, (per_call[1]+per_call[2])/2
                a,b = (ends, middle) if order == "ABBA" else (middle, ends)
                av.append(a)
                bv.append(b)
                ratios[order].append(a/b)
            paired.append(math.sqrt(ratios["ABBA"][-1] * ratios["BAAB"][-1]))
        center = median(paired)
        expected = dict(baseline_ns=median(av), candidate_ns=median(bv), paired_speedup=center,
                        ratio_of_medians=median(av)/median(bv), abba_speedup=median(ratios["ABBA"]),
                        baab_speedup=median(ratios["BAAB"]), paired_mad=median(abs(x-center) for x in paired),
                        candidate_faster_pairs=sum(x>1 for x in paired))
        row = next(stats, None)
        check(row and None not in row and row["case"] == case and row.keys() == {"case", *expected},
              case, "summary header or order")
        for field,value in expected.items():
            check(math.isclose(float(row[field]), value, rel_tol=1e-12, abs_tol=1e-14),
                  case, field, "published", row[field], "expected", value)
        results[case] = center, expected["abba_speedup"], expected["baab_speedup"]
    check(next(raw, None) is None and next(stats, None) is None, "unexpected trailing pair rows")
    return results


def paired_overview(report, results):
    """Check all published SC19 family counts in the control deviation scale."""
    groups = defaultdict(list)
    for case, (center, abba, baab) in results.items():
        name = " → ".join(case.split("/")[2:])
        deviation = max(center, 1 / center) - 1
        groups[name].append((center, deviation, min(abba,baab) < 1 < max(abba,baab)))
    controls = sorted(d for _,d,_ in groups["default → default"])
    check(len(controls) == 55, "SC19 identical-engine coverage")
    # Keep the threshold in deviation units. Inverting it again can move a
    # boundary observation a floating-point step outside its own band.
    band = controls[(19 * len(controls) + 19) // 20 - 1]
    measured = set()
    for line in report.splitlines():
        if not line.startswith("| "):
            continue
        cells = [x.strip() for x in line.strip("|").split("|")]
        name = cells[0]
        if name not in groups:
            continue
        group = groups[name]
        expected = [len(group), sum(c > 1 for c,_,_ in group), sum(c < 1 for c,_,_ in group),
                    sum(split for _,_,split in group), sum(c > 1 and d > band for c,d,_ in group),
                    sum(c < 1 and d > band for c,d,_ in group)]
        check(name not in measured and cells[1:] == list(map(str,expected)),
              "SC19 family counts", name, "expected", expected, "found", cells[1:])
        measured.add(name)
    check(measured == groups.keys(), "SC19 missing family", groups.keys()-measured)


def interleaved(rev, paths, impl, raw, report):
    """Find committed paired artifacts by format and SHA-256, independent of file layout."""
    candidates = [p[len(ROOT)+1:] for p in paths if p.startswith(ROOT+"/interleaved/")]
    archives = {}
    for path in candidates:
        if path.endswith(".tsv") and path != "matrix.tsv":
            data = blob(rev, path)
            archives[hashlib.sha256(data).hexdigest()] = data
    claimed, results = set(), {}
    for path in sorted(candidates):
        if not path.endswith(".json"):
            continue
        meta = blob(rev, path)
        rec = json.loads(meta)
        check(isinstance(rec, dict) and rec.get("format") == "kyet-paired-v1",
              path, "unexpected manifest format")
        name = rec["name"]
        check(rec["complete"] is True and rec["source"] ==
              {"revision":impl, "status":"", "sumcheck":"interleaved"}, name, "manifest")
        settings = rec["settings"]
        opts = settings["measurement options"]
        check(opts["stage"] == "total" and opts["seed"] == "0xffc7451a8e63019b"
              and opts["complemented seed"] == ["holdout","extension"]
              and opts["directions"] == ["ABBA","BAAB"] and opts["alternate first direction"] is True
              and opts["repeats per direction"] == 10 and opts["minimum block ns"] == 1_000_000,
              name, "paired settings")
        cases = pair_ids(settings["Cargo features"], rec["filter"])
        check(cases and cases == rec["cases"], name, "paired case catalog mismatch")
        claimed.update([rec["raw_sha256"],rec["summary_sha256"]])
        check(not (results.keys() & set(cases)), name, "repeated interleaved case")
        data = archives[rec["raw_sha256"]]
        summary = archives[rec["summary_sha256"]]
        if raw:
            for file, value in (("metadata.json",meta),("raw.tsv",data),("summary.tsv",summary)):
                check((RAW/name/file).read_bytes() == value, name, file, "host mismatch")
        results.update(paired_samples(cases, data, summary))
        print(name, len(cases), "paired cases,", 80 * len(cases), "blocks")
    check(claimed == archives.keys(), "SC19 unreferenced interleaved data")
    full = set(pair_ids(["kyet-sumcheck/parallel"], "."))
    check(len(full) == 468 and results.keys() == full, "SC19 missing interleaved cases", len(full-results.keys()))
    paired_overview(report, results)


def heap_rows(data, label):
    """Check all independent live-byte and allocation counts for one isolated run."""
    widths = {"product":16, "mixed":25, "degree8":64, "mixed10":32}
    other = {"product":"simd", "mixed":"simd", "degree8":"monomial",
             "mixed10":"selector selector_blocks packed_selector packed delay2 delay4 stream"}
    order = [(shape,n,method) for n in (8,16,18) for shape in widths
             for method in ("reference default prepared " + other[shape]).split()]
    rows = tsv(data)
    columns = ("shape variables method input_bytes baseline_live_bytes peak_extra_bytes "
               "allocation_calls realloc_calls requested_bytes end_live_bytes").split()
    check(rows.fieldnames == columns, label, "heap header")
    observed = {}
    for row in rows:
        check(None not in row and None not in row.values(), label, "malformed heap row")
        key = (row["shape"], int(row["variables"]), row["method"])
        check(len(observed) < len(order) and order[len(observed)] == key and key not in observed,
              label, key, "unexpected heap measurement or case order")
        counts = tuple(int(row[k]) for k in columns[3:])
        size, base, peak, calls, reallocs, requested, end = counts
        check(min(counts) >= 0 and size == widths[key[0]] << key[1], label, key, "input payload")
        check(base == end and base >= size and 0 < peak <= requested and reallocs < calls,
              label, key, "heap accounting")
        observed[key] = counts
    check(len(observed) == len(order) == 66, label, "incomplete heap case set")
    return observed


def heap(rev, impl, report, raw):
    """Check the SC30 implementation, complete paired files and raw data hashes."""
    files = ("first.tsv", "repeat.tsv", "metadata.json")
    data = {}
    for name in files:
        path = "heap/" + name
        check("](" + path + ")" in report, "SC30 missing report link", path)
        data[name] = blob(rev, path)
        if raw:
            check(data[name] == (RAW/"sc30"/name).read_bytes(), "SC30 host mismatch", name)
    meta = json.loads(data["metadata.json"])
    check(meta["revision"] == impl and meta["status"] == "" and "heap" in str(meta["command"]),
          "SC30 implementation or command")
    source = git("show", impl + ":crates/sumcheck/benches/heap/heap.rs")
    check(b"GlobalAlloc" in source, "SC30 allocator harness missing")
    results = []
    for name in files[:2]:
        check(hashlib.sha256(data[name]).hexdigest() == meta["sha256"][name], name, "SC30 checksum")
        results.append(heap_rows(data[name],name))
    differences = sum(results[0][key] != results[1][key] for key in results[0])
    print("SC30", len(results[0]), "heap cases per run,", differences, "changed between captures")


def hybrid_blocks(data):
    """Derive each required SC31 block position and iteration count from its index."""
    records = tsv(data)
    check(records.fieldnames == "shape variables order repetition position method iterations ns".split(),
          "SC31 raw header")
    counts = {}
    methods = ["cpu","restart","metal32","metal64"]
    for index in range(640):
        fixture, block = divmod(index,80)
        repetition, slot = divmod(block,8)
        reverse = bool((repetition % 2) ^ (slot // 4))
        position = slot % 4
        method = methods[3-position if reverse else position]
        key = (("product","cubic")[fixture//4], str(SIZES[fixture%4]),
               "reverse" if reverse else "forward", str(repetition+1), str(position+1), method)
        row = next(records,None)
        check(row and None not in row and None not in row.values() and tuple(row.values())[:6] == key,
              "SC31 block order", index, key)
        count = int(row["iterations"])
        check(count > 0 and not count & (count - 1) and int(row["ns"]) > 0
              and counts.setdefault((fixture,method),count) == count,
              "SC31 invalid count or duration", key)
    check(len(counts) == 32 and next(records,None) is None, "SC31 block coverage")


def hybrid(rev, impl, report, raw):
    """Verify the SC31 source fingerprints, device fields and paired recording."""
    data = {}
    for file in ("metadata.json","raw.tsv"):
        path = "hybrid/" + file
        check("](" + path + ")" in report, "SC31 missing report link", path)
        data[file] = blob(rev,path)
        if raw:
            check(data[file] == (RAW/"sc31"/file).read_bytes(), "SC31 host mismatch", file)
    meta = json.loads(data["metadata.json"])
    check(meta["name"] == "sc31" and meta["format"] == "kyet-hybrid-v1" and meta["complete"] is True
          and meta["source"] == {"revision":impl,"status":"","sumcheck":"hybrid"},
          "SC31 source or run identity")
    check(meta["device"] and meta["has64"] is True and min(meta[key] for key in
          ("setup_ns","pipeline32_ns","pipeline64_ns")) > 0, "SC31 setup or device fields")
    check(hashlib.sha256(data["raw.tsv"]).hexdigest() == meta["raw_sha256"], "SC31 raw checksum")
    settings = meta["settings"]
    check(settings["ram"] > 0 and settings["cpu"] and settings["logical_cpus"] > 0
          and all(settings[k] for k in ("cargo","rustc","swift","sdk","platform")),
          "SC31 missing platform or build data")
    check(settings["executables"].keys() == {"hybrid","libkyet_hybrid.dylib"} and
          all(re.fullmatch(r"[a-f0-9]{64}",v) for v in settings["executables"].values()),
          "SC31 missing executable hashes")
    root = "crates/sumcheck/benches/metal/"
    expected = {"Cargo.lock", "Cargo.toml", *(root+f for f in
                ("hybrid.py","hybrid.swift","hybrid.rs","fold.metal"))}
    for path in git("ls-tree","--full-tree","-r","--name-only",impl,"--","crates").decode().splitlines():
        if re.fullmatch(r"crates/(field|polynomial|sumcheck)/(Cargo\.toml|src/.+\.rs)", path):
            expected.add(path)
    check(expected == settings["sources"].keys(), "SC31 build input list")
    for path in expected:
        check(hashlib.sha256(git("show", impl + ":" + path)).hexdigest() == settings["sources"][path],
              "SC31 source hash", path)
    hybrid_blocks(data["raw.tsv"])
    print("SC31 640 blocks, 32 fixed iteration counts, source hashes and device setup checked")


def main():
    """Cross-check the report index, tracker, decisions and complete stage coverage."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rev", default="HEAD", help="commit or local ref to examine")
    parser.add_argument("--complete", action="store_true", help="require SC10D through SC35")
    parser.add_argument("--raw", action="store_true", help="also check target/bench-runs on the original host")
    args = parser.parse_args()
    if args.raw:
        global RAW
        RAW = Path(git("rev-parse","--show-toplevel").decode().strip()) / RAW
    rev = git("rev-parse","--verify","--end-of-options",args.rev+"^{commit}").decode().strip()
    paths = set(git("ls-tree","--full-tree","-r","--name-only",rev).decode().splitlines())
    index, tracker, expansion, decisions = [links(rev, paths, file+".md") for file in
                                             ("README","experiments","expansion","decisions")]
    acceptance(rev)
    combined_cpu(rev, has_sweep="crates/sumcheck/benches/support/search.rs" in paths)
    entries = rows(index)
    groups = {r[0] for r in entries}
    check(entries and len(groups) == len(entries), "empty or duplicate report index")
    ids = [r[0] for r in rows(tracker)]
    check(len(ids) == len(set(ids)) and all(i.split(".")[0] in groups for i in ids),
          "duplicate or unindexed experiments")
    plan = {row[0]:row[-1] for row in rows(expansion)}
    initial = {"SC10D", *(f"SC{i}" for i in range(11, 20))}
    check(initial <= plan.keys(), "missing expansion stages", initial-plan.keys())
    if args.complete:
        check(STEPS == groups, "missing or unexpected reports", STEPS ^ groups)
        check(STEPS <= plan.keys(), "missing expansion stages", STEPS-plan.keys())
    seen, recordings = set(), set()
    for group, commit, label, status in sorted(entries):
        impl = commit.strip(chr(96))
        check(re.fullmatch(r"[a-f0-9]{40}", impl) and git("merge-base",impl,rev).decode().strip() == impl,
              group, "implementation revision", impl)
        path = re.search(r"\]\(([^)]+\.md)\)", label).group(1)
        check(re.fullmatch(r"[0-9]{3}-" + group.lower() + r"\.md", path)
              and path[:3] not in seen and (group != "SC16" or path[:3] == "020")
              and (group != "SC32" or path == "038-sc32.md"),
              group, "report numbering", path)
        seen.add(path[:3])
        report = links(rev, paths, path)
        check(impl in report and group in report.splitlines()[0], group, "unidentified report")
        check(re.search("passed|verified|checked", status, re.I) and not re.search("failed|pending|unchecked", status, re.I), group, "status", status)
        if group in plan:
            check(path in plan[group] and not re.search("pending|in development",plan[group],re.I),
                  group, "expansion",plan[group])
        decision = re.search(r"^## [^\n]*\b" + group + r"\b.*?(?=^## |\Z)", decisions, re.S|re.M)
        check(decision and path in decision.group(), group, "missing decision or evidence")
        items = [r for r in rows(tracker) if r[0].split(".")[0] == group]
        check(items, group, "no experiment tracker")
        for record in items:
            key, method, owner, dependency, reviewer, state, short, link = record
            check(method and owner and dependency and reviewer and state in ("verified","measured","passed")
                  and 7 <= len(short) <= 40 and impl.startswith(short) and path in link,
                  key, "incomplete tracker row", record)
        count = criterion(rev, group, impl, report, items, args.raw)
        if group == "SC25":
            check(count == 0, group, "unexpected timing series for the driver and docs")
            driver_source(impl)
        elif group == "SC30":
            check(count == 0, group, "unexpected timing series for allocation counts")
            heap(rev, impl, report, args.raw)
        elif group == "SC31":
            check(count == 0, group, "unexpected Criterion series for standalone hybrid measurements")
            hybrid(rev, impl, report, args.raw)
        elif group not in ("SC16", "SC19"):
            check(count, group, "no measurements")
        if count:
            check(re.search(rf"\b{count} runs?\b",status),group,"record count",status)
            recordings.update(re.findall(r"\]\(runs/([^/)]+)\.json\)", report))
        if group == "SC16":
            device(rev, impl, args.raw)
        if group == "SC19":
            interleaved(rev, paths, impl, args.raw, report)
    indexed = {Path(p).stem for p in paths if re.match(ROOT + r"/runs/sc(10d|1[1-9]|2[0-9]|3[0-5]).*\.json$",p)}
    check(indexed == recordings, "orphan or missing recordings", indexed ^ recordings)
    print("PASS", rev, len(groups), "indexed reports,", len(ids), "experiment rows,",
          len(recordings), "Criterion runs")
    if STEPS - groups:
        print("Pending", *sorted(STEPS - groups))


if __name__ == "__main__":
    main()
