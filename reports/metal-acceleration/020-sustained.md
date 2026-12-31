# 020 · Separate short-call latency from sustained throughput

Benchmark revision [2de7f42b4d42f7a6047bed6a2e03b17c6827897c](https://github.com/vladfdp/kyet/commit/2de7f42b4d42f7a6047bed6a2e03b17c6827897c). The process order and background activity in [018](018-confirmation.md) and [019](019-evaluation-fix.md) motivated two additional controls. These change only the example driver and its documentation. The library remains identical to [d57a3b4](https://github.com/vladfdp/kyet/commit/d57a3b427cc5d01a2f3ee39c72a35e8cb2f6ac44). Run settings match the seven-core Apple M1 in [018](018-confirmation.md).

## Interleaving old and new calls

Keep two 16-variable dense Binary64 tables at a shared Quadratic128 point, seed 42. A process creates six independent Metal contexts, one for each GPU treatment, and keeps the ordinary CPU as a seventh control. All calls are synchronous. For each of seven cyclic rotations, run both the rotation and its reverse. Every arm occupies each position twice. Each block contains a preflight, one logged warm-up and eight measured rounds. Validate the returned value and the retained buffer capacity outside each timer. Compare within-block medians. A pair wraps across the round boundary in two blocks per process.

The original trial binds one variable per GPU pass. The new path uses the nine-low-variable split and CPU finish. Drop includes packing and dropping the input. Release includes packing and returning it to its original pool. The new `tables` method implements release internally. Resident times exclude packing on both sides. Wall times include result materialization and the command interval query. The six warm pools together retain 6,852,608 bytes and the two separate resident batches hold another 2 MiB. Per-call payloads omit inactive contexts.

Use the median across 14 blocks for each process, then the median across processes. The ratio column takes the median of within-block ratios at both levels. Counts show how many block pairs favored the new path. Times are µs.

| Control | Candidate | Control µs | Candidate µs | Median speedup | Process range | Blocks won |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Original drop | New drop | 1451.05 | 1180.18 | 1.257× | 1.250–1.267× | 84/84 |
| Original release | New tables | 1167.38 | 890.42 | 1.298× | 1.295–1.310× | 84/84 |
| Original drop | New tables | 1451.05 | 890.42 | 1.654× | 1.574–1.700× | 84/84 |
| Original resident | New resident | 1083.24 | 815.75 | 1.314× | 1.305–1.329× | 84/84 |
| CPU | New tables | 641.05 | 890.42 | 0.736× | 0.550–0.986× | 34/84 |

All six processes favored the new schedule for each GPU comparison. All six favored the CPU over the new table call. The CPU ran substantially slower while interleaved with GPU work than in [the Criterion control](019-evaluation-fix.md). Use the latter to estimate uninterrupted CPU latency. Counting the 84 blocks as independent machines or fixtures would overstate the precision.

For the resident case the command interval fell from 742.875 to 498.797 µs. The median wall time outside that interval fell from 338.099 to 316.016 µs. For new drop versus new tables the command intervals were 503.870 and 499.234 µs while time outside fell from 673.963 to 387.589 µs. Compute wall minus command within each call before taking the same block, process and campaign medians. These medians need not sum to elapsed medians. They support separate benefits from the schedule and buffer reuse. The remainder includes host work, waiting and queueing, so it cannot isolate allocator time.

## Sustained native packed throughput

Use the same 20-variable packed Boolean fixtures as the confirmation study, seed 309. After one preflight, accumulate at least 200 ms of actual timed work **for every treatment**, then measure 15 consecutive complete calls. Record the first warm-up as sample zero. Store the number of warm-up calls and durations in the manifest. Validate all outputs outside the timer. Odd processes run forward, even ones in reverse. These timings describe repeated calls with warm buffers. They exclude context initialization and dense-to-bit conversion. Short runs that follow CPU work can have longer command intervals. No GPU frequency counter was available to attribute that difference to a particular clock state.

Fresh weights are rebuilt every call. The single-thread control uses the faster median of the scalar and panel implementations in each process. The parallel control creates and joins four scoped workers per call. Each borrows a disjoint range, constructs its own weights and returns partial results. The main thread concatenates results in order. This includes thread startup and four sets of weights. A persistent pool sharing one factor could have different performance. Prepared timings use the same prebuilt point on both sides and compare with the single-thread panel loop. All paths return Rust scalars, and the GPU path pays for its input copy and wait.

| Tables × entries | Weights | CPU control | CPU µs | GPU µs | Median speedup | Range | GPU wins | Above 10× |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 × 2²⁰ | fresh | faster single | 23818.87 | 4830.35 | 5.06× | 3.67–10.97× | 6/6 | 1/6 |
| 64 × 2²⁰ | fresh | four workers | 7837.42 | 4830.35 | 2.02× | 0.98–3.56× | 5/6 | 0/6 |
| 64 × 2²⁰ | prepared | panel | 23811.50 | 5429.29 | 4.43× | 3.80–8.94× | 6/6 | 0/6 |
| 128 × 2²⁰ | fresh | faster single | 47712.33 | 8758.00 | 5.45× | 4.55–10.02× | 6/6 | 1/6 |
| 128 × 2²⁰ | fresh | four workers | 16846.60 | 8758.00 | 2.17× | 1.33–3.86× | 6/6 | 0/6 |
| 128 × 2²⁰ | prepared | panel | 47625.69 | 6463.52 | 7.39× | 5.01–11.40× | 6/6 | 1/6 |

Take medians within each process, then across the six processes. Speedups summarize the six within-process ratios. The panel control beat scalar on every fresh comparison. Four workers beat the GPU once at 64 tables. The GPU won the remaining eleven parallel comparisons. At 128 tables with prepared weights, the short-call 11.82× median fell to 7.39× here. Measured calls ranged from 4.049 to 11.162 ms. The pooled median command interval was 4.807 ms, already above the 4.763 ms complete-call target implied by the CPU median. There is substantial variation even with a warm-up. Across independent arms, fresh can look faster than prepared. That difference does not show that constructing a factor saves time.

At 128 tables the panel control uses 16,812,448 bytes, the four-worker control up to 16,913,088 and the GPU 35,686,720. At 64 tables the corresponding counts are 8,422,816, 8,522,432 and 17,859,904. The GPU uses a 16 MiB or 8 MiB Rust source, an equally large pooled copy, a pooled 2 MiB or 1 MiB partial buffer, two 16 KiB weight arrays, the point and the returned vector.

The six interleaved processes and six sustained processes ran from 06:14:35 through 06:18:04 UTC on 26 December 2026. All 12 passed the monitoring rule on their first attempt. They contain 4,704 interleaved calls and 1,080 sustained calls after warm-up. The 72 sustained treatments had 1,544 warm-up calls. Independent recomputation verified order, sample and payload bounds, minimum warm-up and all ratios. The benchmark revision passed formatting, all-target and workspace checks, strict Rustdoc, wasm library compilation, 68 ordinary tests, 44 device tests with validation, both treatment orders in smoke mode, and six Criterion dry runs.

## Reproduce

Use the clean measurement commit and an external copy of the [study scripts](study/), saved as `d`. Each process runs under the common exclusive lock. The launcher retries whole processes based on external activity alone. The manifest contains every attempt, order, load sample and warm-up log. All input sizes are logical payload estimates, excluding worker stacks and allocator, context and driver metadata.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --locked --release -p kyet-metal --example alternatives
for mode in interleave steady
do
    r=target/bench-runs/m1-$mode
    python3 "$d/lock.py" dev target/release/examples/alternatives --"$mode" --test
    python3 "$d/quiet.py" "$r" "$mode" 1 2 3 4 5 6
    python3 benches/metal_summary.py "$r"/"$mode"-[1-6].tsv
    python3 "$d/boundary.py" "$r" "$mode" 6
done
```

[Interleaved process ratios](runs/interleave-compare.tsv) · [Per-block medians](runs/interleave-summary.tsv) · [Interleaved attempts](runs/m1-interleave.json) · [Sustained ratios](runs/steady-compare.tsv) · [Sustained medians](runs/steady-summary.tsv) · [Sustained attempts](runs/m1-steady.json).
