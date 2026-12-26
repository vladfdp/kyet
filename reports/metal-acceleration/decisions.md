# Decision log

## 2026-12-26 · MT01–05

- A. Isolate batched mixed folds, evaluation, weights and basis changes. The existing CPU library supplies directly comparable oracles. Interactive challenge generation and protocol rounds remain separate.
- B. Preserve a 64-step fixed-access shader, then compare spaced-bit Karatsuba and all five four-bit maps. Keep indexed results restricted to public differences. A public challenge alone is insufficient. None of the code claims constant time.
- C. Use shared storage at Rust boundaries. Ordinary slices lack page-aligned VM bounds for a general no-copy wrapper. Separate CPU access from GPU dispatch by ownership and completion. Compare private scratch, CPU handoff and layout separately.
- D. Depend on the core crates in one direction. Use target-specific objc2-metal and runtime MSL since the installed Command Line Tools lack the offline utilities. This keeps the Rust host and native kernels directly inspectable. No Swift shim or cross-platform execution interface is needed.
- E. Keep both unfused controls. Only fuse known coordinates. Compare lost parallelism and local barriers against traffic and dispatch savings. Leave default backend selection with the caller.
- Review identified alignment and parameter provenance checks. Validate alignment, derive the pointer from the full parameter slice, and require less than 4 KiB of inline data. [Device evidence](001-reference.md).

## 2026-12-26 · MT02–14

- Keep the two reference limb choices and the fixed scan as controls. Spaced-bit Karatsuba had the lowest fresh fixed-access wall median in all six initial shapes. Test it as the explicit Metal fold default. Keep indexed windows and shuffles opt-in for public values. [Arithmetic design](002-arithmetic.md) and [comparisons](005-fold.md).
- Use tracked, directly bound Metal resources and one command per evaluation. A reviewer required the shared C1 control to use the same separate final output as private scratch. CPU cutoffs operate after one wait and gather one table at a time. The 512-slot static limit takes precedence over a larger pipeline limit. [Memory model](003-schedules.md).
- Keep separate launch, storage, hybrid, fusion and materialization controls. Their costs differ, and a single fastest kernel cannot establish end-to-end benefit. [Measurement design](004-measurements.md). The larger 512 MiB input cohorts exceeded the five-copy safety budget. [Exclusions](008-cases.md).
- Cold source compilation and pipeline construction run once per process. Keep Criterion's repeated batches separate from the single-call matrix. Add follow-up measurements for true single-pair dependency chains and to bracket the observed conversion and residency crossovers. No automatic dispatch policy is justified by these trials.

## 2026-12-26 · Retest and review

- Keep Karatsuba for the explicit Metal fold. It was faster than the paired-uint reference on five of six fresh retest shapes and the resident Criterion fold improved. The four-table, 16-variable fresh retest regressed from 2.447 to 2.487 ms relative to Ref32. The original CPU operation stays independent.
- Remove redundant clearing only when the typed copy overwrites every word. Preserve the zeroing guarantee for arbitrary producers. All four pooled control pairs improved, with one raw loss at 24 variables. The callback control and validated typed copy can differ in more than the store count. [012](012-residency.md).
- Do not select private scratch, any CPU cutoff, fusion, width multiplier or outputs-per-thread setting globally. Individual winners changed with order or input. Keep the strided layout as an explicit memory experiment. Prefer the one-product CPU equality control and compare like-for-like access policies for conversion. [Final synthesis](final.md).
- Review tied the static tail bound to shader storage, tested synthetic failed command status, and added hardware coverage of seeded mixed and full-width products. Distinguish the single-useful-thread chain from 2,048 concurrent chains. The portable library build is independent of Metal. No core-crate modification is needed.
- Keep launch, memory and fusion selection in the matrix driver. Expose the experimental controls to the example and external integration tests so both exercise the same implementation. This adds public surface compared with a harness-only implementation. Ordinary calls need no tuning switches.
- Use the unchanged base CPU sources in the registered benchmark harness at f388ba0 for a matched PMULL baseline. The original workspace lacks this harness. Historical ratios would mix different benchmark sources and settings. [Independent review](final.md#independent-review) verified both measured revisions and the exported comparisons.

## 2026-12-26 · Revisit the evaluation regression

- Preserve the original Criterion case IDs and call lifetimes. Test order with twelve pairs per cohort and use processes as independent units for descriptive comparison. Retain the unpaired pilot outside estimates. See [014](014-regression.md).
- Keep typed packing and the completion check. The +22.10% change did not recur as a typical effect. Releasing the packed batch gave repeatable gains on both builds, at a cost of one additional cached input. Consuming it also avoided churn. Keep the drop path as a control.
- Set a separate goal of 10× over the matched PMULL CPU. A 20.8 µs budget is smaller than the fastest single-pair synchronous call measured here. Investigate one-dispatch algorithms, bulk execution and alternative native inputs. Keep each workload and CPU comparison distinct.

## 2026-12-26 · Expanded scope and representation choices

- The new request extends the original phase boundary. Test concrete sumcheck, additive transform and bit-sliced workloads independently of any concurrent branches. Phase 4 uses native Boolean panels with matched packed CPU controls and a separate charge for converting dense inputs.
- Keep the repeated CPU fold as the original baseline and include the faster CPU split in the new comparison. Replacing the GPU algorithm alone would overstate the device advantage. A whole-map unroll was slower than a pooled general loop. Run smaller unroll factors and compare both address spaces.
- Full first-round sumcheck stayed faster on CPU. The 20-variable additive FFT improved with both fresh and reused plans. Do not infer proof-level speedups. [015](015-alternatives.md) and [016](016-consumers.md).
## 2026-12-26 · Confirm selected schedules separately

- [017](017-tuning.md) selects split k9 for small 16-variable dense batches, two lanes per packed row for large Boolean batches and four outputs with eight constant columns per loop for degree-128 fixed maps. Use separate confirmation measurements before recommending any path. Preserve the earlier schedules as controls.
- Preselect seed 309. Measure fresh and prepared Boolean factors, add an independent CPU panel implementation and compare both controls. Include smaller inputs that can lose. Use the same Criterion driver to check the original regression shape against 74bcc6d. Keep CPU as the default in the portable crates.

## 2026-12-26 · Use narrower defaults and separate the controls

- At d57a3b4, use the k9 split on the explicit borrowed Metal path for one through four 16-variable tables at SIMD width 32. Keep other shapes unchanged. The new Rust-table method returns packed inputs to their context. Preserve the old ordered control. On the original two-table shape, pooled scratch falls from 1.5 MiB to 12 KiB plus 2 KiB temporary CPU weights. [Matched revision comparison](019-evaluation-fix.md).
- For at least 2 MiB of native packed bits choose two lanes per row. For fixed scans of degree 128 at 2¹⁸ or more elements use four outputs and eight columns. [Confirmation](018-confirmation.md) includes losses and two previously untested conversion shapes. Keep public indexing separate. Leave grouped reductions experimental since CPU won every eight-group comparison.
- A cooperating lock did not prevent unrelated benchmarks from starting. Keep the affected data, repeat contaminated processes and veto new attempts on external activity alone. Evaluate the schedule with the identical Criterion target and under rotated, interleaved calls. Device intervals fell in the latter. Recycling accounts for a separate reduction outside the command interval.
- The [sustained runs](020-sustained.md) on 2de7f42 failed to confirm a reliable tenfold gain. Keep the faster panel and four-worker baselines. Test sharing weights across more packed rows with balanced treatment orders.

## 2026-12-26 · Keep packed weight sharing experimental

The [22-process comparison](021-row-sharing.md) tests three new parity layouts and two lane-pair layouts against the previous algorithms. Variant 10 beat the two-lane default in only 13/22 processes and the parity control in 11/22. Variants 11 and 12 lost all direct comparisons. Retain the default. Test the cost of copying the same table repeatedly and compare one wait with four when all points are known.

## 2026-12-26 · Reuse the Boolean input when the points are known

[MT23](022-resident.md) changes the scheduling boundary. Expose a reusable packed handle and group independent points under one wait. Four fresh points over the same 128 tables, copied once, reached 12.71× against one thread and 4.93× against four workers in the lower-load repeat. Against four independent Metal calls the speedup was 2.65×. Keep the extra partial buffers explicit. Sequential calls use less scratch and support dependent points.

The first two processes saw high background load even with the benchmark and build gate. Preserve the complete first series and repeat all eight orders with preflight and median outside load below one core. The first series reached 12.83× against one thread. Use the stricter repeat as the headline and retain all slower calls, including one over budget. A single prepared point in [MT22](021-row-sharing.md) reached 5.28×. Keep dense and packed advice separate.
