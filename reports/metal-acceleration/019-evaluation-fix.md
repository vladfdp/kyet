# 019 · Fixing the avoidable cost of dense evaluation

The [48-process study](014-regression.md) found no reproducible 22.10% revision penalty. Both builds paid for a fresh input allocation in the common pack-and-drop loop. Two changes now address that and the repeated cost of launching a pass for each variable.

1. `MetalContext::evaluate_ext` on 1–4 tables of 16 variables uses one dispatch when the pipeline has 32 lanes. Split the equality polynomial after the lowest nine bits. For each of 128 rows per table, compute a 512-element mixed dot product, one group per output coordinate. After the wait, finish the 128 high weights on the CPU. The input stays intact. The proof and alternatives are in [015](015-alternatives.md) and [017](017-tuning.md). Return the low weights and completed dots to the exact-size pool. Other sizes retain ordered passes. `trial` with `Evaluation::default()` preserves the old schedule for comparison.
2. `MetalContext::evaluate_tables` takes ordinary Rust tables. It packs them, invokes that same evaluator and returns the input copy to the pool even when evaluation returns an error. Reuse avoids allocating a new shared input for each call. Calling `pack` and simply dropping the batch still frees it. Explicit `release` remains available to callers managing longer lifetimes. No automatic CPU fallback was added.

For the original two-table shape, a 1 MiB packed input and 1 MiB Rust source are live together. The old borrowed schedule adds 1.5 MiB of shared scratch. The new one adds 8 KiB of shared low weights, 4 KiB of shared partials and 2 KiB of host high weights. The point and returned pair cost 256 B and 32 B. Total active payload falls from 3,670,304 to 2,111,776 bytes. After the call, the old pack-and-drop path retained 1.5 MiB, the new one retains 12 KiB, and the new table method retains 1 MiB plus 12 KiB. These counts assume an otherwise empty pool. Use `clear` to drop retained storage.

## Identical Criterion driver

A is [74bcc6d](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9), B is [d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44](https://github.com/vladfdp/kyet/commit/d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44). The Cargo manifests, lockfile, toolchain, profiles, benchmark sources and settings matched. The unchanged benchmark calls `pack` and drops the input. That comparison measures the new schedule independently of the new Rust-table method. The CPU path includes allocating scratch. The resident path starts with an existing packed input. Each returns a fresh vector of two Quadratic128 values.

Two Binary64 tables, 65,536 entries each, seed 42. The M1 and build settings are in [018](018-confirmation.md). Twelve adjacent pairs, in AB, BA, BA, AB order repeated three times. Each process runs the three evaluation cases with 0.2 s warm-up, 0.6 s measurement target, 30 flat samples and 10,000 resamples. The columns are medians of the 12 per-process filtered medians. Changes and speedups are paired. The interval spans the third to tenth sorted changes, descriptive as in [014](014-regression.md).

| Workload | A µs | B µs | Paired change | A / B | B slower | Central interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CPU | 207.516 | 207.219 | +0.01% | 1.000× | 6/12 | −0.20% to +0.06% |
| GPU pack and drop | 1381.550 | 1077.658 | −22.20% | 1.286× | 0/12 | −29.59% to −12.08% |
| GPU resident | 1078.243 | 806.461 | −24.35% | 1.323× | 0/12 | −29.63% to −20.05% |

The new algorithm improved both GPU paths in every pair. Two end-to-end comparisons were close to ties (−0.020% and −0.295%). The end-to-end median was −24.21% with A first and −18.19% with B first. Corresponding resident changes were −24.21% and −26.03%. The outer Tukey rule retained 2,087 of 2,160 samples. Using unfiltered medians gave −22.20% end to end and −24.35% resident. The CPU control stayed within −0.30% to +0.12%. The paired effect measures the new algorithm relative to 74bcc6d. The nearly equal magnitude of the original +22.10% observation is coincidental. The older two revisions both used the same schedule.

**The dense CPU control still wins.** Median CPU / GPU on B was 0.192× with packing and 0.257× resident. At about 207 µs, a 10× win requires a complete result in about 20.7 µs. In the [earlier diagnostic](014-regression.md), just recycling and packing the input took 51.74 µs at the median. A single resident pair with one GPU pass took 136.54 µs even at its minimum across 1,920 calls. These observations constrain this implementation on this M1. They do not prove a universal device latency bound. The [interleaved experiment](020-sustained.md) measures the additional effect of recycling on the new code.

## Interference controls

All runs used the same two compiled binaries. We retained the two earlier campaigns separately and repeated the entire suite after detecting competing work. No timing threshold was used to accept a pair.

| UTC on 26 Dec 2026 | Change, pack and drop | Change, resident | Evidence and interpretation |
| --- | ---: | ---: | --- |
| 05:45:53–05:47:10 | −6.98% | −0.59% | [Samples](runs/fix-busy.json), [pairs](runs/fix-busy.tsv) and [monitor](runs/fix-load.tsv). Load and compiler activity during the last pairs. Six losses and a −64.38% to +83.99% central interval end to end. |
| 05:49:53–05:51:02 | −20.38% | −17.49% | [Samples](runs/fix-overlap.json), [pairs](runs/fix-overlap.tsv) and [monitor](runs/check-load.tsv). A polynomial benchmark appeared in 58 of 70 monitor samples despite a quiet start. One end-to-end loss. |
| 05:53:48–06:14:34 | −22.20% | −24.35% | [Monitored attempts](runs/fix-attempts.json). Rejected the first attempt at pair 2 after compiler CPU reached 100% of one core. Repeated both halves in the same order. |

The monitored schedule waited between pairs for the lock and two quiet preflight readings. Some gaps exceeded ten minutes. Each pair kept its two programs together. AC power and ordinary power mode held throughout the snapshots. Across the window the system counters advanced by 454 swap-ins and zero swap-outs, with no change within an accepted process. An [extra monitor](runs/extra-load.tsv) checked additional NTT executable prefixes starting at 05:57:31. It found activity between pairs and none overlapping the seven pairs it covered. The archived driver includes those prefixes for future runs. The first five pairs lack that extra coverage. These are sampled indicators of contention, with no direct frequency traces. Independent review reconciled all 13 attempt directories, hashes, sample counts, settings and order with the export.

## Reproduce

Run from the root of the report-bearing branch. The [build script](study/build-fix.sh) extracts the exact Cargo inputs to two separate directories, checks listing and dry runs and never changes the checkout. The [matched runner](study/matched.py) reuses the same binaries for every process, creating separate Criterion output trees. It logs the argument order and takes the exclusive lock for each pair. A quiet preflight rejects active neighboring benchmarks, substantial compiler activity and aggregate CPU above two loaded cores. The in-run sampler vetoes contention using the same rules as [018](018-confirmation.md). The host is shared and this sampling can miss brief activity. Run with unused destinations.

```sh
d=reports/metal-acceleration/study
src=target/bench-runs/m1-fix
out=target/bench-runs/m1-matched
mkdir -p target/bench-runs
python3 "$d/lock.py" dev sh "$d/build-fix.sh" "$src"
python3 "$d/matched.py" "$src" "$out"
python3 "$d/fix_summary.py" "$out/paired.json" >"$out/fix.tsv"
```

[All accepted samples](runs/fix.json) · [Per-pair controls, times and changes](runs/fix.tsv) · [All attempts, external activity and rejected samples](runs/fix-attempts.json). To repeat the initial less controlled experiments use `python3 "$d/lock.py" time python3 "$d/fix.py" "$src"`, then `python3 "$d/recheck.py" "$src" target/bench-runs/m1-check`. Both reuse the same binaries.

## Checks

The production revision passed 68 ordinary tests including Rustdoc examples and 44 additional native device tests with Metal API validation. The tests cover the split size boundary at 1–5 tables, neighboring dimensions, foreign contexts, malformed inputs, reversed points, borrowed data integrity, retained bytes, partial final groups, independent dense CPU agreement, and both grouped reductions. The runner also checked the alternative examples with both treatment orders, matrix smoke modes, Criterion listing and six dry runs. No change was made to the CPU field or polynomial crates, or to the timed Criterion source.
