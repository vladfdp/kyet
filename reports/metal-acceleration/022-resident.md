# 022 · Reusing packed input across known points

[Implementation 8fa4901889c65f5edbdb14b421d49c9556c7d51d](https://github.com/vladfdp/kyet/commit/8fa4901889c65f5edbdb14b421d49c9556c7d51d). The [time breakdown](021-row-sharing.md) identified both a command cost and a substantial cost outside the command. Here all GPU arms run the same two-lane shader. We vary how many times the host copies the input and waits for results.

Apple's archived [Metal command-buffer guide](https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/MTLBestPracticesGuide/CommandBuffers.html) describes the tradeoff between submission frequency and keeping a GPU busy. We adapt that idea to compute by grouping independent point evaluations. We read [GPU start and end times](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime?language=objc) after completion. These intervals include device execution and do not resolve individual dispatches within the command.

## API and algorithm

`pack_bits` copies whole tables into an owned `PackedTables`. It validates the word count, 10–26 variables and device allocation size. The creating context may call `evaluate_bits_resident` repeatedly or give `evaluate_bits_many` several factors split after ten variables. The latter validates the entire nonempty list before dispatch. It records a separate encoder and partial buffer per point in a single command. After one wait the CPU finishes each high-weight contraction in point order and table order. Inputs remain intact. Returning the input with `release_bits` makes its allocation eligible for reuse.

The equality factorization for each point is unchanged. For table entry i + 1024j, the weight is the product of low weight i and high weight j. The low weight contributes exactly when the packed bit is one. Adjacent lanes split the row's words by parity and XOR their masked contributions. All memory indices depend on shape. Different points read the same input but write disjoint rows of partial sums. All pointers and weights stay live through the wait. This method requires all points in advance. It cannot combine dependent transcript challenges.

For P packed bytes, B tables and m points, a serial pass needs P/8 bytes of partials at a time. The single-command collection of outputs requires mP/8 simultaneous bytes. There are still m reads of the input and m partial buffers written, then read on the CPU. Per evaluation point, one factor costs `16 × (1024 + 2^(n−10))` bytes, and the result holds 16 bytes per table. Here P is 16 MiB, B is 128, n is 20 and m is four. Each input read covers 16 MiB. The four GPU passes logically read 64 MiB from shared storage and write 8 MiB of partials. Reuse saves CPU copies. Cache hits, physical traffic and overlapping execution were not measured.

## Controlled comparison

Seed 309 supplies the original 128 tables followed by four distinct points. All rows return 512 Quadratic128 scalars as four ordered vectors. Each call checks every returned value after stopping the timer. The CPU uses four-row panels. Four workers create one scoped thread per point and join in point order. The CPU source stays alive even for resident arms. Unrelated oracles, worker stacks, control descriptors, Metal runtime allocations and metadata are excluded from the logical byte bounds.

| Treatment | Factor builds per call | 16 MiB input copies | Waits | Partial buffers | Active bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| CPU panels | 4 sequential | 0 | 0 | 0 | 16,819,552 |
| CPU workers | 4 simultaneous | 0 | 0 | 0 | 16,918,144 |
| Copy each | 4 sequential | 4 | 4 | 1 | 35,693,824 |
| Copy once | 4 held together | 1 | 1 | 4 | 42,083,584 |
| Resident separate | 4 held together | 0 | 4 | 1 | 35,792,128 |
| Resident together | 4 held together | 0 | 1 | 4 | 42,083,584 |
| CPU prepared | 0 | 0 | 0 | 0 | 16,917,856 |
| Resident prepared | 0 | 0 | 1 | 4 | 42,083,584 |

Four one-command partial buffers fill the context pool. Returning the packed copy then evicts one partial. The copy-once arm retains 22 MiB and allocates another 2 MiB on the next call. Copy-each retains 18 MiB. Resident separate retains 2 MiB in the pool and resident together retains 8 MiB, each alongside the live 16 MiB resident input. The harness asserts these capacities. Copy-once versus resident includes that allocation effect. The separate versus together resident comparison isolates command grouping at equal factor lifetimes, with more scratch used by the single wait.

Run eight orders from an even Williams square. Each treatment occupies each position once and every ordered pair is adjacent once. Preflight, warm up for at least 200 ms of accumulated work and time 15 more checked calls per treatment. Four-command intervals sum the four distinct GPU intervals. A single interval spans the entire command in the other GPU cases. Use medians of the eight unfiltered process medians and take ratios within processes. All times below are for all four points, in ms.

## Background-load control

The first two processes passed the original compiler and neighbor checks, but total process CPU minus the benchmark's own use had medians near 210% and 189% of one core. This prompted a second, complete series with an additional acceptance rule fixed before that series began. The first series remains intact. Both series use the same executable, workload and order. The comparison between series is observational. Their slots were scheduled under the same exclusive lock and could alternate.

The original launcher requires two preflight readings under 200% total CPU, about one second apart. Both launchers veto a process if a sampled neighboring benchmark appears or monitored compilers exceed 10% of one core in aggregate. The second requires both starts under 100% total CPU and a median below 100% for total minus benchmark CPU during the process. It retries the whole process with the same rotation on failure. The rule does not look at the elapsed times. Neither control guarantees an idle system or fixed clocks. The second series is the stricter check. Keep its process ratios separate from the first series.

**Original series.** Copy-once versus serial CPU panels reached 12.83× (12.35–14.59×, 8/8 above 10×), versus four workers 4.83×. Resident together reached 13.87×, and resident prepared reached 13.13× against its prepared control. Separate resident calls reached 9.983×. Repacking each time reached 5.02×. The complete series took 609 warm-up calls and 960 measured calls. Copy-once beat copy-each in all eight orders by a median ratio of 2.467×. Resident together beat resident separate in five of eight. Reducing the number of copies and waits together had the clearer effect.

## Lower-load repeat

| Control | Candidate | Control ms | Candidate ms | Command ms | Median ratio | Range | GPU wins | Above 10× |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| CPU panels | Copy each | 190.651 | 38.113 | 25.684 | 5.00× | 4.69–5.78× | 8/8 | 0/8 |
| CPU panels | Copy once | 190.651 | 15.008 | 10.329 | 12.71× | 12.17–14.61× | 8/8 | 8/8 |
| CPU panels | Resident separate | 190.651 | 24.326 | 18.412 | 7.84× | 5.20–14.49× | 8/8 | 3/8 |
| CPU panels | Resident together | 190.651 | 14.494 | 10.320 | 13.15× | 12.48–14.15× | 8/8 | 8/8 |
| CPU workers | Copy each | 72.924 | 38.113 | 25.684 | 1.89× | 1.80–2.20× | 8/8 | 0/8 |
| CPU workers | Copy once | 72.924 | 15.008 | 10.329 | 4.93× | 4.46–5.58× | 8/8 | 0/8 |
| CPU workers | Resident separate | 72.924 | 24.326 | 18.412 | 3.07× | 2.01–5.54× | 8/8 | 0/8 |
| CPU workers | Resident together | 72.924 | 14.494 | 10.320 | 4.93× | 4.49–5.49× | 8/8 | 0/8 |
| CPU prepared | Resident prepared | 190.661 | 14.090 | 10.288 | 13.53× | 13.03–16.15× | 8/8 | 8/8 |

**One upload and one wait cleared 10× on the single-thread comparison in every order of both series.** In the lower-load series, returning 512 values took 15.008 ms including staging and fresh factor preparation. The panel CPU took 190.651 ms. Four workers took 72.924 ms. Median paired speedups were 12.71× and 4.93× respectively.

The new copy-once call beat four independent uploads by 2.650×, winning in all eight processes. Keeping an already resident input and holding all four factors on both sides, grouping commands won six of eight at a median 1.622×. The summed command interval for four independent uploads was 25.684 ms, against 10.329 ms for the grouped call. The number of waits, opportunities for CPU work between GPU passes, packing and scratch allocation differ. A shorter command interval accounts for much of the gain. This is measured device behavior, with no frequency or scheduling trace to prove why the grouped commands ran faster.

The original series ran 06:32:26–06:38:15 UTC and the second 06:36:30–06:41:43 UTC on 26 December 2026. Individual processes never overlapped. All 16 attempts passed their respective gates on the first attempt. In the second series median external activity ranged from 4.7% to 18.6% of one core. The maximum individual reading was 130.4%. Its 64 treatments performed 591 warm-up calls and 960 measured calls. Both series passed every value check. We observed the same executable SHA-256 digest before and after the lower-load repeat, `a91411a8e2f639873a620e603292426ec3fda1b8ae65feba020e062631a38906`.

**Sensitivity.** Copy-once beat the 10× budget against the corresponding single-thread process median in 120/120 original calls and 119/120 lower-load calls. [Process 3, sample 4](runs/isolated-3.tsv) took 21.476 ms including a 13.133 ms GPU interval, or 8.89× against its own CPU median. The sensitivity table keeps this observation, including in the slowest-call column. The ratio of fastest CPU to slowest copy-once time was 8.86× in the repeat. For the resident one-wait path the same check gave 10.86× with fresh factors and 11.17× with prepared ones.

Use this result when a producer already stores bits and four points are known together. No dense conversion, context compilation or proof transcript was timed. The periods between commands, shape and call structure matter. A single prepared point with the same input reached only [5.28× in the balanced study](021-row-sharing.md). The repeated four-point result does not transfer to one point, dependent rounds, arbitrary Binary64 entries, or a claim about all CPU implementations.

## Reproduce

Use the seven-core Apple M1 with 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0 and default Cargo release profile. Run on a clean implementation revision with an external copy of the report [scripts](study/) in `d` and an unused destination.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --locked --release -p kyet-metal --example alternatives
python3 "$d/lock.py" dev target/release/examples/alternatives --resident --test
r=target/bench-runs/m1-resident
python3 "$d/quiet.py" "$r" resident 1 2 3 4 5 6 7 8
python3 benches/metal_summary.py "$r"/resident-[1-8].tsv
r=target/bench-runs/m1-isolated
python3 "$d/quiet.py" "$r" isolated 1 2 3 4 5 6 7 8
python3 benches/metal_summary.py "$r"/isolated-[1-8].tsv
```

[All attempts and per-process warm-ups](runs/m1-resident.json) · [Paired process results](runs/resident-compare.tsv) · [Pooled summary](runs/resident-summary.tsv). Check the exported data at the report revision with `python3 reports/metal-acceleration/study/resident_report.py reports/metal-acceleration/runs`. Append `--isolated` to verify the [second manifest](runs/m1-isolated.json), [paired ratios](runs/isolated-compare.tsv) and [summary](runs/isolated-summary.tsv).

The [unfiltered sensitivity check](runs/extremes.tsv) can be regenerated with `python3 reports/metal-acceleration/study/extremes.py reports/metal-acceleration/runs`.

The tests compare dense CPU folds on varying points, a sparse 26-variable indicator, shape and owner failures, rejected late factors, reused allocations, point-order permutations and one, three and five simultaneous partial buffers. [Workspace formatting, checks](runs/mt23-checks.txt), all targets, strict docs, wasm32 library compilation, 68 ordinary tests, 52 validated Metal tests, both resident smoke orders and six Criterion dry runs passed.
