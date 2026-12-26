# 018 · Confirmation on new inputs

Implementation [d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44](https://github.com/vladfdp/kyet/commit/d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44). The [selection run](017-tuning.md) used seed 42. We chose seed 309 and the schedules in advance, then kept the code fixed. Each shape uses one new deterministic fixture, with the point drawn after the tables. Repetitions measure timing stability on that fixture. They do not sample a population of points.

## Timing controls

Use the [main comparison](runs/confirm-robust.tsv) for process-level results. Within each process, take the median of nine calls after a preliminary check and one logged warm-up. Divide the matched control by the candidate, then take the median of those eight ratios. Time columns show medians of the eight process medians in µs. Their quotient can differ from the median ratio. Ratios above one favor the candidate. Keep all calls, including atypically slow ones. Odd processes run forward, even ones reverse shapes and treatments within each workload family. Family order is fixed.

The [pooled comparison](runs/confirm-compare.tsv) and [raw and filtered medians](runs/confirm-summary.tsv) also give wall times filtered with the existing inclusive outer Tukey rule, GPU intervals, estimated peak payloads and unfiltered process ratios. In that ledger the baseline is the ordinary CPU implementation for each group. All CPU controls run on one thread. The two CPU crates and their PMULL path are unchanged. Timings cover warm synchronous calls including scalar or vector materialization. Context creation, lazy pipeline compilation, assertions and destruction of the returned object fall outside the timer. Prepared maps, factors or packed batches are charged to memory. CPU oracle fixtures and allocator and driver overhead are excluded.

## Interference and repeat

The first campaign ran 05:42:09–05:44:16 UTC on 26 December 2026 on AC power. The shared lock was held exclusively, yet a separate NTT benchmark used 380.9% CPU at 05:43:48. Total observed CPU usage at that instant was 756.4%. A spot check reported no recorded thermal warning. Four swap-ins and zero swap-outs occurred during this campaign. Treat the entire first pass as contaminated. Keep its [process ratios](runs/busy-robust.tsv), [comparison](runs/busy-compare.tsv), [summary](runs/busy-summary.tsv) and all raw calls. For example, 128 × 2²⁰ fresh calls beat the faster CPU by a median 10.14× and cleared 10× only four times. No values from that run enter the new estimates.

The second eight-process sweep ran from 05:47:53–05:49:13 UTC, with 20 swap-ins and zero swap-outs. Its [monitor](runs/repeat-load.tsv) and [time log](runs/repeat.txt) identified compiler activity during processes 2, 7 and 8. Keep the [unadjusted process estimates](runs/observed-robust.tsv) and [pooled estimates](runs/observed-summary.tsv). The [second message sweep](runs/second-rounds-compare.tsv) coincided with the start of another benchmark at 05:49:14. Re-run each affected process with the same arguments and order and repeat all six message processes. The replacements are separate independent measurements taken later, so numerical slot order no longer denotes chronological order.

The replacement launcher [quiet.py](study/quiet.py) checks for an idle start, then samples aggregate CPU load about twice per second. It rejects the entire process if a known neighboring workload appears or the monitored compilers together exceed 10% of one core at a sample. This rule uses no timing results. The [confirmation attempts](runs/m1-replace.json) and [message attempts](runs/m1-steps.json) contain all load traces and outcomes. Load rows are UTC, total CPU %, measured program %, neighboring workload count, neighboring CPU % and compiler CPU %. Sampling cannot exclude brief overlap, other applications, scheduling or thermal effects.

## Native packed evaluation

Both CPU paths receive the same packed words as the GPU. Each word stores 32 successive zero or one values of a Boolean MLE. The scalar path visits one row at a time. The panel control uses four independent accumulators per coordinate across rows, so one low weight can serve four rows. For each process take the faster of the two CPU medians. That gives the GPU the more demanding single-thread comparison. Fresh calls construct factors on both sides, using ordinary RAM and no device calls for the CPU. Prepared calls share the same factor, including the low weights in shared memory. The GPU call includes copying the input to a pooled buffer, dispatch, synchronization, high-weight CPU work and returning the result. It excludes any conversion from arbitrary dense data.

The default uses two lanes per row starting at 2 MiB of input. The original 32-lane path remains for smaller inputs. A P-byte source needs a second P-byte shared copy and P/8 bytes of partial sums plus factors, point and result. The panel payload explicitly charges its 96 B of local arrays. Ordinary scalar locals, threadgroup state and runtime overhead are excluded. The untimed oracle and the CPU control use the same weight expansion. Separate tests check the packed paths against dense multilinear evaluation.

| Weights | Tables × entries | Faster CPU µs | GPU µs | Median speedup | Range | Above 10× |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| fresh | 2 × 2¹⁶ | 50.73 | 293.73 | 0.22× | 0.15–0.45× | 0/8 |
| fresh | 64 × 2¹⁸ | 6071.96 | 1383.04 | 4.43× | 3.97–5.55× | 0/8 |
| fresh | 32 × 2²⁰ | 12145.77 | 2607.46 | 4.66× | 4.44–6.31× | 0/8 |
| fresh | 64 × 2²⁰ | 23829.65 | 3898.83 | 6.21× | 5.94–9.95× | 0/8 |
| fresh | 128 × 2²⁰ | 47807.96 | 6031.17 | 8.46× | 6.95–11.27× | 3/8 |
| prepared | 2 × 2¹⁶ | 47.96 | 247.10 | 0.22× | 0.16–0.64× | 0/8 |
| prepared | 64 × 2¹⁸ | 6129.60 | 1184.08 | 5.60× | 4.00–8.02× | 0/8 |
| prepared | 32 × 2²⁰ | 12042.17 | 1923.73 | 7.42× | 4.62–12.15× | 2/8 |
| prepared | 64 × 2²⁰ | 23895.88 | 2833.44 | 9.999× | 6.35–16.96× | 4/8 |
| prepared | 128 × 2²⁰ | 47668.54 | 4617.58 | 11.82× | 6.32–17.53× | 5/8 |

At 128 tables with prepared weights, the median clears 10× and five processes clear it individually. The same input with fresh weights falls below 10× on the median. At 64 tables the prepared median is just below 10× before rounding. All large shapes beat the CPU in eight processes. At 2 × 2¹⁶ the CPU won every time. For all four large shapes the new prepared path also beat the prior 32-lane path in every process. At 128 tables, the prepared median ratio was 8.93× forward and 12.87× in reverse. Forward, after the panel CPU, the pooled GPU interval fell from 8.232 ms at sample zero to 5.818 ms at samples 1–3 and 4.342 ms at samples 7–9. In reverse the previous arm was the 32-lane GPU kernel and those three medians were 2.586, 2.587 and 2.586 ms. The association with order is clear. The clock state was unobserved. [020](020-sustained.md) tests a longer warm-up and a parallel CPU control.

## Dense Binary64 evaluation

Each GPU row below starts with the same Rust tables and recycles the input copy. For one to four 16-variable tables compare the original borrowed fold sequence with the new split schedule. The last two rows check the wrapper when the underlying schedule stays unchanged. Time differences in those rows cannot establish a kernel improvement.

| Tables × entries | CPU folds µs | CPU split µs | Original GPU release µs | New table call µs | Original GPU / new | GPU wins vs release |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 × 2¹⁶ | 142.33 | 76.69 | 662.58 | 496.58 | 1.32× | 8/8 |
| 2 × 2¹⁶ | 261.73 | 133.13 | 954.35 | 725.79 | 1.30× | 8/8 |
| 3 × 2¹⁶ | 470.98 | 235.58 | 1287.69 | 984.69 | 1.29× | 8/8 |
| 4 × 2¹⁶ | 597.85 | 331.52 | 1434.46 | 1090.52 | 1.25× | 8/8 |
| 32 × 2¹⁶ | 3939.06 | 2237.06 | 4393.71 | 4037.17 | 1.05× | 6/8 |
| 4 × 2²⁰ | 6775.83 | 3814.54 | 7886.73 | 7644.90 | 1.01× | 4/8 |

The new schedule beat the old one in all 32 release comparisons on the targeted shapes, including three additional batch counts. It also won all 32 drop comparisons and 30 of 32 resident comparisons. The two losses were for four resident tables in processes 2 and 6, from 1174.21 to 1182.50 and 1226.25 to 1235.42 µs. It lost to the CPU split in every process on every shape. At 2 × 2¹⁶ the old and new **drop** paths took 1096.63 and 847.60 µs, a 1.25× median ratio. Using the new table call in place of the old drop pattern gave 1.47×. With a resident input, 934.06 fell to 714.65 µs, or 1.31×. These short sample comparisons complement the [paired Criterion study](019-evaluation-fix.md).

## Fixed 128-bit scans

The new path applies eight constant columns per step and shares them across four outputs. [MLX at 972d364](https://github.com/ml-explore/mlx/blob/972d3640ecb96cc9034fe8df5611333dddc8c214/mlx/backend/metal/kernels/quantized.h#L636-L747) also reuses inputs across four outputs in a matrix-vector kernel. Its math and lane assignment differ. Both directions below use a cached map. Fresh and pooled refer only to the two shared payload buffers. All rows start and finish with Rust words. Active storage remains four payloads plus the 2 KiB map. Two payload buffers may remain cached after return.

| Direction and entries | CPU µs | Fresh general µs | Pooled general µs | New GPU µs | CPU / new |
| --- | ---: | ---: | ---: | ---: | ---: |
| Quadratic → Binary 2¹⁸ | 6889.00 | 4214.67 | 3327.06 | 1774.46 | 3.92× |
| Quadratic → Binary 2¹⁹ | 13275.04 | 8525.15 | 6471.87 | 3364.23 | 3.99× |
| Quadratic → Binary 2²⁰ | 26551.81 | 11567.46 | 7827.35 | 5846.06 | 5.12× |
| Binary → Quadratic 2¹⁸ | 6835.63 | 4272.67 | 3374.98 | 1767.69 | 3.91× |
| Binary → Quadratic 2¹⁹ | 13234.60 | 8462.96 | 5648.42 | 3361.42 | 3.96× |
| Binary → Quadratic 2²⁰ | 26334.63 | 11828.94 | 8369.40 | 6426.48 | 4.09× |

The new default won all 48 process comparisons against each of the three controls. The 2¹⁹ cases were held out of the scan sweep. Public indexed lookups and all degree-64 maps still use the general conversion method.

## First product message

[Lambdaworks at f70cf2f](https://github.com/lambdaclass/lambdaworks/blob/f70cf2f0ee28f5662b0cc33a524102548ba18c75/crates/math/src/gpu/metal/shaders/sumcheck/sumcheck_contribute.h.metal#L28-L56) combines per-thread contributions through shared reductions. [llama.cpp at 525dba5](https://github.com/ggml-org/llama.cpp/blob/525dba5653262812d0a607e9ef1d81a9c74a2fee/ggml/src/ggml-metal/kernels/softmax.metal#L173-L204) combines SIMD-local sums only when a group spans multiple SIMD groups. We tried a separate XOR reduction in kyet's binary fields. One lane from each SIMD group publishes three field elements, then the first group combines them after a single converged barrier. Unused lanes contribute zero. Each pair of tables returns three Binary64 coefficients in the original order. This measures a resident message only. See [016](016-consumers.md) for the later challenge and fold.

Every workgroup with g SIMD groups covers up to 256g suffixes. At two 20-variable tables or 32 tables with 16 variables, the host partial array shrinks from 49,152 to 12,288 or 6,144 bytes. For two 16-variable tables those numbers are 3,072, 768 and 384. The two extra kernels use 96 and 192 bytes of threadgroup storage respectively. Only one partial per pair is needed for very small tables. The GPU measurements start with a preserved packed batch, wait for the GPU and include the CPU XOR of all partials. The additional preflight in each arm checks the result and lets the driver measure actual scratch capacity.

These are the pooled filtered wall medians in µs, with 54 measured calls per cell before filtering. The [ledger](runs/rounds-compare.tsv) includes per-process speedups and the [summary](runs/rounds-summary.tsv) includes command intervals and retained counts.

| Binary64 tables × entries | CPU | One SIMD group | Four per group | Eight per group | CPU / eight |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 × 2¹⁶ | 50.292 | 376.896 | 382.667 | 366.646 | 0.14× |
| 32 × 2¹⁶ | 884.396 | 1230.083 | 1242.375 | 1266.709 | 0.70× |
| 2 × 2²⁰ | 762.000 | 1231.479 | 1163.355 | 1250.772 | 0.61× |

Eight SIMD groups reduced partial storage by 87.5% and lost all 18 comparisons to CPU. The fastest group size changed with the shape. Keep the extra reductions available for experiments. CPU remains the preferred first-round path. There is no full proof benchmark here. For a different use of local synchronization, [ministark at ff5bf80](https://github.com/andrewmilson/ministark/blob/ff5bf802096cc775b93235a2364c442e9cbc4577/gpu/src/metal/fft_shaders.h.metal#L60-L108) runs several transform stages in threadgroup memory. The [additive FFT here](016-consumers.md) uses separate dispatches and a different basis. Its timings do not establish the performance of a fused transform.

## Reproduction and audit trail

Seven-core Apple M1, 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0, default release flags, AC power and validation off while timing. Save the [study directory](study/) from the report revision and set `d` to its absolute path. From a clean source tree at the implementation revision, use fresh destinations.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --release --locked -p kyet-metal --example alternatives
python3 "$d/lock.py" dev target/release/examples/alternatives --confirm --test
python3 "$d/lock.py" dev target/release/examples/alternatives --rounds --test
python3 "$d/lock.py" time python3 "$d/watch.py" sh -ec '
  sh "$1/confirm.sh" target/bench-runs/m1-repeat
  sh "$1/rounds.sh" target/bench-runs/m1-groups
' sh "$d" >target/repeat-load.tsv
r=target/bench-runs/m1-confirm-quiet
python3 "$d/quiet.py" "$r" confirm 1 2 3 4 5 6 7 8
python3 benches/metal_summary.py "$r"/confirm-[1-8].tsv > "$r/confirm-summary.tsv"
python3 "$d/compare.py" "$r" confirm 8
python3 "$d/robust.py" "$r" confirm
r=target/bench-runs/m1-steps
python3 "$d/quiet.py" "$r" rounds 1 2 3 4 5 6
python3 benches/metal_summary.py "$r"/rounds-[1-6].tsv > "$r/rounds-summary.tsv"
python3 "$d/compare.py" "$r" rounds 6
```

The [run directory](runs/) has eight numbered raw files each for `busy`, `observed` and `confirm`, plus six each for `first-rounds`, `second-rounds` and `rounds`. The archived `confirm` set uses `observed` slots 1, 3, 4, 5 and 6 unchanged and reruns 2, 7 and 8 through the quiet driver. For a new run the commands above apply the gate to all eight. For analysis alone pass the archived run directory and the relevant prefix to the summary scripts. Each eight-run sweep covers 44 dense, 35 Boolean and 24 basis cases, or 7,416 measurements. Each six-run message sweep covers 12 cases at seed 42, or 648 measurements. Every call passed its value check. [First message sweep](runs/first-rounds-compare.tsv) · [Repeated message sweep](runs/rounds-compare.tsv) · [Dense revision pairs](019-evaluation-fix.md).
