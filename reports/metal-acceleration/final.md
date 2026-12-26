# Apple M1 results for kyet-metal

**Keep this directory on the draft branch for review. Exclude it from any future merge.** [Record index](README.md) · [Tracker](experiments.md) · [Decision history](decisions.md) · [PR 3](https://github.com/vladfdp/kyet/pull/3)

**The repeatable 10× result is for four known points on native Boolean input.** At [8fa4901](https://github.com/vladfdp/kyet/commit/8fa4901889c65f5edbdb14b421d49c9556c7d51d), a [lower-load repeat](022-resident.md) measured **12.71× against one CPU thread and 4.93× against four workers**. Copying the input once and waiting once returned 512 scalars in 15.008 ms. The original small dense workload remains faster on CPU.

## What to use

Use the CPU for small dense evaluations, allocating mixed folds, one-product equality expansion, the first two-factor sumcheck round and public indexed conversions. Use Metal explicitly for large fixed-access degree-128 scans and consider it for large batches already stored as Boolean words. The 20-variable additive transform also beat its CPU control when the input was already in the normalized subspace basis. All conclusions apply to the tested M1 workloads. There is no automatic routing, no proof-level throughput result and no hardware-independent ranking.

| Operation and scope | CPU or previous path | Candidate | Matched result |
| --- | ---: | ---: | ---: |
| [Four points, one upload](022-resident.md), packed Boolean 128 × 2²⁰, fresh factors | 190.65 ms | 15.01 ms | 12.71× |
| Same, four CPU workers | 72.92 ms | 15.01 ms | 4.93× |
| Same, four independent Metal calls → one shared submission | 38.11 ms | 15.01 ms | 2.65× |
| [Dense evaluation](019-evaluation-fix.md), 2 × 2¹⁶, old → new GPU including pack and drop | 1381.55 µs | 1077.66 µs | 1.286× |
| Same shape, CPU → new GPU including pack and drop | 207.22 µs | 1077.66 µs | 0.192× |
| [Old drop → new pooled](020-sustained.md), same shape, interleaved calls | 1451.05 µs | 890.42 µs | 1.654× |
| [Quadratic128 → Binary128](018-confirmation.md), fixed scan, 2²⁰ elements | 26.55 ms | 5.85 ms | 5.12× |
| [Binary64 first product message](018-confirmation.md), 2 × 2²⁰ resident, four SIMD groups | 762.00 µs | 1163.35 µs | 0.66× |
| [Binary64 additive FFT](016-consumers.md), 2²⁰, fresh plan | 17.91 ms | 9.88 ms | 1.81× |
| [Packed Boolean](018-confirmation.md), 128 × 2²⁰, short prepared calls | 47.67 ms | 4.62 ms | 11.82× |
| [Packed Boolean](020-sustained.md), same size, sustained prepared calls | 47.63 ms | 6.46 ms | 7.39× |
| Same size, sustained fresh calls against four workers | 16.85 ms | 8.76 ms | 2.17× |

The first-message and FFT ratios divide pooled filtered times. The other rows summarize individual paired ratios, so displayed times may divide to different values. The native packed GPU rows include a copy, synchronization, CPU completion and returned values. They exclude conversion from a dense source. Dense arbitrary Binary64 tables cannot use the Boolean format.

## Evaluation investigation

The original 22.10% slowdown was one comparison between f388ba0 and 74bcc6d. The shader and schedule were identical. [Twenty-four balanced pairs](014-regression.md) gave −1.17% in the full suite and −0.84% in the evaluation-only run. The older process alone drifted by 34% from its first third to its last. The exact underlying hardware or OS event was never observed. The experiment found a separate avoidable cost on both builds. Dropping the packed batch forced a replacement allocation on each call. Recycling saved 18.34% on the newer build in the diagnostic.

At [d57a3b4](https://github.com/vladfdp/kyet/commit/d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44) the explicit borrowed Metal evaluator specializes 1–4 tables of 16 variables on a 32-lane pipeline. Factoring weights after the ninth variable replaces 16 GPU passes with one and a CPU finish. For two tables it changes scratch from 1.5 MiB to 12 KiB shared plus 2 KiB host. `evaluate_tables` recycles the additional 1 MiB input copy. With the identical old pack-and-drop driver, the schedule alone reduced median paired times by 22.20% end to end and 24.35% resident. Both won 12/12 pairs. Interleaving also favored the change in all 84 blocks with each matched lifetime. The smaller seed-309 confirmation lost two of 32 resident comparisons at four tables. No default changed in the CPU crates.

The 10× target for the original shape would require the entire result in about 20.7 µs. A single resident pair took at least 136.54 µs in the earlier command diagnostic. On the second seed the CPU split completed the full two-table evaluation in 133.13 µs, versus 725.79 µs for the pooled GPU call. These are measurements of particular paths. Neither a physical lower bound nor a universal speedup follows.

## Larger workloads and the 10× target

The [algorithm sweep](015-alternatives.md) added factored dot products and tiled contractions. The [consumer study](016-consumers.md) extended phase 3 to the first product message, consuming fold and additive evaluation. Phase 4 tested packed and bit-sliced Boolean MLEs. [Tuning](017-tuning.md) compared 167 more cases, including limb-grouped fixed products, partial unrolling, address spaces and different lane counts. Fixed scans now use four outputs per thread and eight constant columns per step at 2¹⁸ or more elements in degree 128. Against the CPU these won 48/48 [confirmation comparisons](018-confirmation.md) at 3.91–5.12×. Public indexed lookups remain a separate policy.

At 128 × 2²⁰ native Boolean entries the selected GPU schedule exceeded 10× against the prepared scalar control in six tuning processes. After adding a faster panel CPU control, the short-call median was still 11.82× but only five of eight processes exceeded 10×. After a longer warm-up only one of six did. The short forward and reverse medians were 8.93× and 12.87×. In the sustained study, the GPU interval alone exceeded the whole 10× budget on 46 of 90 prepared calls. Input reuse cannot eliminate this part of elapsed time.

[Five more fixed-access kernels](021-row-sharing.md) did not establish a stable improvement across 22 balanced orders. The existing two-lane packed schedule reached 5.28× for a single prepared point, with only 2/22 processes above ten. The strongest change was to keep the arithmetic fixed and group work that the caller already knows. Use [`pack_bits` and `evaluate_bits_many`](../../crates/metal/README.md#evaluate-packed-bits-at-several-known-points) to copy the input once and issue one command with four distinct dispatches. This keeps 8 MiB of partials instead of 2 MiB for the serial alternative, for 42,083,584 active payload bytes including the 16 MiB Rust source. The pool holds four buffers, so handing the input back evicts one partial. The [four-point comparison](022-resident.md) includes this cost.

Copy-once beat a single CPU panel thread by 12.83× in the first series and 12.71× under the stricter load limit. Every process median and 239 of 240 individual calls cleared 10× versus the corresponding process CPU median. No CPU four-worker comparison cleared 10×. This is a result on one deterministic four-point fixture with warm command pipelines. It does not cover dependent challenges or packing from dense input.

## Reproducing and auditing the follow-up

For the immutable revision exports use the [paired comparison commands](019-evaluation-fix.md#reproduce). The remaining drivers use the exact clean revisions linked in [018](018-confirmation.md#reproduction-and-audit-trail), [020](020-sustained.md#reproduce), [021](021-row-sharing.md#reproduce) and [022](022-resident.md#reproduce). All hardware timings used a seven-core Apple M1 with 8 GiB, runtime MSL 3.0, macOS 26.6.2 and Rust 1.92.0. No offline counter traces are available. Initial measurements showed competing activity despite the shared benchmark lock. Reports retain the earlier runs and explain the replacement criteria. Monitoring is sampled and cannot establish the absence of all competing work.

From the root of the report-bearing revision, verify sample counts, selected attempts, balanced order and published ratios without a Metal device.

```sh
d=reports/metal-acceleration
python3 "$d/study/audit.py" "$d/runs"
python3 "$d/study/fix_summary.py" "$d/runs/fix.json" | cmp - "$d/runs/fix.tsv"
python3 "$d/study/budget.py" "$d/runs" | cmp - "$d/runs/budget.tsv"
python3 "$d/study/blocked_report.py" "$d/runs" | cmp - "$d/runs/blocked-compare.tsv"
python3 "$d/study/resident_report.py" "$d/runs" | cmp - "$d/runs/resident-compare.tsv"
python3 "$d/study/resident_report.py" "$d/runs" --isolated | cmp - "$d/runs/isolated-compare.tsv"
python3 "$d/study/extremes.py" "$d/runs" | cmp - "$d/runs/extremes.tsv"
```

## Original phase 1 and 2 results through 74bcc6d

The sections below summarize the initial campaigns. The controls and crossover points refer to those revisions. The follow-ups above supersede the small-batch and fixed-scan choices.

The new crate owns native shaders, device objects, checked shared and private allocations, runtime compilation and synchronous execution. Both CPU crates remain unchanged. The field relation, word packing, bit order and memory bounds are in the [library documentation](../../crates/metal/README.md). Nothing in the portable math crates depends on a device. All three arithmetic families remain reproducible.

The reference revision is 2382e5a. The complete comparison harness at f388ba0 remeasured the unchanged ae42fa2 CPU code, including PMULL, on the same fixtures as the GPU. There was no separate run at ae42fa2. Historical timings have different settings, so a historical speedup is unavailable. After examining the six initial shapes, we selected spaced-bit Karatsuba for the explicit Metal fold at 74bcc6d. This leaves input-dependent lookups and shuffles opt-in for public data. A second change removed a full zero-fill pass from packing typed tables. Arbitrary fill callbacks still receive zeroed memory. The checked before/after Criterion comparison covers both edits. Matrix ratios are computed within each campaign because the driver changed.

## Crossover observations

### Fixed basis changes

Each trial starts with a Rust input and ends with a Rust output. A prepared map survives across calls. A consistent win means a lower pooled filtered wall median and a lower median in all four follow-up runs. The following are the smallest tested element counts that won consistently through 262,144 elements. They are observations on this M1, with gaps between the tested sizes.

| Direction | Fixed scan | Public indexed map |
| --- | ---: | --- |
| Binary64 → Tower64 | 65,536 | No crossover |
| Tower64 → Binary64 | 131,072 | No crossover |
| Quadratic128 → Binary128 | 32,768 | No crossover |
| Binary128 → Quadratic128 | 32,768 | No crossover |

The fixed GPU scan beat its CPU control consistently on 13 of 24 pairs. Public CPU lookups won all 24 pooled comparisons. The earlier 65,536-element scan comparison at degree 64 was near parity. Separate map construction, upload and amortization measurements are in [007](007-maps.md) and the [size sweep](010-conversion-scale.md). A cached result cannot predict a one-off call.

### Evaluation and folding

The [four alternating runs](012-residency.md) found the following useful boundaries.

- With 16 variables, resident evaluation lost all four trials at eight tables and split the trials at 16. At 32 tables it took 3.508 ms against 6.044 ms on CPU, a 1.72× ratio. Compact evaluation including packing took 4.469 ms, a 1.35× ratio, winning all four trials. At 64 tables the best packed-on-call path won three of four, then lost on pooled medians in the full retest.
- With one table, resident evaluation won one of four trials at 19 variables and all four at 20, 21, 22 and 24. At 20 variables its pooled median was 2.470 ms versus 3.039 ms for the CPU. The full retest split the two trials at 20 variables. No reliable universal threshold follows.
- Across the original 12 shapes, the best measured nonresident evaluation path won zero pooled comparisons in [006](006-evaluation.md) and six in the [complete retest](013-retest.md). Resident paths won seven and eight respectively. The changing CPU medians and selecting the minimum across schedules both matter. For example, at 22 variables and one table the four follow-up CPU medians ranged from about 6.86 to 25.86 ms. Resident GPU medians spanned 6.13 to 6.32 ms. There is no automatic routing decision.
- All 42 initial fresh fold comparisons lost to the CPU in both matrices. No allocating, pooled, rebuilt-map or owned fold returned Rust output faster on pooled medians. One public k16 resident case won initially at 16 variables and 16 tables (592 vs 747 µs) but lost on retest (942 vs 743 µs). The outputs in that resident case still require materialization for a Rust caller. [Timing controls](005-fold.md) and [single-pair chains](011-latency.md) separate delivery costs from command time.
- The one-product equality CPU control beat the GPU at both 16 and 20 variables in both campaigns. At 20 variables the retest took 5.092 ms for the CPU control and 7.665 ms for the GPU. Shared-map preparation and device latency are included only where stated in the reports.

## Storage, synchronization and regressions

Four 20-variable tables occupy 32 MiB. The [memory derivation](003-schedules.md) gives 80 MiB of Metal table storage for preserved input, 64 MiB with a consumed input and separate first result, 48 MiB compact, 32 MiB strided and 56 MiB with borrowed early fusion. Add the Rust source when retained, point, result, maps and any idle cache. Capacity checks verify these payload models at representative shapes. These are not measurements of physical residency. Each nonconstant evaluation submits ordered GPU work and waits once. An empty point only requires embedding the singletons on the host. Diagnostic snapshots deliberately wait at each stage.

| Four tables, 20 variables, final matrix | Control ms | Candidate ms | Control / candidate |
| --- | ---: | ---: | ---: |
| Shared → private GPU-only scratch | 8.222 | 8.038 | 1.02× |
| Compact → single-allocation strided | 9.160 | 10.279 | 0.89× |
| Borrowed → first two fused | 7.883 | 9.003 | 0.88× |
| Borrowed → final eight fused | 7.883 | 8.117 | 0.97× |
| Borrowed → both fusions | 7.883 | 8.494 | 0.93× |

Private scratch had a modest pooled benefit for one matched shape with a separate final output. It does not reduce unified memory use and lacks evidence across sizes. The strided path saves 16 MiB relative to compact at the cost of increasingly sparse reads. Early fusion skips 64 MiB of logical traffic but reduces initial parallelism. Tail fusion replaces eight dispatches with one group per table. Neither fusion nor CPU handoff showed a stable enough advantage to become the default. All-shared, unfused execution remains the ordered control. Compact remains the consuming default. The new small-batch path is described above.

In the matched two-table, 16-variable Criterion test the explicit Metal fold improved 40.01% end to end and 36.32% resident. It still trailed PMULL. That single process pair showed 22.10% longer end-to-end evaluation and 8.19% longer resident evaluation. [Repeated pairs](014-regression.md) did not establish the reported end-to-end regression. CPU fold time also increased 30.92%, while CPU evaluation decreased 0.55%. Changes in unchanged controls preclude attributing the entire difference to code. [Complete comparisons and rerun commands](013-retest.md).

## Verification and scope

The initial and final runs each cover 598 cases in both directions. The additional four runs each cover 246 cases. The campaign includes two compatible six-case Criterion records. Raw observations preserve warm-ups, losses, outliers, device intervals and unavailable markers. Reproduce from [004](004-measurements.md) and [013](013-retest.md). [009](009-correctness.md) records the first audit. The 74bcc6d implementation passed formatting, workspace checks and tests, strict Rustdoc, the explicit 18-test Metal suite, both example smoke modes, Criterion listing and dry run, and a library check for wasm32-unknown-unknown. Simulated command statuses exercise failure propagation. No deliberate hardware fault was induced.

Six grid points were excluded. At 20 variables the 64-table case, at 22 the 16- and 64-table cases, and at 24 the 4-, 16- and 64-table cases exceeded the conservative comparison budget. The next size would hold 2.5 GiB at five copies. The M1 has 8 GiB total, and the largest shape alone would need 8 GiB for one buffer against a 4 GiB device limit. No oversized result is inferred. Tiling would change the operation being timed.

Offline metal, metallib and xctrace were absent. Runtime compilation and command intervals worked. No register, spill, occupancy or physical bandwidth claim is made. The later studies include packed and bit-sliced Boolean inputs, a first product message and an additive FFT in a normalized basis. General no-copy wrapping, full prover integration, circuits, monomial conversion and persistent bit planes through multiple shrinking folds remain open.

## Independent review

The follow-up review matched all 300 MT15–MT18 records to 13,806 measured calls. It checked the masking algebra, cache lifetimes, packed and panel CPU controls, barrier convergence, partial rows and time boundaries. It identified a stale historical benchmark call, fixed before confirmation, and several rounding and reproduction details corrected in reports 015–017. The original CPU crates are unchanged relative to ae42fa2. The latest implementation passed 68 ordinary tests and 52 additional native Metal tests with validation. The balanced comparisons checked every arm with a common CPU oracle. The resident tests separately use dense CPU folds and sparse indicators. The reviewer matched every MT22 comparison with the supporting calls and independently verified the command budget breakdown. The four-point audit checked all schedules, partial-buffer eviction, buffer lifetimes and result order. All production paths remain opt-in.

An independent reviewer checked MT01–MT14 against the plan, commits, source, check logs and run records. The review found no blocking arithmetic, buffer lifetime, synchronization or stage-index error. It matched the exported logs and samples to the local recordings, verified the source digests and reconstructed the 598 + 598 + 246 case summaries from 16,496 recorded observations excluding warm-ups. It also checked the six Criterion comparisons, the conversion thresholds, the counts of winning shapes and all six exclusions. The test logs show 61 workspace passes including doctests, 18 additional device passes and six successful Criterion dry runs.

The review clarified the matched CPU revision, public byte lookup attribution and host path for singleton evaluation. For prepared folds, constants skip the device-specific group limit check because there is no dispatch. Context identity and argument ranges still apply. The experiment driver and integration tests use public controls for prepared kernels, layouts and launch parameters. This widens the experimental API beyond the original preference for harness-only switches. Ordinary operations choose their own fixed defaults. The underlying Metal buffers and strided intermediate representation remain private.

## Integration boundary

Keep this PR as a draft. At a separately authorized landing, retain a link to the last evidence commit, prepare an integration diff excluding this directory, and check for dangling links. Preserve both the workspace and benchmark lists when reconciling any concurrent branches and regenerate the lockfile with Cargo. A squash alone would include the reports.
