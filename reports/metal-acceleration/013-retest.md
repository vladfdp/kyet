# 013 · Repeating the measurements after changing the Metal default

**Follow-up.** The [48-process investigation](014-regression.md) found median paired evaluation changes of −1.17% and −0.84%. The original +22.10% observation did not repeat consistently. Explicit input recycling cut wall time by 18.34% on the newer build in the separate allocation diagnostic.

[Chronology](README.md) · [Decision log](decisions.md) · [Initial protocol](004-measurements.md) · [Run metadata](runs/retest.json)

The implementation at [74bcc6d6f396883e19d48f67dc25043aed1487a9](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) uses spaced-bit Karatsuba in the explicit Metal fold and skips the clearing pass when typed packing overwrites every word. Public fill callbacks still receive zeroed storage. Evaluation already used Karatsuba. Both retained references remain callable. No CPU caller has been redirected to Metal.

The test suite now checks command completion with synthetic scheduled, failed and successful statuses rather than provoking a hardware fault. It checks prepared-map identity and invalid launches. It also reproduces eight challenges × 128 random differences at each of two widths on real hardware. All 18 device tests passed with Metal validation, alongside the workspace checks in [009](009-correctness.md).

## Paired Criterion check

The [before](runs/m1-criterion.json) and [after](runs/m1-final.json) snapshots use identical Criterion sources, manifests, Cargo.lock, build settings, Apple M1 platform and Rust 1.92.0 toolchain. The [compatibility-checked report](runs/criterion-compare.tsv) compares f388ba0 with 74bcc6d. Each row uses two 16-variable tables and 30 flat samples. End to end includes input packing, dispatch, synchronization, Rust output materialization and destruction. Resident folds omit input packing and Rust readback. The input is already packed for resident evaluation. Ratios divide the earlier filtered median by the later one.

| Criterion ID | Before µs | After µs | Speedup | Kept before | Kept after |
| --- | ---: | ---: | ---: | ---: | ---: |
| `metal/evaluate/b2-n16/cpu` | 208.297 | 207.150 | 1.006× | 28 | 30 |
| `metal/evaluate/b2-n16/end_to_end` | 1404.103 | 1714.476 | 0.819× | 30 | 30 |
| `metal/evaluate/b2-n16/resident` | 1153.880 | 1248.382 | 0.924× | 30 | 30 |
| `metal/fold/b2-n16/cpu` | 50.214 | 65.741 | 0.764× | 28 | 30 |
| `metal/fold/b2-n16/end_to_end` | 1417.599 | 850.401 | 1.667× | 30 | 29 |
| `metal/fold/b2-n16/resident` | 1126.692 | 717.471 | 1.570× | 30 | 30 |

This is one comparison per revision. The CPU and resident evaluation controls capture variability even where the algorithm did not change. The fold comparison includes two edits. Isolate the arithmetic with the matched kernels below and the packing workflow with [012](012-residency.md). The release matrix driver gained new cases so its results stay separate by revision. No ratio pairs matrix times across revisions.

## Retest on the same 598 IDs

[Forward](runs/final-forward.tsv) · [Reverse](runs/final-reverse.tsv) · [All case medians, retained counts, ranges and peak payloads](runs/final-summary.tsv)

The original [case ledger](008-cases.md) describes the same IDs and payloads at f388ba0. This retest uses a fresh process in each direction and checks every output. Each sample zero warms one case. Setup occurs once per process, with system caches uncontrolled. The same six scale exclusions apply. All GPU rows in the next table start with ordinary Rust tables and end with Rust results. Fresh calls retire their pooled buffers first. Reuse retains buffers and the prepared challenge. Owned updates the original packed input in place. All times are filtered wall medians in µs.

| n | B | CPU | Ref32 fresh | Kara fresh | Ref32 / Kara | Kara reuse | CPU / reuse | Kara owned | Public k16 reuse |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 1 | 45.42 | 825.65 | 676.12 | 1.221× | 534.79 | 0.085× | 535.25 | 465.44 |
| 16 | 2 | 78.50 | 1190.04 | 995.44 | 1.195× | 771.62 | 0.102× | 786.67 | 680.73 |
| 16 | 4 | 176.42 | 2446.50 | 2486.88 | 0.984× | 1716.02 | 0.103× | 1707.04 | 1386.69 |
| 16 | 16 | 742.83 | — | 6590.29 | — | 4610.81 | 0.161× | 4182.96 | 3100.06 |
| 16 | 64 | 1735.69 | — | 20107.77 | — | 12358.90 | 0.140× | 13901.69 | 8684.90 |
| 20 | 1 | 520.38 | 6676.17 | 5778.90 | 1.155× | 4033.08 | 0.129× | 3978.85 | 2826.46 |
| 20 | 2 | 910.35 | 14443.44 | 10350.94 | 1.395× | 7323.75 | 0.124× | 7275.00 | 4704.67 |
| 20 | 4 | 1755.42 | 22065.08 | 19884.71 | 1.110× | 13770.10 | 0.127× | 13693.33 | 10090.90 |
| 20 | 16 | 8634.06 | — | 78795.62 | — | 53887.21 | 0.160× | 47821.58 | 42637.27 |
| 22 | 1 | 2195.96 | — | 17239.29 | — | 15347.17 | 0.143× | 14023.96 | 8783.56 |
| 22 | 4 | 8582.83 | — | 84126.38 | — | 50452.96 | 0.170× | 44920.06 | 46195.12 |
| 24 | 1 | 8009.27 | — | 82514.75 | — | 52163.48 | 0.154× | 53451.04 | 44895.85 |

### Shared-point evaluation

Each resident trial excludes packing. The packed-on-call column is the dense borrowed schedule and includes the input copy. The fastest measured nonresident variant is selected from the cases executed at that shape. Wins compare unfiltered within-run medians to that run's CPU path. Repeating the trial in reverse order checks sensitivity to order. The [four extra runs](012-residency.md) remain separate to reveal between-campaign variation.

| n | B | CPU µs | Resident µs | CPU / resident | Wins | Packed on call µs | Fastest from Rust | Wall µs | CPU / best | Wins |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| 16 | 1 | 166.167 | 710.208 | 0.234× | 0/2 | 750.604 | borrowed/r8 | 638.438 | 0.260× | 0/2 |
| 16 | 2 | 393.708 | 1,017.667 | 0.387× | 0/2 | 1,085.229 | compact/r0 | 1,017.417 | 0.387× | 0/2 |
| 16 | 4 | 1,004.271 | 1,646.459 | 0.610× | 0/2 | 1,728.021 | strided/r4 | 1,620.583 | 0.620× | 0/2 |
| 16 | 16 | 2,471.666 | 2,933.583 | 0.843× | 1/2 | 3,683.541 | borrowed/r4 | 3,165.125 | 0.781× | 0/2 |
| 16 | 64 | 7,266.000 | 6,151.625 | 1.181× | 2/2 | 8,656.958 | compact/r0 | 7,769.312 | 0.935× | 1/2 |
| 20 | 1 | 2,569.292 | 2,447.104 | 1.050× | 1/2 | 2,963.917 | compact/r0 | 2,847.166 | 0.902× | 1/2 |
| 20 | 2 | 4,128.708 | 3,255.833 | 1.268× | 2/2 | 5,070.771 | compact/r0 | 4,020.146 | 1.027× | 1/2 |
| 20 | 4 | 7,983.917 | 6,152.146 | 1.298× | 2/2 | 7,882.980 | borrowed/r0 | 7,882.980 | 1.013× | 1/2 |
| 20 | 16 | 39,531.250 | 24,209.125 | 1.633× | 2/2 | 30,860.500 | combined/r0 | 30,418.792 | 1.300× | 2/2 |
| 22 | 1 | 8,094.562 | 6,171.875 | 1.312× | 2/2 | 8,156.333 | compact/r0 | 7,917.979 | 1.022× | 1/2 |
| 22 | 4 | 40,543.166 | 24,288.105 | 1.669× | 2/2 | 30,896.625 | combined/r0 | 30,387.583 | 1.334× | 2/2 |
| 24 | 1 | 39,731.291 | 24,723.291 | 1.607× | 2/2 | 31,880.583 | compact/r0 | 30,175.895 | 1.317× | 2/2 |

### Same-revision controls for four 20-variable tables

These filtered medians include Rust inputs, packing and the final wait. Input payload is 32 MiB. Only the storage-mode pair uses a separate shared 64-byte result in both configurations.

| Control | Candidate | Control µs | Candidate µs | Ratio | Candidate GPU µs |
| --- | --- | ---: | ---: | ---: | ---: |
| shared/r0 | private/r0 | 8222.209 | 8038.188 | 1.023× | 6195.855 |
| compact/r0 | strided/r0 | 9159.812 | 10279.479 | 0.891× | 7545.542 |
| borrowed/r0 | compact/r0 | 7882.980 | 9159.812 | 0.861× | 6485.562 |
| borrowed/r0 | borrowed/r4 | 7882.980 | 9380.542 | 0.840× | 6903.855 |
| borrowed/r0 | borrowed/r8 | 7882.980 | 9452.562 | 0.834× | 7073.417 |
| borrowed/r0 | early/r0 | 7882.980 | 9003.291 | 0.876× | 6944.104 |
| borrowed/r0 | tail2/r0 | 7882.980 | 8668.562 | 0.909× | 5954.875 |
| borrowed/r0 | tail4/r0 | 7882.980 | 10252.146 | 0.769× | 6658.792 |
| borrowed/r0 | tail8/r0 | 7882.980 | 8117.126 | 0.971× | 5828.604 |
| borrowed/r0 | tail9/r0 | 7882.980 | 8831.791 | 0.893× | 6432.730 |
| borrowed/r0 | combined/r0 | 7882.980 | 8493.541 | 0.928× | 6095.396 |

## Exact reproduction

Use the [original lock and environment](004-measurements.md) and build the release example at 74bcc6d. Hold a shared lock during builds and dry runs, then an exclusive lock for all measurements. Run the following in a fresh recording directory under the workspace target, using the workspace root as the working directory. The recorder needs both named Criterion runs for the comparison. The first is made at f388ba0.

```sh
cargo build --locked --release -p kyet-metal --example matrix
target/release/examples/matrix --follow-up --test
# Under the exclusive lock
for i in 1 2 3 4
do
  case "$i" in
    2|4) set -- --reverse ;;
    *) set -- ;;
  esac
  target/release/examples/matrix --follow-up "$@" > "target/follow-$i.tsv"
done
target/release/examples/matrix > target/final-forward.tsv
target/release/examples/matrix --reverse > target/final-reverse.tsv
python3 benches/metal_summary.py target/follow-[1234].tsv > target/follow-summary.tsv
python3 benches/metal_summary.py target/final-forward.tsv target/final-reverse.tsv > target/final-summary.tsv
python3 benches/record.py --run m1-final --bench metal --warm-up-time 0.2 --measurement-time 0.6 --sample-size 30 --nresamples 10000
python3 benches/report.py --run m1-final --against m1-criterion
```

All additional experiments use the seed, units, hardware and output validation in [004](004-measurements.md). The [246-case follow-up summary](runs/follow-summary.tsv) covers 12 setup, 33 single-chain, 96 conversion, 97 evaluation and eight packing cases. All timings and per-case peak estimates are retained, including regressions. Use the record at the same revision and the same campaign for every comparison.

## Interpreting the controls

The six Criterion cases use distinct allocation behavior from the matrix. At S = 1 MiB, Criterion's initial evaluation can leave S/2 dormant after the next packed input takes the S buffer. An end-to-end fold can hold 4.5 MiB of payload then. A resident fold still allocates its output. Criterion repacks and drops the evaluation input, whereas the matrix returns the input to the buffer pool. The unchanged CPU and resident evaluation controls varied. These measures are separate from the matrix.

The four follow-up processes and two full retest processes used the same exclusive lock. VM counters increased by 311 swap-ins and zero swap-outs across the group. No claim is made about CPU frequency, thermal state or other OS scheduling. The driver logs contain no device errors. Both timed Criterion snapshots reported clean source state and the compatibility check passed. The two full matrices have identical case IDs and logical peak estimates, while the example source changed. Use within-revision comparisons for the matrix.
