# 014 · Did evaluation regress by 22.10%?

**The observed slowdown did not repeat as a typical revision effect.** The original [comparison](013-retest.md) remains valid for those two runs. Across 12 fresh, balanced pairs the median change in end-to-end evaluation was −1.17%. A second 12-pair campaign without timed fold workloads gave −0.84%. Both ranges include losses. These observations cannot rule out a smaller change.

The clear problem common to both builds is allocation churn. On the newer build, returning the packed input to the pool cut median wall time by 18.34% in the instrumented workload. The improvement held in all eight processes. It changes the steady-state memory retained by the context.

[The implementation and paired retest](019-evaluation-fix.md) address the avoidable costs found here.

## Where the original difference came from

Both snapshots contain 30 batches of 15 evaluations. The outer Tukey filter retained all of them. The elapsed medians of the first, middle and last ten batches show why one process per revision was inconclusive.

| Revision | First ten µs | Middle ten µs | Last ten µs | Full median µs |
| --- | ---: | ---: | ---: | ---: |
| [A](runs/m1-criterion.json) | 1235.287 | 1343.054 | 1660.899 | 1404.103 |
| [B](runs/m1-final.json) | 1685.478 | 1810.807 | 1661.790 | 1714.476 |

A slowed by 34% from the first third to the last. The two last thirds nearly coincide. This is a diagnostic of time dependence. No samples were dropped on that basis. The original snapshots contain no stage times or frequency trace that could identify the specific OS, driver or hardware event.

A is [f388ba02a54095d8d9f9c54ac50939a62b755096](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096). B is [74bcc6d6f396883e19d48f67dc25043aed1487a9](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9). The evaluation schedule, shader sources, CPU code and Criterion driver are identical. Both issue one mixed Karatsuba pass and 15 dense extension passes with one wait. The standalone fold changed kernels. The only other relevant edits removed a clearing pass from typed packing and extracted the same successful-completion check into a helper. The error description stays lazy.

## Repeated Criterion comparison

Two 16-variable Binary64 tables, one Quadratic128 point, seed 42. Each row gives the median of 12 per-process filtered medians on each side in µs. Changes are medians of adjacent paired B/A − 1 values. Speedups are medians of A/B. The separate time columns therefore need not divide to the paired estimate. End-to-end includes packing, allocations, GPU work, synchronization and scalar result destruction. Resident excludes packing. The CPU includes scratch. Fold results have the same materialization boundaries as [013](013-retest.md).

| Suite and case | A µs | B µs | Paired change | Speedup | B slower | Central interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Full · CPU evaluation | 208.052 | 207.640 | −0.32% | 1.003× | 3/12 | −1.91% to +0.01% |
| Full · evaluation end to end | 1455.588 | 1513.833 | −1.17% | 1.012× | 5/12 | −11.44% to +18.26% |
| Full · evaluation resident | 1016.310 | 1053.410 | +2.23% | 0.979× | 7/12 | −16.38% to +9.17% |
| Full · CPU fold | 50.474 | 50.497 | −0.01% | 1.000× | 6/12 | −3.46% to +0.47% |
| Full · fold end to end | 1415.935 | 1185.147 | −21.21% | 1.269× | 0/12 | −39.45% to −14.29% |
| Full · fold resident | 1044.202 | 622.028 | −40.43% | 1.679× | 0/12 | −42.74% to −30.36% |
| Evaluation only · CPU | 208.610 | 208.757 | +0.13% | 0.999× | 7/12 | −0.42% to +3.07% |
| Evaluation only · end to end | 1465.678 | 1432.484 | −0.84% | 1.009× | 6/12 | −17.85% to +10.61% |
| Evaluation only · resident | 989.591 | 1070.505 | +8.00% | 0.926× | 8/12 | −13.84% to +21.64% |

The interval spans the third to tenth sorted paired changes. It would have 96.14% coverage for the population median with independent continuous pairs. Treat it as descriptive here because adjacent processes can share machine state. The end-to-end full-suite range was −14.99% to +24.53%. A-first pairs had a +8.35% median and B-first pairs −6.12%. Without timed folds the range was −21.10% to +27.15%, with order medians −0.84% and +2.63%. The initial correctness fold and some untimed packing still run. Removing timed folds alone does not establish a causal order effect. Even the CPU control varied substantially for several processes. Keep all pairs.

The [108 paired rows](runs/paired.tsv) derive from [48 complete process records](runs/paired.json). The independent audit matched 6,480 Criterion samples including 6,371 retained, both source archives, binaries and settings. The [unpaired pilot](runs/unpaired-pilot.json) finished A before a dictionary-versus-key-set validation error in the original Python runner. The validator was corrected and the entire balanced sequence restarted. No pilot samples enter the estimates.

## Isolating buffer ownership

[Diagnostic 2fd1dd6](https://github.com/vladfdp/kyet/commit/2fd1dd6f655ec6547643a0d1eb838580fcd586c8) was compiled identically against the two unmodified library exports. [All 40,960 calls](runs/cost.json) include the first five warm-ups per arm per block. [Per-process summaries](runs/cost.tsv) take medians of calls 5–19, then the 16 rotated blocks. Below each column is a median across eight processes. The GPU clock is contained in the wall interval. Evaluation time includes setup and the wait. Wall also includes input destruction or recycling. Result checking and scalar vector destruction follow the timer.

| Path | A wall µs | B wall µs | B pack µs | B evaluate µs | B GPU µs | Pool after call |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CPU | 517.927 | 587.771 | — | — | — | 0 |
| Pack then drop | 1321.906 | 1337.312 | 148.594 | 1174.094 | 723.812 | 1.5 MiB |
| Zeroed callback then drop | 1320.948 | 1301.646 | 147.813 | 1156.396 | 722.823 | 1.5 MiB |
| Pack then release | 1118.218 | 1109.229 | 51.740 | 1052.365 | 718.125 | 2.5 MiB |
| Zeroed callback then release | 1108.323 | 1108.250 | 66.885 | 1040.500 | 714.854 | 2.5 MiB |
| Consume | 1095.937 | 1078.479 | 55.334 | 1023.677 | 712.406 | 1.5 MiB |
| Resident | 1034.917 | 1023.562 | — | 1023.427 | 714.708 | 1.5 MiB |
| Resident single pair, one pass | 271.438 | 270.750 | — | 270.636 | 16.125 | 16 B |

For a one-MiB batch, borrowed evaluation needs another MiB and a half in scratch. After evaluation, dropping the batch frees its allocation. The next pack takes the MiB-sized scratch from the cache. Evaluation must then allocate its replacement. Releasing the input after the wait retains the extra MiB for the next iteration. Consuming it overwrites the pairs directly and keeps just half a MiB of separate scratch. Add the MiB Rust source in all full GPU rows. The resident row also holds an external packed MiB. The result is 32 bytes and the point is 256 bytes. These figures describe payloads, excluding allocator and command metadata.

Taking the median release/drop ratio across matched blocks, then across processes, gave −13.41% on A and −18.34% on B. Releasing won 126 of 128 B blocks. The corresponding B difference was −245 µs wall, including about −90 µs packing and −131 µs evaluating, while command time changed by only −3 µs. The medians are taken separately. Consuming reduced wall time by 17.93% on B. It changes the kernel and ownership together. Direct packing versus the zeroed callback on B changed release-path wall time by +0.89% and drop-path time by +1.62%, winning only three processes each. The callback also differs in shape validation and code generation. Across paired B/A process medians, direct release-path packing got 25.70% faster in isolation, while total release-path time changed by −1.07%, drop-path time by +1.39% and resident time by +0.04%. Reinstating clearing is unsupported. Allocation churn explains a persistent expense in both revisions. It cannot explain the original revision difference by itself.

**10× reference budget.** At the repeated full-suite CPU median near 208 µs, a synchronous result would need about 20.8 µs. Even a resident one-pair command measured 270.75 µs median and 136.54 µs minimum across 1,920 steady B calls. Its median command interval was 16.125 µs. That gap includes host work, queueing and waiting. This is an empirical obstacle for these synchronous calls, not a theoretical latency bound or a speedup estimate. The CPU ran more slowly in the interleaved diagnostic. Never use that slowdown to inflate a GPU comparison.

## Reproduction

Use an Apple M1 with seven GPU cores, 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0, default Cargo bench and release profiles, no overrides. The original manifests, lockfile and benchmark settings matched. Both cohorts used AC power and low power mode was off at every boundary. VM counters rose by 557 swap-ins and zero swap-outs during Criterion. Thermal and frequency telemetry was unavailable. The two campaigns ran from 05:12:29 to 05:16:03 UTC on 26 December 2026. The cost sample window was 05:18:45 to 05:19:29 UTC. The pilot preceded both. All measurements used the exclusive lock. The shared lock covers builds and validation. No Git checkout or branch changes are needed.

Run from the root with an unused output directory. The script exports only Cargo inputs, checks the run settings and preflights both targets. Criterion runs the original six cases and then the evaluation filter, each in AB, BA, BA, AB order repeated three times. The 30 flat samples follow 0.2 s warm-up and a 0.6 s measurement target with 10,000 resamples. The cost driver uses two cycles of the same four-pair order with opposing arm orders.

```sh
d=reports/metal-acceleration/study
r=target/bench-runs/m1-eval-study
mkdir -p target/bench-runs
python3 "$d/lock.py" dev sh "$d/build-study.sh" "$r"
python3 "$d/lock.py" time python3 "$d/paired.py" "$r"
python3 "$d/paired_summary.py" "$r/paired.json" > "$r/paired.tsv"
python3 "$d/lock.py" dev sh "$d/build-cost.sh" "$r"
python3 "$d/lock.py" time sh "$d/run-cost.sh" "$r"
python3 "$d/cost_summary.py" "$r/cost" "$r/cost.json" > "$r/cost.tsv"
```

The [paired summary](study/paired_summary.py) and [cost summary](study/cost_summary.py) also accept the two JSON exports directly, allowing analysis without Apple hardware.
