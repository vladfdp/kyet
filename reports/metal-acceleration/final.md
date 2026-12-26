# Apple M1 results for kyet-metal

**Follow-up.** The [48-process investigation](014-regression.md) found median paired evaluation changes of −1.17% and −0.84%. The original +22.10% observation did not repeat consistently. Explicit input recycling cut wall time by 18.34% on the newer build in the separate allocation diagnostic.

**Keep this evidence on the draft branch. Exclude reports/metal-acceleration/ from any future merge.** The library remains explicitly opt-in. The strongest repeatable end-to-end benefit here was converting large batches with fixed scans. Retaining packed inputs helped evaluation. CPU PMULL remains the practical starting point for single folds and equality generation. CPU byte lookups performed best for public basis changes.

[Record index](README.md) · [Tracker](experiments.md) · [Final implementation](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) · [PR 3](https://github.com/vladfdp/kyet/pull/3)

## What changed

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

Private scratch had a modest pooled benefit for one matched shape with a separate final output. It does not reduce unified memory use and lacks evidence across sizes. The strided path saves 16 MiB relative to compact at the cost of increasingly sparse reads. Early fusion skips 64 MiB of logical traffic but reduces initial parallelism. Tail fusion replaces eight dispatches with one group per table. Neither fusion nor CPU handoff showed a stable enough advantage to become the default. Keep all-shared, unfused, full GPU execution as the explicit borrowed baseline and compact as the consuming default.

In the matched two-table, 16-variable Criterion test the explicit Metal fold improved 40.01% end to end and 36.32% resident. It still trailed PMULL. Evaluation regressed 22.10% end to end and 8.19% resident. CPU fold time also increased 30.92%, while CPU evaluation decreased 0.55%. Changes in unchanged controls preclude attributing the entire difference to code. [Complete comparisons and rerun commands](013-retest.md).

## Verification and scope

The initial and final runs each cover 598 cases in both directions. The additional four runs each cover 246 cases. The campaign includes two compatible six-case Criterion records. Raw observations preserve warm-ups, losses, outliers, device intervals and unavailable markers. Reproduce from [004](004-measurements.md) and [013](013-retest.md). [009](009-correctness.md) records the first audit. The final implementation passed formatting, workspace checks and tests, strict Rustdoc, the explicit 18-test Metal suite, both example smoke modes, Criterion listing and dry run, and a library check for wasm32-unknown-unknown. Simulated command statuses exercise failure propagation. No deliberate hardware fault was induced.

Six grid points were excluded. At 20 variables the 64-table case, at 22 the 16- and 64-table cases, and at 24 the 4-, 16- and 64-table cases exceeded the conservative comparison budget. The next size would hold 2.5 GiB at five copies. The M1 has 8 GiB total, and the largest shape alone would need 8 GiB for one buffer against a 4 GiB device limit. No oversized result is inferred. Tiling would change the operation being timed.

Offline metal, metallib and xctrace were absent. Runtime compilation and command intervals worked. No register, spill, occupancy or physical bandwidth claim is made. Bit slicing remains a particularly interesting deferred experiment. Its input and output transposes, temporary registers, lane communication and retained layout through shrinking folds all need separate accounting. General no-copy wrapping, sumcheck integration, circuits, additive FFTs and encoding remain future work.

## Independent review

An independent reviewer checked MT01–MT14 against the plan, commits, source, check logs and run records. The review found no blocking arithmetic, buffer lifetime, synchronization or stage-index error. It matched the exported logs and samples to the local recordings, verified the source digests and reconstructed the 598 + 598 + 246 case summaries from 16,496 recorded observations excluding warm-ups. It also checked the six Criterion comparisons, the conversion thresholds, the counts of winning shapes and all six exclusions. The test logs show 61 workspace passes including doctests, 18 additional device passes and six successful Criterion dry runs.

The review clarified the matched CPU revision, public byte lookup attribution and host path for singleton evaluation. For prepared folds, constants skip the device-specific group limit check because there is no dispatch. Context identity and argument ranges still apply. The experiment driver and integration tests use public controls for prepared kernels, layouts and launch parameters. This widens the experimental API beyond the original preference for harness-only switches. Ordinary operations choose their own fixed defaults. The underlying Metal buffers and strided intermediate representation remain private.

## Integration boundary

Keep this PR as a draft. At a separately authorized landing, retain a link to the last evidence commit, prepare an integration diff excluding this directory, and check for dangling links. Preserve both the workspace and benchmark lists when reconciling any concurrent branches and regenerate the lockfile with Cargo. A squash alone would include the reports.
