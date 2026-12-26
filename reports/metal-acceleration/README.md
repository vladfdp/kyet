# Metal acceleration review

**Four known points.** With 128 packed Boolean tables of 2²⁰ entries, [one copy and one wait](022-resident.md) reached **12.71× versus one CPU thread and 4.93× versus four workers**. All eight lower-load process medians cleared 10× against one thread. The balanced single-point result was [5.28×](021-row-sharing.md). See the [synthesis](final.md) for what to use, scratch sizes, and the unaccelerated cases.

**Dense and single-point measurements.** [The revised evaluator](019-evaluation-fix.md) reduced dense GPU wall time by 22.20% across 12 matched pairs. CPU still wins at two tables of 16 variables. At 128 packed Boolean tables of 20 variables the prepared GPU path reached [11.82× on short calls](018-confirmation.md) and [7.39× sustained](020-sustained.md) against single-thread controls.

**Original regression.** The [48-process investigation](014-regression.md) found median paired evaluation changes of −1.17% and −0.84%. The original +22.10% observation did not repeat consistently. Explicit input recycling cut wall time by 18.34% on the newer build in the separate allocation diagnostic.

**Branch-only evidence. Exclude this directory before any merge.** Keep the last evidence commit accessible. Squashing retains the files at the tip.

[Final synthesis and independent audit](final.md) · [Experiment tracker](experiments.md) · [Decision log](decisions.md)

| Implementation | Milestone | Outcome |
| --- | --- | --- |
| 8fed9c1 | [Device and compiler](001-reference.md) | Runtime MSL and shared readback on Apple M1 |
| 2382e5a15d4701fb90e6a569e52e1cb9bc63ec7d | [Masked reference](001-reference.md) | Two limb layouts passed shared vectors and CPU comparisons |
| ac7ba94 | [Karatsuba](002-arithmetic.md) | Intermediate products, base and extension outputs passed |
| ce5d1b2 | [Positional maps](002-arithmetic.md) | All digits including padded SIMD groups passed |
| 1f2e8f6 | [Ownership and schedule](003-schedules.md) | Disjoint slots and in-place first fold checked |
| dace16e | [Full evaluation](003-schedules.md) | Shared, private, CPU finish, dense and strided paths checked |
| 61e6fad | [Fusion](003-schedules.md) | Both regions matched unfused results |
| dcdc147 | [Equality and conversions](007-maps.md) | CPU agreement, both access policies |
| f388ba0 | [Measurement protocol](004-measurements.md) | [Folds](005-fold.md), [evaluation](006-evaluation.md), [maps](007-maps.md), [all 598 cases](008-cases.md), [checks](009-correctness.md) |

The branch starts at ae42fa258b8f3d77919b238bc7ee72fe58d6cdba. Review code with `git diff origin/main...HEAD -- . ':(exclude)reports/metal-acceleration/**'`. Run the hardware checks explicitly with `MTL_DEBUG_LAYER=1 cargo test -p kyet-metal -- --ignored --test-threads=1`. Standard workspace tests include the portable checks. The tracker records six memory exclusions and the unavailable offline tools.

## Retest and final decision

At [74bcc6d](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) typed packing skips a clearing pass and the explicit Metal fold uses fixed-access Karatsuba. The full harness and matched Criterion target ran again, along with four alternating follow-up processes.

| Report | Contents |
| --- | --- |
| [010](010-conversion-scale.md) | Cached basis conversion from 4,096 to 262,144 elements |
| [011](011-latency.md) | One mixed pair with 1, 64 or 256 dependent steps |
| [012](012-residency.md) | Four-run evaluation and packing controls |
| [013](013-retest.md) | Full retest, six matched Criterion comparisons and commands |
| [Final synthesis](final.md) | Recommendations, regressions, gaps, audit and merge boundary |

The [raw run directory](runs/) contains the original and retest samples, device logs, manifests and aggregate TSVs. [Initial timing protocol](004-measurements.md) · [Retest protocol](013-retest.md)

## Expanded investigation

| Implementation | Study | Findings |
| --- | --- | --- |
| 2fd1dd6 | [014 · Regression, order and recycling](014-regression.md) | 24 pairs plus eight instrumented pairs |
| 2a7ea5a | [015 · Dense factorization, tiles and fixed scans](015-alternatives.md) | Single GPU dispatch and CPU finish, matched split CPU |
| 470115f | [016 · Product round and additive evaluation](016-consumers.md) | First sumcheck message and additive FFT |
| 2fb101b | [016 · Packed Boolean and bit-sliced MLEs](016-consumers.md#phase-4--packed-and-bit-sliced-boolean-mles) | [133 comparisons](runs/alt-compare.tsv) in four timing orders |
| 65076e1 | [017 · Arithmetic, scans and packed layouts](017-tuning.md) | [167 comparisons](runs/tune-compare.tsv) across six processes |
| d57a3b4 | [018 · Confirmation and message reductions](018-confirmation.md) | 103 confirmation cases, 12 message cases, two seeds across tuning and confirmation |
| 74bcc6d → d57a3b4 | [019 · Dense schedule and recycling](019-evaluation-fix.md) | 12 matched pairs, 22.20% lower end-to-end time, 24.35% lower resident time |
| 2de7f42 | [020 · Interleaved and sustained calls](020-sustained.md) | 84 blocks and six sustained runs, with four-worker CPU comparison |
| bb37ec5 | [021 · Sharing packed weights](021-row-sharing.md) | 11 treatments × 22 balanced orders, 3,630 measurements. Retain the two-lane default. |
| 8fa4901 | [022 · Packed tables at four known points](022-resident.md) | Two balanced eight-process series, fresh and prepared weights, four-worker CPU control, shared command and repeated uploads |
