# Million-point binary additive NTTs on Apple M1

**The fivefold target was missed in both fields.** The fastest measured eight-worker forward times on [3117957](https://github.com/vladfdp/kyet/commit/31179577c9d94d6c625e93eff3fc8c10b25b4ac7) were 1.170 ms for Binary64 and 2.761 ms for Binary128. Taking the fastest eligible peers from all the archived runs gives **1.395× and 1.313×**. Fivefold gains would require 0.326 ms and 0.725 ms respectively. The earlier [fivefold Tower64 result](production.md) concerns 512 points and a different representation.

## Strongest measured controls

The first table takes the lowest **median** on each side independently. It includes the earlier [first](comparison.md) and [second](challenge.md) rounds for eligible peers, the [worker and compiler sweep](million-peers.md), the eight-worker replay, the inlining trials and the final public retest. Only the shipping revision enters the local column. A candidate from another revision, an experimental kernel, a different ordered basis or a tower representation cannot win that column. The comparison separates serial and parallel execution. Both sides' lowest parallel medians were at eight workers.

| Workload | Field | Fastest peer | Peer ms | kyet ms | Speedup | 5× target ms |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Forward, eight workers | Binary64 | Plonky3 coset | 1.632 | 1.170 | 1.395× | 0.326 |
| Inverse, eight workers | Binary64 | Plonky3 LCH | 1.613 | 1.152 | 1.400× | 0.323 |
| Forward, eight workers | Binary128 | Binius64 | 3.626 | 2.761 | 1.313× | 0.725 |
| Inverse, eight workers | Binary128 | Plonky3 LCH | 3.980 | 2.228 | 1.786× | 0.796 |
| Forward, serial | Binary64 | Plonky3 LCH | 6.346 | 4.336 | 1.464× | 1.269 |
| Inverse, serial | Binary64 | Plonky3 LCH | 6.385 | 4.172 | 1.530× | 1.277 |
| Forward, serial | Binary128 | Binius64 | 11.204 | 8.724 | 1.284× | 2.241 |
| Inverse, serial | Binary128 | Binius64 reference | 14.894 | 8.963 | 1.662× | 2.979 |

These are unpaired ratios. The best median on one side can come from a different profile or measurement window. The [full table](million-strongest.tsv) identifies the files, observation counts, runner names, builds and worker counts. Recreate it with [million-strongest.py](million-strongest.py). In that table `bf08864` identifies the broad sweep, `unseen` the fresh-input replay of those binaries, `3117957` the public retest and `all` the historical peer comparison above. The retest used one and eight workers in all profiles, plus a two- through seven-worker Binary64 check on the affected fat-LTO build. The prior sweep tested every worker count from two through eight across both fields and all four profiles.

### Paired results on the shipping revision

We also hold the compiler settings and worker count fixed. Each row uses the build that produced the fastest peer median for this workload **in the new retest**. The kyet side is the prepared plan in that same executable. The last column is the median of same-input ratios, with the two orderings weighted equally. These figures can differ from the table above.

| Workload | Field | Build | Fastest peer | Peer ms | kyet ms | Paired speedup |
| --- | --- | --- | --- | ---: | ---: | ---: |
| Forward, eight workers | Binary64 | fat1 | Plonky3 coset | 1.634 | 1.202 | 1.372× |
| Inverse, eight workers | Binary64 | fat1 | Plonky3 LCH | 1.782 | 1.265 | 1.522× |
| Forward, eight workers | Binary128 | thin1 | Binius64 | 3.626 | 2.761 | 1.358× |
| Inverse, eight workers | Binary128 | thin1 | Plonky3 LCH | 3.980 | 2.228 | 1.806× |
| Forward, serial | Binary64 | thin | Plonky3 LCH | 6.593 | 4.483 | 1.466× |
| Inverse, serial | Binary64 | thin | Plonky3 LCH | 6.395 | 4.172 | 1.534× |
| Forward, serial | Binary128 | fat1 | Binius64 | 12.225 | 8.724 | 1.424× |
| Inverse, serial | Binary128 | fat1 | Binius64 reference | 16.040 | 8.973 | 1.790× |

The fastest serial Binary128 forward and inverse medians rose from 8.562 and 8.599 ms in the broad bf08864 suite to 8.724 and 8.963 ms in this retest. The corresponding fastest peer times also rose. These cross-run movements conflict with interpreting the isolated shortcut gains as a guaranteed improvement in every binary. They are separate observations on an unpinned machine.

The [serial](million-public/serial-best.tsv) and [eight-worker](million-public/parallel-best.tsv) summaries include every build and the unprepared controls. Each runner had two warm-ups. We took eight serial and twelve parallel timed inputs in two opposite orders, respectively 16 and 24 observations per runner. [Binary64 fat-LTO checks](million-public/fat-best.tsv) use eight inputs per order. The [final suite](million-public) includes 9,504 timed calls, all checked word by word.

The harness fixes [Plonky3 0d803737](https://github.com/Plonky3/Plonky3/tree/0d803737b681774186cd283b1fd2d8e493655c82) and [Binius64 caaaf342](https://github.com/binius-zk/binius64/tree/caaaf3428591e5dffb49e71535fd511b89d848ce). We used Rust 1.100.1, Cargo release with thin or fat LTO and either default or single codegen units. A suffix 1 means one codegen unit. The [target screen](challenge.md#compiler-and-threshold-screen) previously found byte-identical native and default builds. Plonky3 includes both LCH forward schedulers and a prepared explicit-basis plan. Binius64 includes one-, two- and four-lane packing, multiple split points, task counts, and three twiddle layouts. Its pinned optimized inverse is unimplemented. Its serial reference inverse was competitive, so we kept it. There is no matching upstream Binius64 Binary64 type. See the [control definitions and source links](million-peers.md#what-is-timed).

### Original matrix and fresh inputs

[bf08864](https://github.com/vladfdp/kyet/commit/bf08864) was the first revision tested with the shared Cantor row and prepared Binary128 columns. The [screen and finalist study](million-peers.md) recorded 62,752 timed observations. The prepared methods won 119 of 128 matched finalist comparisons. The nine losses all occurred on parallel Binary64 with fat LTO and the default number of codegen units.

To test the selected roster on new vectors, we replayed **all four eight-worker executables**, checking their hashes against the original builds. Each process measured 24 rounds in each order. The [first half](million-repeat/seen-minima.tsv) reused the first twelve vectors per direction. The [second half](million-repeat/unseen-minima.tsv) used twelve further vectors per direction. All 9,600 calls were checked. The second half always follows the first within each process, so time drift and changes in input cannot be separated. The fresh-input speedups across best builds were 1.318× and 1.397× forward, 1.330× and 1.741× inverse for Binary64 and Binary128 respectively. Binary64 with default-unit fat LTO lost again on eight-worker forward at 0.880× paired.

### Last changes to the kernel

At 2²⁰ points each of the ten pairs of levels operates on 262,144 scalar quartets. The first block in each row with quarter length greater than 16 has zero parent and left factors on this domain. These blocks account for 349,504 of 2,621,440 quartets. They need just one multiply by the right-child increment. The [updated kernel](../../crates/field/src/arithmetic/radix4/pmull.rs) performs that multiply using the same two-lane Binary64 or transposed Binary128 operations as the other blocks. It leaves the first quarter untouched. The [derivation](algorithm.md#reusing-factors) shows why the same kernel works in both directions.

The [six-way zero-factor experiment](million-kernels/zero/speed.tsv) added 1,728 timed calls. Here `base` was bf08864, `f`, `fz`, `fza` and `fzas` processed one, two, four or eight vectors per iteration and `za` disabled the zero shortcut. The single-vector loop reached 1.079× and 1.073× for serial forward calls in Binary64 and Binary128, 1.093× and 1.083× for serial inverses. The corresponding eight-worker forward gains were 1.041× and 1.031×. Extra unrolling had no consistent advantage. Disabling the shortcut gave 0.993× and 0.989× for serial forwards. The shipping version factors out the arithmetic common to both widths and relies on the existing odd-column scalar dispatch.

The [previous disassembly](million-peers.md) showed an extra closure call per short block under fat LTO. We also found an out-of-line array map copying four result vectors through stack storage. The new Binary64 code writes each result explicitly. A [separate sweep](million-inline/inline-best.tsv) isolates compiler choices at bf08864 before the vector shortcut. [Thirteen builds](million-inline/variant.py) cover the original control, explicit output and input handling with and without separate fixed-size short loops, and eight inlining choices on the packed function, block loop, stripe, short loop, zero shortcut and quartet. The sweep measured 8,424 full applications at two, four and eight workers. Absolute times between different binaries are unpaired.

At two workers the control took 5.113 ms forward, while the explicit-output version took 2.593 ms. At eight workers the corresponding figures were 2.041 and 1.247 ms. All eight pure inlining variants lost to their strongest peer on eight-worker forward calls. In contrast, all four explicit-output variants won. Adding dedicated fixed short loops reached 1.210 ms in the best experimental build. Explicit input and output handling without those extra loops took 1.248 ms. The shipping implementation uses explicit reads and writes to avoid the array temporary and keeps the shared short-loop code. The [new disassembly](million-public/short-loops.tsv) still shows a call in the short loop under default-unit fat LTO. The standalone array unpack copy is gone. This distinguishes the two effects.

The public retest won all 16 eight-worker comparisons across builds. In the fat-LTO default-unit build, forward Binary64 measured 1.201 ms against Plonky3’s 1.843 ms (1.525× paired). The matched values before the change were 2.172 and 1.977 ms. Across the two- through seven-worker checks in that profile, the prepared Binary64 path beat the fastest peer in 12 of 12 cases. Its lowest paired ratio was 1.628×. The strongest Binary128 forward control in the new retest used Binius64 with four packed lanes, prefix reuse, a 4,096-word base case and 64 task shares.

### Shipping revision versus the previous PR revision

The [last paired run](million-revisions/vector/summary.tsv) compares 29bd5db with 3117957 using the independent Rust 1.92.0 driver described below, with eight rounds per order. The results are separate from the peer competition. There were 640 pairs including shifted and inverse controls. The following forward rows use the unshifted Cantor prefix at 2²⁰ points. The one-shot rows include domain and plan setup, the transform and destruction.

| Workload | Field | 29bd5db | 3117957 | Paired speedup |
| --- | --- | ---: | ---: | ---: |
| Prepare and drop | Binary64 | 506.75 µs | 3.00 µs | 167.985× |
| Warm serial | Binary64 | 4.585 ms | 4.422 ms | 1.040× |
| One-shot serial | Binary64 | 5.099 ms | 4.420 ms | 1.154× |
| Four workers | Binary64 | 1.672 ms | 1.371 ms | 1.228× |
| Eight workers | Binary64 | 1.484 ms | 1.288 ms | 1.150× |
| Prepare and drop | Binary128 | 918.73 µs | 4.60 µs | 196.061× |
| Warm serial | Binary128 | 9.883 ms | 8.322 ms | 1.191× |
| One-shot serial | Binary128 | 10.708 ms | 8.246 ms | 1.299× |
| Four workers | Binary128 | 3.727 ms | 2.792 ms | 1.349× |
| Eight workers | Binary128 | 3.116 ms | 2.338 ms | 1.336× |

### Distance from fivefold

A source-level estimate helps put these times in context. The new Binary64 loop uses seven carryless products per ordinary scalar quartet and two per shortcut. Binary128 uses nineteen and five, plus up to three column preparations per contiguous group. At this size the serial schedule has 1,796 such groups. The total nominal counts are 16,602,560 and 44,919,692. At the [previously measured independent PMULL issue interval](hardware.md#throughput-model) of 0.07955 ns, issuing those multiplies alone would take 1.321 ms and 3.573 ms on one performance core. The fastest measured peers imply single-thread targets of 1.269 ms and 2.241 ms. The estimate ignores compiler changes, all other instructions, dependency stalls and data traffic. It applies only to this decomposition and issue rate. It does not bound multicore execution or other algorithms.

## What the timer measures

One dense vector of 1,048,576 arbitrary normalized novel-basis coefficients goes to 1,048,576 evaluations, or an arbitrary evaluation vector goes back to coefficients. The input has one column. The domain is the unshifted first 20 directions of the Plonky3 Cantor chain, in the same order everywhere. Entry j is evaluated at the sum of the directions indexed by the set bits of j. Binary64 and Binary128 use the polynomial basis and bit order [specified by kyet](../../AGENTS.md#binary-fields-and-representations). There is no truncation, padding, subfield restriction on the data or final permutation.

All libraries start with their own native input buffers. Copying, Binius64 packing, matrix construction, input generation, plan construction, pool startup and result checking are outside the peer timer. Work performed inside a library call, including any internal allocation, is timed. The [harness](../../benches/ntt-compare/src/bin/million.rs) checks every output in order against ordinary kyet, including warm-ups. Upstream implementations and the [reference tests](../../crates/polynomial/tests/additive.rs) provide checks beyond round trips. These measurements do not include monomial conversion, disk I/O or a proof protocol. The one-shot library measurements below include setup.

All results are from an 8 GiB MacBook Air with an Apple M1 and macOS 26.6.2. The CPU has four performance and four efficiency cores. Worker counts describe Rayon pools. Core selection and clock speeds were uncontrolled. The agents worked concurrently on implementations and used separate timing windows. The spread between runs matters. The best median after a large sweep is likely optimistic. The exact setting and all trials matter more than a small difference between unrelated runs.

## Using the plan

Enable the `parallel` feature of `kyet-polynomial` for the Rayon methods. With one worker or fewer than 16,384 points they take the serial path. Replace `Binary64` with `Binary128` to use the other field.

```rust
use kyet_field::{Binary64 as F, Field};
use kyet_polynomial::AdditiveNtt;

let domain = AdditiveNtt::<F>::cantor(20, F::ZERO).unwrap();
let plan = domain.prepare_radix4();
let mut data = vec![F::ONE; domain.size()];
plan.forward_parallel(&mut data).unwrap();
plan.inverse_parallel(&mut data).unwrap();
assert!(data.iter().all(|&x| x == F::ONE));
```

The serial `forward`, `inverse` and interleaved batch methods work with `no_std` and `alloc`. The ordinary domain methods remain available. All of these paths are variable-time. The domain and all factors are public.

## What changed

### Factor tables

The old prepared plan stored a pair of factors for each four-way block at each pair of levels. For a row with b bits in the block index, split it at s = min(b, max(8, ⌈b/2⌉)). The parent and left factors together form an affine function T of the index bits. Write j = h·2ˢ + r. The low table stores T(r) + T(0) and the high table stores T(h·2ˢ) + T(0). Both are linear in their own disjoint bits. XOR the two entries with the stage origin T(0) to get T(j). The right child differs from the left by a fixed stage increment. This saves table space without changing the linear operator.

For general independent directions, keep one such split per row. For a Cantor chain, the recurrence βᵢ₊₁² + βᵢ₊₁ = βᵢ makes each shorter row a prefix of the longest row once the origin has been removed. Reuse its low and high tables for every level pair and add the stage offsets at use time, including on shifted domains. Both preparation and retained factor storage now grow as O(√n). At 2²⁰ points the longest index has 18 bits, split 9 + 9. On M1 the Binary128 low table also stores the X⁶⁴ multiples as two transposed columns. This map is linear. Applying the high part to both columns recovers the same multiplication as preparing every complete factor.

| Factor storage at 2²⁰ | Binary64 | Binary128 on M1 |
| --- | ---: | ---: |
| Previous expanded rows, 349,525 pairs | 5,592,400 B | 11,184,800 B |
| Initial split, one table per row, scalar factors | 43,664 B | 87,328 B |
| Final general basis, 1,877 low and 852 high pairs | 43,664 B | 147,392 B |
| Final Cantor prefix, 512 low and 512 high pairs | **16,384 B** | **49,152 B** |

The Cantor payload shrank by factors of 341 and 228. Add the borrowed domain, vector headers, capacities, alignment, allocator overhead, the caller's in-place 8 or 16 MiB buffer and, when parallel, the pool and task stacks. Calls use constant field scratch per worker. They allocate no second transform buffer. See the [storage derivation](algorithm.md#reusing-factors), [plan](../../crates/polynomial/src/additive/binary.rs), [field contract](../../crates/field/src/arithmetic/radix4.rs) and [Apple implementation](../../crates/field/src/arithmetic/radix4/pmull.rs).

### Arithmetic and parallelism

The two-level factorization [shares three reductions across four butterflies](split.md) by adding carryless products before reduction. In Binary64 the low words are interleaved before applying a three-input XOR. In Binary128 the first low column absorbs the addend. EOR3 can combine both limb products and the accumulator. This works in either direction by linearity of reduction. Fixed short quarter lengths expose the innermost loops to the optimizer. The scalar implementation supplies the same field operations when the target features are absent.

The [row and column decomposition in Samanta, Badakhshan and Gong, Algorithm 5 and Theorem 4](https://arxiv.org/pdf/2608.20855#page=22) motivates separating independent ranges while preserving the number of novel-basis butterflies. Here the broad layers operate directly on four disjoint slices of the caller's vector. There is no transpose. On eight workers, three broad layer pairs with 512-element stripes leave 64 independent contiguous transforms of 16,384 elements each. The workers finish those locally, tiling the last 12 levels in groups of 4,096 words. Inversion reverses the order. The absolute block number selects the factors, even inside a tile. An odd number of levels adds one separate top pass.

At 2²⁰ this schedule makes ten logical reads and writes of the buffer, or 160 MiB in Binary64 and 320 MiB in Binary128 counting both directions of data transfer for one call. Most lower passes revisit the same tile. These counts include cache hits and exclude factors, writes due to spills and runtime costs. They do not measure DRAM traffic. The published paper's timings are outside this comparison.

## Direct comparison before vectorizing the zero case

The [revision harness](million-revisions/check.rs) links [29bd5db](https://github.com/vladfdp/kyet/commit/29bd5db) and [bf08864](https://github.com/vladfdp/kyet/commit/bf08864) in one program, compiled with Rust 1.92.0, `rustc -O`, default target features and the same Rayon dependency. Each row has 32 pairs from two passes for 2²⁰. Order alternates and is mirrored on the second pass. Times are medians. Speedup is the median of paired old/new ratios, which can differ from the ratio of medians. For setup the sample is a preparation and drop on an existing domain. One-shot includes domain creation, preparation, one transform and both drops. Input allocation, copying and full-result comparisons are excluded.

The serial control is the previous prepared implementation. The previous parallel API ran on the ordinary domain. The new parallel column uses the prepared methods. The ordinary method remains available and is also timed in the external suite. All rows here use the unshifted Cantor prefix.

| Workload | Field and size | Before | After | Speedup |
| --- | --- | ---: | ---: | ---: |
| Prepare and drop | Binary64 2²⁰ | 503.79 µs | 3.71 µs | 134.07× |
| Warm forward, one worker | Binary64 2²⁰ | 4.517 ms | 4.552 ms | 0.993× |
| One-shot forward, one worker | Binary64 2²⁰ | 5.026 ms | 4.554 ms | 1.103× |
| Warm inverse, one worker | Binary64 2²⁰ | 4.632 ms | 4.501 ms | 1.026× |
| One-shot inverse, one worker | Binary64 2²⁰ | 5.149 ms | 4.493 ms | 1.143× |
| Warm forward, four workers | Binary64 2²⁰ | 1.636 ms | 1.395 ms | 1.176× |
| Warm inverse, four workers | Binary64 2²⁰ | 1.533 ms | 1.413 ms | 1.084× |
| Warm forward, eight workers | Binary64 2²⁰ | 1.446 ms | 1.249 ms | 1.147× |
| Warm inverse, eight workers | Binary64 2²⁰ | 1.496 ms | 1.288 ms | 1.186× |
| Prepare and drop | Binary128 2²⁰ | 918.25 µs | 4.73 µs | 190.34× |
| Warm forward, one worker | Binary128 2²⁰ | 9.794 ms | 8.813 ms | 1.109× |
| One-shot forward, one worker | Binary128 2²⁰ | 10.904 ms | 8.811 ms | 1.213× |
| Warm inverse, one worker | Binary128 2²⁰ | 9.398 ms | 8.765 ms | 1.072× |
| One-shot inverse, one worker | Binary128 2²⁰ | 10.279 ms | 8.730 ms | 1.172× |
| Warm forward, four workers | Binary128 2²⁰ | 3.793 ms | 2.896 ms | 1.316× |
| Warm inverse, four workers | Binary128 2²⁰ | 3.406 ms | 2.722 ms | 1.260× |
| Warm forward, eight workers | Binary128 2²⁰ | 3.095 ms | 2.394 ms | 1.289× |
| Warm inverse, eight workers | Binary128 2²⁰ | 2.885 ms | 2.304 ms | 1.253× |
| Warm forward, eight workers | Binary64 2¹⁵ | 79.35 µs | 96.02 µs | 0.803× |
| Warm forward, eight workers | Binary128 2¹⁵ | 132.85 µs | 166.73 µs | 0.798× |

**Regressions.** The 0.7% loss for repeated serial Binary64 evaluation recurred in the second size sweep. With shifted polynomial-bit directions at 2²⁰ the loss was 1.1%, while forward setup fell from 501 to 8.73 µs. At 2¹⁵ the eight-worker forward path lost in both fields over 20 pairs. The extra scheduling work can dominate small calls. This is one reason the API remains opt-in.

The [main](million-revisions/final/main/summary.tsv), [2¹⁹–2²¹](million-revisions/final/wide/summary.tsv) and [smaller sizes](million-revisions/final/near/summary.tsv) captures include both directions, shifted bit-basis controls, quartiles and separate order medians. There are 4,640 final pairs and 3,200 [intermediate pairs](million-revisions/compact) for a71ba3c. The raw rows reside alongside each summary. The setup gains are internal measurements. They cannot establish a full-transform speedup against a peer.

## Experiment log

### Splitting the work

The [scheduler](million-schedule/schedule.rs) used the expanded rows at [b788e5a](https://github.com/vladfdp/kyet/commit/b788e5a) and the same field operations throughout. A small 2¹⁴ smoke test ran before the million-point sweeps. The [full archive](million-schedule/observations.tsv) has 8,436 measured applications in 864 cases including repeats. The [summary](million-schedule/summary.tsv) records base-two exponents for outer levels, stripe length and tile size. The following forward medians come from the initial eight-worker sweep. The selected minimum for each method uses its own best parameters. The paired speedup uses the native call on the same input in that sweep.

| Traversal | Binary64 ms | Paired speedup | Binary128 ms | Paired speedup |
| --- | ---: | ---: | ---: | ---: |
| Native ordinary parallel call | 1.815 | 1.000× | 4.189 | 1.000× |
| Flat, synchronize at every pair | 1.496 | 1.130× | 3.493 | 1.185× |
| Gather, pack a stripe into temporary storage | 1.487 | 1.111× | 3.683 | 1.137× |
| Stripe, recursively split slices and fuse broad stages | 1.398 | 1.171× | 3.315 | 1.269× |
| Barrier, synchronize only the broad pairs | 1.350 | 1.186× | 3.172 | 1.319× |

Gather used one temporary vector of up to 32,768 field elements per active leaf in the recorded runs plus the slice references. It reads and copies each stripe in and out in addition to the arithmetic. Stripe avoided copying at the cost of handling arrays of mutable slices and several streams. Barrier used disjoint contiguous slices with no per-task field buffer. The initial winners used four outer levels in Binary64 and six in Binary128, a 512-element grain and a 4,096-element tile. A separate tuning pass favored six levels in both fields and grains of 512 and 1,024 respectively, at 1.544 and 3.143 ms. We chose the common 512 grain with six outer levels at eight workers. The timing drift between sweeps is larger than many grain effects.

### Alternative arithmetic and representations

- The [direct PMULL study](million-pmull.md) tested 624 configurations. It covers two- and multi-level blocking, folded, Montgomery and pretransposed products, register layouts, early or delayed reductions, tile sizes and specialized short rows. The 4,992 screen pairs, 1,344 confirmation pairs and 1,800 hybrid pairs include slower choices. The best confirmed serial forward times were 4.164 ms in Binary64 and 8.141 ms in Binary128. Expanding one 2¹⁸-entry Cantor row cost 4 or 16 MiB in those variants and preparation was slower. Hybrid multicore gains did not justify those tables in the public plan.
- The [split-factor, redundant-limb and quadratic-coordinate study](million-subfield.md) verified 22,632 timings. Keeping two limbs live through 12 lower Binary64 levels reached 4.505 ms. The two Binary64 subtransforms for Binary128 lost with the coordinate maps included. Pretransposing both halves of a Binary128 table with an 8 + 10 split reached 7.946 ms. A 9 + 9 split reached 7.954 ms with 65,568 payload bytes. The shipping M1 plan pretransposes the frequently used low half and keeps the less frequently used high contribution in raw coordinates.
- These are experimental kernel times against their contemporary controls. They use different binaries and timing windows from the head-to-head peer comparisons. No experimental result enters the public speedup.

### Short loops, XOR accumulation and factor packing

The [first six-way test](million-kernels/speed.tsv) built all choices from [2063da5](https://github.com/vladfdp/kyet/commit/2063da5) and linked them in one executable. The [generator](million-kernels/patch.py) labels the unchanged source `base`. The letter `f` specializes quarter lengths 4 and 16 for Binary64 and 1, 4 and 16 for Binary128, skipping a zero-factor branch in short rows. The letter `z` zips low Binary64 words before EOR3. The letter `a` incorporates the low addend in the Binary128 product columns. The suffix `s` restricts specialization to the smallest listed size for each field. We tried `base`, `f`, `fz`, `fza`, `fzas` and `za`. An early generator erroneously matched the letter a inside `base`. We discarded that preflight, corrected the generator and byte-compared the control with the original file before rerunning all six.

Each test used 24 observations per combination of variant, field, direction and pool size (one, four and eight workers), totalling 1,728 timed calls. We selected `fza` for [a71ba3c](https://github.com/vladfdp/kyet/commit/a71ba3c). The forward gains in Binary128 were 1.097× both serially and on eight workers. Binary64 reached 1.012× and 1.053×. The eight-worker Binary64 inverse lost at 0.975×.

The [second six-way test](million-kernels/leaf/speed.tsv) used a71ba3c as its control for another 1,728 calls. Here the [generator](million-kernels/leaf/leaf.py) reused the short labels for different settings. All noncontrol variants used a ZIP leaf in Binary64, direct four-element processing in Binary128 and a different X⁶⁴ fold with 0x86 and a lane rotation. The triples below are log₂ tile size, stripe length and minimum low-index bits.

| Label | base | f | fz | fza | fzas | za |
| --- | --- | --- | --- | --- | --- | --- |
| Settings | 12 / 512 / 8 | 12 / 512 / 8 | 10 / 1024 / 8 | 12 / 1024 / 9 | 14 / 1024 / 10 | 12 / 256 / 7 |

The paired gains ranged from 0.975× to 1.015×. We kept the original tile and grain. The [five factor-layout patches](million-kernels/layouts) then tested 3,520 more pairs against a71ba3c. The table shows warm unshifted Binary128 forward calls. Each linked directory also includes setup, drop, one-shot, inverse, shifted bit-basis and Binary64 results.

| Change from a71ba3c | Pairs per case | Serial gain | Eight-worker gain |
| --- | ---: | ---: | ---: |
| [Store pretransposed integer limbs and test short lengths at runtime](million-kernels/layouts/expanded/summary.tsv) | 20 | 0.949× | 0.959× |
| [Specialize the local quarter length](million-kernels/layouts/local-length/summary.tsv) | 16 | 0.974× | 0.973× |
| [Store native SIMD columns with direct one-element quarters](million-kernels/layouts/vectors/summary.tsv) | 16 | 1.026× | 1.025× |
| [Reuse the Cantor prefix alone](million-kernels/layouts/prefix/summary.tsv) | 20 | 1.000× | 0.991× |
| [Combine SIMD columns and prefix reuse](million-kernels/layouts/combined/summary.tsv) | 16 | 1.029× | 1.002× |

Prefix reuse alone sped up preparation by 3.28× in that forward sample. The combined version keeps that memory benefit and the serial improvement. The eight-worker difference in the last row is too small to treat as a repeatable gain.

## Reproduction

Run from the root of a clone containing the PR's commits. The comparison scripts use Git archives to keep earlier versions fixed. A squash-only checkout needs the PR history as well. Use fresh output directories. The local drivers require Rust 1.92.0, Git, Python 3, jq and patch. The [peer study](million-peers.md) describes the separate locked Rust 1.100.1 build, compiler profiles, pinned dependencies and exact commands. Run timing suites sequentially.

```sh
r=reports/additive-ntt
sh "$r/million-schedule/run.sh" target/schedules
sh "$r/million-kernels/run.sh" target/short-kernels
sh "$r/million-kernels/leaf/run.sh" target/leaves
sh "$r/million-kernels/layouts/run.sh" target/layouts

sh "$r/million-revisions/build.sh" target/paired bf08864
sh "$r/million-revisions/run.sh" target/paired main 16
sh "$r/million-revisions/run.sh" target/paired near 10
sh "$r/million-revisions/run.sh" target/paired wide 6

sh "$r/million-revisions/build.sh" target/compact a71ba3c
sh "$r/million-revisions/run.sh" target/compact main 12
sh "$r/million-revisions/run.sh" target/compact near 6
sh "$r/million-revisions/run.sh" target/compact wide 5
```

The [PMULL](million-pmull.md#reproduction) and [representation](million-subfield.md#reproduce) studies include their own drivers and checks. Each `summary.tsv` or `speed.tsv` beside the kernel, schedule and revision captures regenerated byte-for-byte from its raw trials.

### Replaying the optimized comparisons

The [earlier peer report](million-peers.md#reproduce-the-measurements) reproduces the screen and broad comparison. For the repeat, use those bf08864 binaries with `sh reports/additive-ntt/million-repeat/run.sh target/repeat`. It writes `full-*` and separate `seen-*` and `unseen-*` files. To regenerate the latter without remeasuring, copy the original `full-a.tsv`, `full-b.tsv` and `full-builds.tsv` from [the repeat archive](million-repeat) into an empty working directory and pass that directory to [separate.sh](million-repeat/separate.sh). The first twelve rounds stay unchanged. Rounds 13–24 are renumbered only for the paired reducer.

The [inlining experiment](million-inline/run.sh) extracts bf08864 itself. For the final comparison, the workspace library sources and benchmark must match [3117957](https://github.com/vladfdp/kyet/commit/31179577c9d94d6c625e93eff3fc8c10b25b4ac7). The build uses a separate Cargo workspace with locked dependencies. Fetch those dependencies once if the local cache is empty.

```sh
r=reports/additive-ntt
suite=benches/ntt-compare
sh "$r/million-kernels/zero/run.sh" target/zero
sh "$r/million-inline/run.sh" target/inline
cargo +1.100.1 fetch --locked --manifest-path "$suite/Cargo.toml"
export CARGO_TARGET_DIR="$PWD/target/public-build"
sh "$suite/million.sh" thin1 fat1 thin fat
sh "$r/million-public/run.sh" target/retest
python3 -B "$suite/million-disassembly.py" "$CARGO_TARGET_DIR/release" target/retest/parallel-builds.tsv
unset CARGO_TARGET_DIR
sh "$r/million-revisions/build.sh" target/new-revision 3117957
sh "$r/million-revisions/run.sh" target/new-revision main 8
python3 -B "$r/million-strongest.py"
```

The final command recomputes the comparison from the archived summaries. Each timed peer run also writes the original orders, binary hashes and paired comparisons. Run `python3 -B benches/ntt-compare/million.py summarize PREFIX` on a copy of the raw files with prefix `parallel`, `serial`, `fat` or `inline` to verify the reductions.

## Verification

The public revision passed `cargo fmt --all` and its check, `cargo check --workspace`, default workspace tests, all-feature workspace tests in debug and release, release example tests, strict Clippy for all targets and features, and strict Rustdoc with both default and all features. Compile checks passed on `wasm32-unknown-unknown` and `x86_64-apple-darwin`. Release tests for `binary_radix4` and `prepared_binary` also passed with `RUSTFLAGS="-C target-feature=-aes"`. Those are functional checks of the portable path. All M1 timing claims use the accelerated build. The [field tests](../../crates/field/tests/binary_radix4.rs) now exercise both sides of the short-loop cutoff and translated zero factors. The [polynomial tests](../../crates/polynomial/tests/prepared_binary.rs) cover irregular widths and shifts, and the parallel lookup test in the [plan](../../crates/polynomial/src/additive/binary.rs) crosses the low-table boundary. This work supplies no constant-time or formal correctness proof.

The release all-feature workspace run recorded 107 passing tests including doc tests. Release examples recorded another 23 passes. The two PMULL-disabled targets recorded 15 passes. These counts describe the invoked Rust test suites and overlap with the debug runs.
