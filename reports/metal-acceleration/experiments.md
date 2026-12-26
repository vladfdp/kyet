# Metal experiment tracker

Branch-only evidence. [Chronology](README.md) · [Decision log](decisions.md)

The scope table reproduces the agreed checklist. Case IDs below identify individual trials. Owners and assigned reviewers apply to every case in a section. A reviewer assignment does not imply a completed review. A dash means no evidence has been entered. Only a documented run establishes a measurement.

| ID | Deliverable and comparisons | Evidence |
| --- | --- | --- |
| MT01 | Workspace integration, device and compiler probes, runtime compilation and small reference dispatch | Actual device and tool versions, limits, checked packing, successful known vector and independent CPU fixtures. Record unavailable probes honestly. |
| MT02 | Masked shift-and-XOR reference, `ulong` versus paired `uint` limbs | Boundary shifts, base reduction, mixed and extension products, latency and independent throughput. Save the reference revision and PMULL baseline. |
| MT03 | Karatsuba with spaced-bit products | Verify both halves, recombination and every folded output. Compare the same public and private-eligible workloads against the reference. |
| MT04 | Shared four-bit windows for all five positional row counts | Follow B's memory, access and correctness checks. Include preparation and reuse. Assess the small register-shuffle variant with active lanes and tails, recording support or blockers. |
| MT05 | Borrowed mixed folds and E1's first 42 GPU cases | Check every coordinate against `fold_ext`. Measure cold setup, warm end-to-end time, GPU intervals, setup reuse and CPU results. Distinguish public-only kernels. |
| MT06 | Full known-point evaluation and dispatch tuning | Test valid threadgroup sizes and one, two and four outputs per thread on shortlisted variants. Check every stage. Report occupancy or spills where measurable. |
| MT07 | C1 shared boundaries with all-shared versus private scratch | One matched full evaluation. Report all copies and synchronization. |
| MT08 | C2 all-GPU versus CPU finish | Sweep remaining variables and batch sizes. Include the CPU handoff and completion. |
| MT09 | C3 borrowed versus consuming and compact versus strided | Compare `1.5S` and `S` schedules, retained buffers, strided gaps, gathering and CPU handoff. Verify preserved input and disjoint writes. |
| MT10 | Fuse the first two known-point folds | Compare the second table and final answer, traffic, scratch and wall time with unfused execution. |
| MT11 | Fuse the final small folds within one threadgroup | Compare to separate GPU passes and hybrid CPU completion. Record dispatches, tail length, barrier and size limits. |
| MT12 | Equality polynomial generation | Compare every weight with the CPU reference and measure a CPU one-product-per-parent control. |
| MT13 | Field basis conversions | Start with both directions for Binary64 and Tower64, then Quadratic128 and Binary128. Keep fixed scans and public lookups separate. |
| MT14 | Integration, scale and crossover study | Run the feasible size matrix below, compare combined candidates against matched controls, record conditional defaults, regressions, exclusions and independent review. |

## Cases

In the Run column, both refers to [m1-forward](runs/m1-forward.tsv) and [m1-reverse](runs/m1-reverse.tsv). The [individual case ledger](008-cases.md) expands the setup, memory and reuse variants for all 598 IDs. The [Criterion sample file](runs/m1-criterion.json) is separate.

In IDs, `n` counts variables, `b` tables, `r` remaining CPU variables, `w` SIMD widths per group and `o` outputs per thread. Inputs are table-major. Direct indexed windows and shuffle trials are public-only. Arithmetic and fixed scans make no constant-time guarantee. Each GPU timing needs CPU agreement, elapsed time, GPU interval when available, setup and storage accounting. Refer to the linked reports for sample definitions and limitations.

### MT01 · Device and runtime

Lead owns this work. Review assigned to Products. Requires Apple Silicon.

Check tool versions, device limits, runtime compilation and command completion before using GPU timings.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT01.device` | checked | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | device | — | [report](001-reference.md) |
| `MT01.limits` | checked | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | device | — | [report](001-reference.md) |
| `MT01.runtime` | checked | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | device | — | [report](001-reference.md) |
| `MT01.probe` | checked | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | device | — | [report](001-reference.md) |
| `MT01.packing` | checked | [`2382e5a15d`](https://github.com/vladfdp/kyet/commit/2382e5a15d4701fb90e6a569e52e1cb9bc63ec7d) | boundaries | — | [report](001-reference.md) |
| `MT01.vectors` | checked | [`2382e5a15d`](https://github.com/vladfdp/kyet/commit/2382e5a15d4701fb90e6a569e52e1cb9bc63ec7d) | GPU + oracle | — | [report](001-reference.md) |
| `MT01.errors` | checked | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | device | — | [report](001-reference.md) |
| `MT01.reuse` | checked | [`2382e5a15d`](https://github.com/vladfdp/kyet/commit/2382e5a15d4701fb90e6a569e52e1cb9bc63ec7d) | boundaries | — | [report](001-reference.md) |
| `MT01.offline.metal` | unavailable | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | xcrun | — | [report](001-reference.md) |
| `MT01.offline.metallib` | unavailable | [`8fed9c1315`](https://github.com/vladfdp/kyet/commit/8fed9c1315b54b8ef03c4b14a55d60ce0d9da57b) | xcrun | — | [report](001-reference.md) |

### MT02 · Reference arithmetic

Reference owns this work. Review assigned to Products. Requires MT01.

Exercise bits 31, 32, 63, 64, 126 and 127 and every one-hot pair. Use identical input bytes across source limb widths. Separate dependent latency from independent throughput.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT02.ref32.base` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref32.mixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT02.ref32.extension` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref32.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref32.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref64.base` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref64.mixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT02.ref64.extension` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref64.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.ref64.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.pmull.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.pmull.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT02.profiler` | unavailable | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | no xctrace | — | [report](004-measurements.md) |

### MT03 · Spaced-bit products

Products owns this work. Review assigned to Reference. Requires MT02.

Compare low and high halves with carryless schoolbook multiplication, recombine at bit 32, then compare reduction, extension products and full folds with independent oracles.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT03.kara.partials` | checked | [`ac7ba94b9e`](https://github.com/vladfdp/kyet/commit/ac7ba94b9e2f90a75820c2ae2f3ad7a060c47a42) | GPU probe | — | [report](002-arithmetic.md) |
| `MT03.kara.recombine` | checked | [`ac7ba94b9e`](https://github.com/vladfdp/kyet/commit/ac7ba94b9e2f90a75820c2ae2f3ad7a060c47a42) | GPU probe | — | [report](002-arithmetic.md) |
| `MT03.kara.reduce` | checked | [`ac7ba94b9e`](https://github.com/vladfdp/kyet/commit/ac7ba94b9e2f90a75820c2ae2f3ad7a060c47a42) | GPU probe | — | [report](002-arithmetic.md) |
| `MT03.kara.mixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT03.kara.extension` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT03.kara.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT03.kara.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](004-measurements.md) |
| `MT03.profiler` | unavailable | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | no xctrace | — | [report](004-measurements.md) |

### MT04 · Shared windows

Windows owns this work. Review assigned to Products. Requires MT02.

Each row holds 256 B. The five maps use 1, 2, 4, 8 and 16 rows with 15, 7, 3, 1 and 0 advances. Check every digit at every position and changing challenges. Scan and shuffle reuse the single row. Verify source lanes and padding on a partial final group.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT04.win1.prepare` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win2.prepare` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win4.prepare` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win8.prepare` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win16.prepare` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win1.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.win1.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win1.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win2.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.win2.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win2.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win4.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.win4.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win4.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win8.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.win8.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win8.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win16.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.win16.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.win16.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.scan.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.scan.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.scan.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.shuffle.digits` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.shuffle.chain` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.shuffle.independent` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT04.shuffle.partial` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT04.profiler` | unavailable | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | no xctrace | — | [report](004-measurements.md) |

### MT05 · Mixed fold

Lead owns this work. Review assigned to Windows. Requires MT02–04.

E1 has 42 GPU comparisons across seven kernels, six CPU baselines and additional controls. Record fresh preparation and reuse separately for each kernel. Check both coordinates for every output, across adjacent tables. Record resident and materialized paths.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT05.cold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | runtime | both | [report](004-measurements.md) |
| `MT05.n16.b1.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b1.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b2.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n16.b4.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b1.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b2.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.ref32` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.kara` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.win1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.win2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.win4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.win8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.n20.b4.win16` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT05.fold.n16.b2.criterion.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |
| `MT05.fold.n16.b2.criterion.end_to_end` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |
| `MT05.fold.n16.b2.criterion.resident` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |
| `MT05.evaluate.n16.b2.criterion.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |
| `MT05.evaluate.n16.b2.criterion.end_to_end` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |
| `MT05.evaluate.n16.b2.criterion.resident` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | dry run + samples | m1-criterion | [report](004-measurements.md) |

### MT06 · Evaluation and tuning

Reference + Lead owns this work. Review assigned to Products. Requires MT05.

Compare one dispatch per coordinate with independent CPU evaluation and check each intermediate. For tuning, hold the workload fixed across valid group widths and output counts. Document unsupported configurations and profiler availability.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT06.intermediates` | checked | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | hardware tests | — | [report](009-correctness.md) |
| `MT06.n16.b4.kara.w1.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w1.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w1.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w2.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w2.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w2.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w4.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w4.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w4.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w8.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w8.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.kara.w8.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w1.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w1.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w1.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w2.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w2.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w2.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w4.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w4.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w4.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w8.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w8.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n16.b4.win16.w8.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w1.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w1.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w1.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w2.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w2.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w2.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w4.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w4.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w4.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w8.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w8.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.kara.w8.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w1.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w1.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w1.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w2.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w2.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w2.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w4.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w4.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w4.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w8.o1` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w8.o2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.n20.b4.win16.w8.o4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](005-fold.md) |
| `MT06.profiler` | unavailable | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | no xctrace | — | [report](004-measurements.md) |

### MT07 · Scratch storage

Lead owns this work. Review assigned to Products. Requires MT06.

Hold the borrowed input, dense arithmetic, dispatch geometry and shared final output fixed. Only intermediate storage changes.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT07.n20.b4.shared` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT07.n20.b4.private` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |

### MT08 · CPU finish

Reference + Lead owns this work. Review assigned to Products. Requires MT06.

Include synchronization, gathering, final CPU folds and result allocation in elapsed time. The all-GPU control has zero coordinates left.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT08.n16.b1.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b1.r2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b1.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b1.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b1.r12` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b4.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b4.r2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b4.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b4.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b4.r12` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b16.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b16.r2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b16.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b16.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT08.n16.b16.r12` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |

### MT09 · Ownership and layout

Products + Reference owns this work. Review assigned to Windows. Requires MT06.

Measure preserved borrowed input, separate first output after consumption, compact alternating storage and strided overwrite. Check every live slot, strided gaps, input preservation, CPU handoff and retained scratch. Report any live Rust input separately.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT09.n16.b4.borrowed.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.borrowed.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.borrowed.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.separate.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.separate.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.separate.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.compact.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.compact.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.compact.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.strided.r0` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.strided.r4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT09.n16.b4.strided.r8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |

### MT10 · First two folds

Reference owns this work. Review assigned to Products. Requires MT06.

Check the second table and final scalars. Compare borrowed, disjoint early fusion with two separate initial passes. Record saved table traffic and scratch.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT10.n16.b4.unfused` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT10.n16.b4.early` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT10.n20.b4.unfused` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT10.n20.b4.early` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |

### MT11 · Last folds

Products owns this work. Review assigned to Reference. Requires MT06, MT08.

Compare a single full threadgroup per dense residual table with individual GPU dispatches and a CPU finish. Report barriers, static memory and supported group sizes. The suffix counts combined coordinates.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT11.n16.b4.unfused` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.tail2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.tail4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.tail8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.tail9` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.unfused` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.tail2` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.tail4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.tail8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.tail9` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.cpu4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n16.b4.cpu8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.cpu4` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |
| `MT11.n20.b4.cpu8` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](006-evaluation.md) |

### MT12 · Equality

Products owns this work. Review assigned to Windows. Requires MT03.

Verify empty and Boolean points, random coordinates, sum one and every weight. Include preparation, storage, output conversion and the one-product CPU control.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT12.n16.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT12.n16.one_product` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT12.n16.gpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT12.n20.cpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT12.n20.one_product` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT12.n20.gpu` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |

### MT13 · Basis change

Windows owns this work. Review assigned to Reference. Requires MT01.

Each case converts 65,536 values. Include setup, reuse, CPU and GPU times, map footprint and readback. Test all one-hot columns, round trips, multiplication and embeddings.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT13.binary64-tower64.fixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.binary64-tower64.public` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.tower64-binary64.fixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.tower64-binary64.public` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.quadratic128-binary128.fixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.quadratic128-binary128.public` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.binary128-quadratic128.fixed` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |
| `MT13.binary128-quadratic128.public` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](007-maps.md) |

### MT14 · Scale and decisions

Lead owns this work. Review assigned to Independent audit. Requires MT05–13.

Compare CPU and GPU at each feasible size. Keep allocated and reused results separate. Record the device and memory reason for every exclusion. Combined candidates require matched controls and a review of regressions before selection.

| Case | Status | Implementation | Checks | Run | Report |
| --- | --- | --- | --- | --- | --- |
| `MT14.n16.b1.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b1.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b4.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b4.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b16.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b16.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b64.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n16.b64.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b1.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b1.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b4.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b4.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b16.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b16.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b64.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n20.b64.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n22.b1.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n22.b1.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n22.b4.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n22.b4.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n22.b16.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n22.b16.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n22.b64.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n22.b64.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b1.fold` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n24.b1.evaluate` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n24.b4.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b4.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b16.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b16.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b64.fold` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n24.b64.evaluate` | excluded | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | 5S budget | — | [report](008-cases.md) |
| `MT14.n16.b4.combined` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.n20.b4.combined` | measured | [`f388ba02a5`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) | CPU + GPU | both | [report](008-cases.md) |
| `MT14.review` | audited | [`74bcc6d`](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) | independent code, coverage and data checks | both, retest, follow-up and Criterion | [audit](final.md#independent-review) |
| `MT14.defaults` | retained explicit choices | [`74bcc6d`](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) | CPU + GPU | retest | [report](final.md) |

## Scope boundaries

The initial scope deferred bit slicing and phase 3. MT16–20 now cover a first product message, an additive transform in its native basis, bit-sliced Boolean tables and selected reductions. Full prover integration, general circuits, monomial conversion for encoding, retaining planes through several shrinking folds and general no-copy wrappers remain open.

Other candidates described for later comparison include direct Binary128 products with basis changes, eight-bit challenge maps and multiple batches in flight. They are distinct from the five accepted four-bit positional tables and the public byte maps for fixed basis conversions.

## Retest ledger

The planning IDs above use o for outputs per thread, equivalent to p in the measurement IDs. [008](008-cases.md) expands them to all timed cases. At [74bcc6d](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) all 598 IDs ran in final-forward and final-reverse. The [full retest ledger](runs/final-summary.tsv) has one entry per case, including slower implementations. The [additional ledger](runs/follow-summary.tsv) adds a separate 246-case sweep in follow-1 through follow-4. The prerequisite was an executable and checked full baseline. Each measured row passed its output check, with setup success checked separately. Review assignments by MT number above apply to the following rows.

| Group | Individual cases | Owner | Status | Record |
| --- | ---: | --- | --- | --- |
| MT01 setup | 12 | Lead | measured | [Retest](013-retest.md) |
| MT02–04 latency | 33 | Reference | measured | [Single-pair chains](011-latency.md) |
| MT05 packing | 8 | Lead | measured | [Boundary copies](012-residency.md) |
| MT06–11, MT14 evaluation | 97 | Products and lead | measured | [Shape sweep](012-residency.md) |
| MT13, MT14 conversion | 96 | Products | measured | [Conversion scale](010-conversion-scale.md) |
| MT05 Criterion | 6 | Products | paired | [Revision comparison](runs/criterion-compare.tsv) |

## MT14 · Regression follow-up

The lead and independent auditor verified the settings, sample sets, pool capacities and summaries. The [paired ledger](runs/paired.tsv) records all 108 comparisons across the 12 full and 12 filtered pairs. The [cost ledger](runs/cost.tsv) records all 128 process and treatment combinations. Both campaigns compare f388ba0 and 74bcc6d. The latter uses the identical [diagnostic at 2fd1dd6](https://github.com/vladfdp/kyet/blob/2fd1dd6f655ec6547643a0d1eb838580fcd586c8/crates/metal/examples/evaluation_cost.rs). [Findings and controls](014-regression.md).

## Follow-up workload coverage

[All individual cases, controls, ratios and peak bytes](runs/alt-compare.tsv) · [Raw protocol](015-alternatives.md#reproduction). The lead integrated and timed these cases at 2fb101b. Each measured result passed its CPU check.

| Group | Cases | Owner | Review | Requires | Status | Record |
| --- | ---: | --- | --- | --- | --- | --- |
| MT15 dense | 60 | Reference and audit | Products | MT06, MT14 | measured | [015](015-alternatives.md) |
| MT15 maps | 16 | Products | Lead | MT13 | measured | [015](015-alternatives.md) |
| MT16 product messages | 8 | Products | Lead | MT03, MT05 | measured | [016](016-consumers.md) |
| MT16 additive FFT | 12 | Audit | Products | MT03 | measured | [016](016-consumers.md) |
| MT17 Boolean layouts | 37 | Reference | Products | MT15 | measured | [016](016-consumers.md) |
| MT18 dense products | 47 | Audit | Lead | MT15 | measured | [017](017-tuning.md) |
| MT18 degree-128 scans | 80 | Products | Reference | MT13, MT15 | measured | [017](017-tuning.md) |
| MT18 packed rows | 40 | Reference | Lead | MT17 | measured | [017](017-tuning.md) |

The [MT18 ledger](runs/tune-compare.tsv) enumerates each measured variant, size, CPU control and run ratio at 65076e1.

## Confirmation and sustained comparisons

| Group | Revision | Cases | Owner | Review | Requires | Status and individual records |
| --- | --- | ---: | --- | --- | --- | --- |
| MT19 dense | d57a3b4 | 44 | Lead | Products | MT15, MT18 | [Measured](runs/confirm-compare.tsv) |
| MT19 Boolean | d57a3b4 | 35 | Reference | Products | MT17, MT18 | [Measured](runs/confirm-robust.tsv) |
| MT19 fixed maps | d57a3b4 | 24 | Lead | Audit | MT13, MT18 | [Measured](runs/confirm-summary.tsv) |
| MT20 product reductions | d57a3b4 | 12 | Products | Audit | MT16 | [Measured](runs/rounds-compare.tsv) |
| MT20 dense revision pairs | 74bcc6d and d57a3b4 | 3 × 12 pairs | Lead | Products and audit | MT14, MT19 | [Measured](runs/fix.tsv) |
| MT21 dense interleaving | 2de7f42 | 7 × 14 blocks | Audit | Products | MT20 | [Measured](runs/interleave-summary.tsv) |
| MT21 sustained Boolean | 2de7f42 | 12 | Reference | Audit | MT19 | [Measured](runs/steady-summary.tsv) |

[018](018-confirmation.md) links all eight confirmation processes, six message processes, their earlier runs and replacements. [019](019-evaluation-fix.md) records the three Criterion campaigns and one rejected pair. [020](020-sustained.md) covers six processes each for the two controlled drivers. The per-case ledgers above give the shapes, variants, controls and sizes. The [audit](study/audit.py) checks the selected samples against their manifests and confirms process ratios.

## MT22 · Packed weight reuse

At bb37ec5, Products implemented parity variants 8–10, Lead implemented two-lane panels 11–12, Reference prepared the balanced driver and Audit supplied independent device tests. Cross-review covered indexing, active lanes, pool lifetimes, scratch counts and timing boundaries. Requires MT17–MT21. All 11 treatments measured across 22 processes. [Cases and counts](runs/blocked-summary.tsv) · [Ratios](runs/blocked-compare.tsv) · [Attempts](runs/m1-blocked.json) · [Decision and reproduction](021-row-sharing.md).

## MT23 · Known points on the same input

At 8fa4901, Reference implemented the resident handle and command grouping, Products supplied independent tests, Lead built the timing driver, and Audit checked ownership, synchronization, peak memory and the eight-order design. Requires MT17–MT22. Each process runs two fresh CPU controls, four fresh GPU treatments and two prepared controls. [Report](022-resident.md) · [First series](runs/resident-compare.tsv) · [Lower-load repeat](runs/isolated-compare.tsv) · [Per-case counts and peaks](runs/isolated-summary.tsv) · [All attempts](runs/m1-isolated.json).
