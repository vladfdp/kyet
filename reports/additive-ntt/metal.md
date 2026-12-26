# Additive transforms on the M1 GPU

This experiment compares complete forward additive NTTs on the same Mac as the [CPU kernel study](hardware.md). It stays outside the Rust build. The [Swift host](../../benches/ntt-metal/main.swift), [Metal kernels](../../benches/ntt-metal/transform.metal) and [Arm CPU controls](../../benches/ntt-metal/control.h) were frozen at [67d8aba](https://github.com/vladfdp/kyet/commit/67d8aba) before the timed runs.

## Results

**Keep the CPU as the default.** At 524,288 and 1,048,576 points, the fastest resident GPU schedules beat the in-process paired C control by about 1.20× across three campaigns. No GPU schedule starting from host arrays and returning a host result won all three comparisons at any size. At the three smaller measured sizes every GPU schedule lost to the paired CPU control on median wall time.

The [complete table](metal/summary.tsv) covers 342 combinations of size, kernel and ownership. We ran 25 GPU schedules at 256 points and 34 at each larger size, plus two CPU controls, each in both ownership modes. Each of three shuffled campaigns measured 15 rounds per case after one warm-up check. All 15,390 recorded executions passed full-output comparison, including 14,490 GPU executions and 900 CPU controls. There were 1,026 warm-up checks and 756 separate smoke checks.

The following table selects the GPU schedule with the lowest median wall time for each row. This favors the GPU and does not establish a universal cutoff. Wall and device times in µs are medians of the three run medians. Speedup is the median of three paired CPU-to-GPU wall ratios. It can differ from the ratio of the two aggregate times. A win means a lower GPU wall median within one campaign. No samples were removed. All selected schedules use Karatsuba.

| Points | Mode | GPU schedule | Paired CPU µs | GPU wall µs | Device µs | Speedup | Wins |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 256 | Resident | Radix 2, shuffle | 2.00 | 276.25 | 43.83 | 0.005× | 0/3 |
| 256 | Fresh | Tile 256 only | 2.58 | 299.83 | 32.46 | 0.008× | 0/3 |
| 4,096 | Resident | Radix 4, tile 256 | 20.08 | 272.50 | 84.25 | 0.074× | 0/3 |
| 4,096 | Fresh | Radix 4, shuffle | 19.33 | 295.83 | 93.96 | 0.066× | 0/3 |
| 65,536 | Resident | Radix 4, tile 64 | 533.83 | 921.04 | 676.08 | 0.60× | 0/3 |
| 65,536 | Fresh | Radix 4, global | 548.04 | 1,143.88 | 811.79 | 0.48× | 0/3 |
| 524,288 | Resident | Radix 4, global | 5,173.96 | 4,285.67 | 3,997.00 | 1.20× | 3/3 |
| 524,288 | Fresh | Radix 4, shuffle | 7,159.21 | 6,006.79 | 4,095.46 | 1.15× | 2/3 |
| 1,048,576 | Resident | Radix 4, shuffle | 11,118.92 | 9,299.50 | 8,984.21 | 1.20× | 3/3 |
| 1,048,576 | Fresh | Radix 4, tile 256 | 11,929.42 | 12,575.54 | 9,097.75 | 0.93× | 1/3 |

At 1,048,576 points the straightforward resident radix-two kernel took 27.898 ms with 64-bit shifts, 11.850 ms with nibbles and 9.528 ms with Karatsuba. Halving the Karatsuba dispatch count to ten with global radix four reduced time to 9.342 ms. Using the SIMD tail reduced that to eight dispatches and 9.300 ms. The public four-window alternative with the same tail took 9.463 ms. Arithmetic choice mattered more here than the final scheduling change.

The varying CPU control is consequential. At 524,288 points the fastest fresh schedule took 6.007, 6.270 and 5.829 ms against paired CPU times of 7.159, 7.184 and 5.356 ms. The independent [Rust CPU experiment](hardware.md) measured substantially lower times on that size under different conditions, even for its simple scalar control. These GPU comparisons provide no evidence of beating optimized Rust in a matched run. No automatic GPU routing follows.

Raw observations are available for [ascending](metal/run-1.tsv), [descending](metal/run-2.tsv) and [interleaved](metal/run-3.tsv) sizes. The corresponding [first](metal/run-1.log), [second](metal/run-2.log) and [third](metal/run-3.log) logs show successful full checks and runtime pipeline setup of 12.08, 18.90 and 5.88 ms. Pipeline caches were left to the system.

## Workload

The field is Binary64 with modulus `X^64 + X^4 + X^3 + X + 1`. Each word packs polynomial coefficients in increasing bit order. The GPU sees a pair of 32-bit limbs, low limb first. Direction i is the polynomial word `1 << i`. The timed shift is `0xc243a68a971fe80e`. Input j is the coefficient of the product of normalized subspace polynomials for j's set bits. This basis polynomial has degree j. Output j is evaluation at the shift plus the directions selected by j. The input and result use natural order with no bit reversal.

For `s_i` the monic vanishing polynomial of the span of the first i directions, let `w_i = s_i / s_i(β_i)`. A block of 2h entries at level i, where `h = 2^i`, shares `w_i` evaluated at its coset representative. A breadth-first table stores these twiddles in N−1 words. For the row with k blocks, element `k−1+j` belongs to block j. Every method uses that same table. Twiddle generation and monomial coefficient conversion fall outside this comparison.

## Schedules

Each invocation uses one command buffer and a [serial compute encoder](https://developer.apple.com/documentation/metal/mtldispatchtype/serial). Each dispatch finishes a disjoint set of butterflies, then the next dispatch consumes the resulting table.

* **Global radix two** assigns one thread to a pair. With global index i and half-size h, `j = floor(i/h)` and the pair is at `i+jh` and `i+(j+1)h`. It performs `a ← a + bt`, then `b ← b + a` using the updated a.
* **Global radix four** loads four entries per thread at distance h/2. It applies the parent twiddle to the two cross-half pairs, then the two child twiddles to the consecutive quarter-pairs. The children of node j in the flattened table are `2j+1` and `2j+2`. This preserves the same dependencies as two radix-two levels. A leftover level runs a single radix-two dispatch.
* **Threadgroup tails** use one dispatch for the final 6, 8 or 10 levels. One threadgroup owns 64, 256 or 1,024 entries, with half as many threads. It reads a contiguous block, completes the butterflies in threadgroup memory and writes the block back once. A barrier follows the initial loads and every stage. Dynamic memory per group is 512 B, 2 KiB or 8 KiB.
* **SIMD tails** assign one 32-lane SIMD group per 64-entry block for the final six levels. Each lane holds two words for one butterfly. To halve the stride, each lane swaps one value with the lane whose index differs by the stride bit. The final pair in each lane is adjacent in the output. A device-memory SIMD barrier precedes writes in this new order. This schedule requires a reported width of 32.

These choices follow Apple's guidance on [threadgroup sizing](https://developer.apple.com/documentation/metal/creating-threads-and-threadgroups) and [synchronization on Apple silicon](https://developer.apple.com/documentation/apple-silicon/porting-your-metal-code-to-apple-silicon).

### Carryless multiplication

* **Shift** uses the native 64-bit MSL integer type and one fixed masked step per multiplier bit.
* **Nibble** forms four successive powers-of-X multiples of the first operand. A 16-step Horner loop combines four masked terms at a time and folds the overflow after each four-bit shift.
* **Kara** uses Karatsuba on two 32-bit limbs. Each limb product splits both inputs by residue modulo four. Up to eight summands fit in a four-bit slot, so ordinary integer multiplication and its high half give the coefficient parity after masking. Three limb products have 48 integer low/high pairs before optimization. The high word folds via the modulus twice. This adapts the [earlier field shader](https://github.com/vladfdp/kyet/blob/0924a65/crates/metal/shaders/karatsuba.metal) to NTT butterflies.
* **Public windows** use input-indexed SIMD shuffles only on public test data. During the upper levels each 32-lane group shares a twiddle. Lanes 0–15 form its nibble multiples. Lanes 16–31 form the same multiples scaled by `X^32`. The two-window version processes one nibble of each half per iteration. The four-window version adds a second set of multiples scaled by `X^16`, halving the number of Horner steps again. Both revert to a 64-entry tail, using nibble arithmetic for the two-window version and Karatsuba for the four-window version. These are complete hybrid schedules. They do not isolate the cost of a single lookup.

No constant-time behavior is claimed. The shader does not use a CPU carryless intrinsic or depend on a hidden hardware capability.

## Controls and what is timed

Both CPU controls use one execution thread. One performs ordinary scalar PMULL with two reduction folds. The other processes two independent words in vector registers and requests four-way loop unrolling. Both are C kernels imported into the Swift driver. The paired CPU kernel is the primary comparison. This same-executable experiment does not measure the Rust public API or infer a speedup over another library.

The Mac has an Apple M1, 8 GiB of unified memory and macOS 26.6.2. Swift 6.3.2 used `-O`, with Apple Clang 21 headers. The runtime compiled MSL 3.0. The device reported Apple7 support, SIMD width 32, a 4 GiB maximum buffer and 32 KiB maximum threadgroup memory. The host checks both dynamic memory and the pipeline-specific maximum worker count. There is no CPU affinity, clock or temperature lock.

* **Resident** resets a shared data buffer before timing and keeps the shared twiddle buffer. Timing includes command creation, encoding, submission, synchronous completion and status checks. CPU timing begins after preparing a mutable working copy.
* **Fresh** starts from a host array and prepared host twiddles. GPU timing includes allocating and initializing both shared buffers, command work and copying the complete output back into an owned host array. CPU timing includes making the mutable copy on write. Verification and final destruction occur after timing.
* **Device interval** uses the completed command's [GPU start](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime) and [GPU end](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpuendtime) timestamps. It excludes CPU setup and output materialization. Runtime pipeline compilation, schedule selection, input generation and twiddle construction stay outside every timed trial. Each run log records setup time.

An in-place GPU transform uses `8N` data bytes plus `8(N−1)` twiddle bytes. The harness also keeps the original and expected tables, host twiddles and resident buffers live. A fresh GPU trial can therefore hold five N-word arrays and three (N−1)-word arrays simultaneously, or `64N−24` payload bytes. This excludes the runtime, pipeline state, allocator padding and per-threadgroup storage. Shared memory removes an explicit private upload but still incurs CPU copies. [Shared-storage semantics](https://developer.apple.com/documentation/metal/mtlresourceoptions/storagemodeshared).

Every global dispatch reads and writes N words, for `16N` bytes of logical data traffic before twiddle reads. One dispatch covers one or two levels or an entire tail. For N equal to 524,288, 19 ordinary dispatches represent 152 MiB. Seven radix-four or radix-two dispatches plus a six-level tail represent 64 MiB. Threadgroup traffic, caches, instruction throughput and occupancy affect the elapsed time. These counts do not measure physical bandwidth.

## Correctness

A separate recursive Swift oracle uses a 64-step masked product and explicit polynomial reduction. It visits left and right cosets independently of the GPU index code. A four-point test also evaluates the normalized basis directly. The [smoke log](metal/check.log) covers every log length 1 through 11 at offsets zero and the nonzero timed offset. Larger smoke tables include all one-hot words, zero, all ones and seeded values. Only schedules that fit the input run. Every timed result is compared in full with the oracle after stopping the clock. Pipeline failures, command errors, unavailable timestamps and mismatches abort the run.

## Reproduction

Run from the root of [67d8aba](https://github.com/vladfdp/kyet/commit/67d8aba) on Apple Silicon with GPU access. Swift uses the Metal runtime compiler. The benchmark executable takes a round count, order seed and one or more base-two size exponents. With no arguments it runs only the smoke checks.

```sh
mkdir -p target/ntt-metal
swiftc -O -warnings-as-errors -module-cache-path target/ntt-metal/module-cache \
  -import-objc-header benches/ntt-metal/control.h benches/ntt-metal/main.swift \
  -o target/ntt-metal/bench
d=target/ntt-metal
"$d/bench" 2> "$d/check.log"
"$d/bench" 15 1 8 12 16 19 20 > "$d/run-1.tsv" 2> "$d/run-1.log"
"$d/bench" 15 2 20 19 16 12 8 > "$d/run-2.tsv" 2> "$d/run-2.log"
"$d/bench" 15 3 16 8 19 12 20 > "$d/run-3.tsv" 2> "$d/run-3.log"
```

The [summary script](../../benches/ntt-metal/report.py) checks matching case sets, dispatch counts and sample counts before aggregating. From a checkout containing this report use the following command on the three saved TSV files.

```sh
python3 benches/ntt-metal/report.py target/ntt-metal/run-[123].tsv
```

To check the archived summary without a GPU, run the following command. An empty diff means the summary matches the raw observations.

```sh
python3 benches/ntt-metal/report.py reports/additive-ntt/metal/run-[123].tsv \
  | diff -u reports/additive-ntt/metal/summary.tsv -
```
