# One million points against Plonky3 and Binius64

**At 1,048,576 points the fastest prepared kyet plans beat the fastest peers in the final suite by 1.343–1.732× on one thread and 1.323–1.753× with eight workers.** These are warmed, single-polynomial transforms on an Apple M1, on the unshifted Cantor domain in Binary64 and Binary128. The results fall short of 5×. One compiler configuration reversed the advantage for several parallel Binary64 cases. The [main report](million.md) also considers earlier builds and a separate replay on fresh inputs.

The final suite on this page is the broad worker-count sweep of **bf08864**. The subsequent [shipping revision and retest](million.md#paired-results-on-the-shipping-revision) vectorize zero factors and change Binary64 lane handling.

## Fastest measured times

Each row gives the fastest median in milliseconds on each side. The first four rows use one thread. In the last four, each side chooses its own pool from two to eight workers. The profile and worker count follow the algorithm. Ratios divide peer time by kyet time, so values above one favor kyet. The two sides can select different builds, so these ratios are unpaired. B denotes Binius64. Prefix and split use benchmark adapters with unmodified upstream kernels.

| Bits | Direction | Kyet, profile, workers | Kyet ms | Peer, profile, workers | Peer ms | Ratio |
| ---: | --- | --- | ---: | --- | ---: | ---: |
| 64 | forward | radix 4, thin1, 1 | 4.645 | P3 LCH, fat1, 1 | 6.606 | 1.422 |
| 64 | inverse | radix 4, thin, 1 | 4.561 | P3 LCH, thin1, 1 | 6.413 | 1.406 |
| 128 | forward | radix 4, fat1, 1 | 8.562 | B prefix-2x-c11-s0, thin1, 1 | 11.503 | 1.343 |
| 128 | inverse | radix 4, thin1, 1 | 8.599 | B ref prefix-1x, thin1, 1 | 14.894 | 1.732 |
| 64 | forward | radix 4, fat1, 8 | 1.239 | P3 coset, thin, 8 | 1.676 | 1.352 |
| 64 | inverse | radix 4, thin1, 8 | 1.241 | P3 LCH, thin1, 8 | 1.729 | 1.393 |
| 128 | forward | radix 4, thin1, 8 | 2.797 | B generic-4x-c14-s6, thin1, 8 | 3.699 | 1.323 |
| 128 | inverse | radix 4, thin1, 8 | 2.275 | P3 LCH, fat, 8 | 3.988 | 1.753 |

In each of the four parallel workloads, the fastest library and peer measurements both used eight workers. The fastest Binary128 forward comparison on eight workers used the same build on both sides. Binius64 ran with four packed lanes, a cutoff of 16,384 elements and 64 task shares. The fastest Binary64 forward peer used Plonky3’s alternate single-coset scheduler.

## Same worker counts

The ordinary plan and the prepared radix-four plan share the same domain. The first three timing columns show each side’s best median across the four builds. The next column divides the fastest peer median by the fastest prepared median. In the last column, **both sides use the same build**. Within each build the fastest peer is chosen by median elapsed time. The paired speedup is the median of peer time divided by prepared time on identical inputs. The range covers the four such medians. The [serial](million-peers/serial-internal.tsv) and [parallel](million-peers/parallel-internal.tsv) tables also compare both kyet methods on the same inputs.

| Workers | Bits | Direction | Ordinary ms | Prepared ms | Peer ms | Ratio | Matched range |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 64 | forward | 5.268 | 4.645 | 6.606 | 1.422 | 1.404–1.557 |
| 1 | 64 | inverse | 5.242 | 4.561 | 6.413 | 1.406 | 1.411–1.522 |
| 1 | 128 | forward | 11.678 | 8.562 | 11.503 | 1.343 | 1.328–1.350 |
| 1 | 128 | inverse | 11.330 | 8.599 | 14.894 | 1.732 | 1.661–1.714 |
| 2 | 64 | forward | 2.993 | 2.770 | 3.655 | 1.319 | 0.779–1.393 |
| 2 | 64 | inverse | 3.144 | 2.723 | 3.878 | 1.424 | 0.923–1.425 |
| 2 | 128 | forward | 7.370 | 5.607 | 7.394 | 1.319 | 1.309–1.368 |
| 2 | 128 | inverse | 6.474 | 5.048 | 9.779 | 1.937 | 1.879–1.948 |
| 3 | 64 | forward | 2.328 | 1.942 | 2.857 | 1.471 | 0.878–1.466 |
| 3 | 64 | inverse | 2.312 | 1.885 | 2.903 | 1.540 | 1.007–1.479 |
| 3 | 128 | forward | 5.816 | 4.169 | 5.667 | 1.359 | 1.342–1.407 |
| 3 | 128 | inverse | 4.693 | 3.529 | 6.962 | 1.973 | 1.936–1.983 |
| 4 | 64 | forward | 1.603 | 1.539 | 2.057 | 1.337 | 0.852–1.410 |
| 4 | 64 | inverse | 1.714 | 1.499 | 2.135 | 1.424 | 0.987–1.438 |
| 4 | 128 | forward | 4.486 | 3.512 | 4.632 | 1.319 | 1.317–1.359 |
| 4 | 128 | inverse | 3.497 | 2.846 | 5.140 | 1.806 | 1.861–1.915 |
| 5 | 64 | forward | 1.632 | 1.443 | 2.092 | 1.450 | 0.892–1.455 |
| 5 | 64 | inverse | 1.713 | 1.437 | 2.156 | 1.501 | 1.032–1.498 |
| 5 | 128 | forward | 4.470 | 3.313 | 4.492 | 1.356 | 1.341–1.453 |
| 5 | 128 | inverse | 3.401 | 2.683 | 4.966 | 1.851 | 1.894–1.938 |
| 6 | 64 | forward | 1.617 | 1.352 | 1.984 | 1.467 | 0.905–1.485 |
| 6 | 64 | inverse | 1.728 | 1.435 | 2.064 | 1.439 | 1.028–1.475 |
| 6 | 128 | forward | 4.419 | 3.087 | 4.144 | 1.343 | 1.318–1.493 |
| 6 | 128 | inverse | 3.347 | 2.484 | 4.744 | 1.910 | 1.914–1.949 |
| 7 | 64 | forward | 1.603 | 1.269 | 1.984 | 1.564 | 0.973–1.552 |
| 7 | 64 | inverse | 1.670 | 1.349 | 2.045 | 1.516 | 1.075–1.503 |
| 7 | 128 | forward | 4.351 | 2.927 | 3.925 | 1.341 | 1.313–1.429 |
| 7 | 128 | inverse | 3.332 | 2.379 | 4.510 | 1.896 | 1.866–1.911 |
| 8 | 64 | forward | 1.388 | 1.239 | 1.676 | 1.352 | 0.913–1.435 |
| 8 | 64 | inverse | 1.536 | 1.241 | 1.729 | 1.393 | 1.031–1.437 |
| 8 | 128 | forward | 3.780 | 2.797 | 3.699 | 1.323 | 1.320–1.463 |
| 8 | 128 | inverse | 2.856 | 2.275 | 3.988 | 1.753 | 1.727–1.775 |

All 16 serial comparisons favored the prepared plan against the fastest peer in the same build. The smallest paired median was 1.328× for Binary128 forward under `fat` (middle half 1.245–1.333×). The ordinary plan lost this workload in two builds. Its best median across builds, 11.678 ms, also trailed the fastest peer’s 11.503 ms.

The prepared plan won 103 of 112 parallel comparisons. **The nine losses were all Binary64 with fat LTO and Cargo’s default codegen units.** This build lost all seven forward pools and the inverse with two and four workers. With two workers, ordinary forward took 2.998 ms, prepared forward took 5.314 ms and the peer took 4.174 ms. The paired ratio was 0.779×, with 0.782× and 0.779× in opposite orders. In this build the ordinary plan beat the prepared plan on all 14 parallel Binary64 cases. At three workers the forward ratio changed from 0.864× to 1.138× between passes, so the aggregate loss there warrants caution.

With the other three profiles, the prepared plan won all 84 parallel comparisons. Under `thin1`, prepared versus the fastest peer ranged from 1.317× to 1.983× across worker counts and operations. Binary128 forward is sensitive to which plan is used. The ordinary parallel plan lost 17 of 28 matched cases. The prepared plan won all 28, at 1.309–1.493×.

### What changed in the slow Binary64 build

The [instruction counts](million-peers/parallel-codegen.tsv) show a difference in the [short radix-four loops](../../crates/field/src/arithmetic/radix4/pmull.rs) in both directions. For quarters of four words, the `thin1`, `thin` and `fat1` functions each contain 28 PMULL or PMULL2 instructions and no calls. Quarters of 16 words have 14 such instructions inside a loop, again with no calls. Under `fat` both functions instead call a separate `packed64` closure from the block loop. The arithmetic is in the callee. For example, the forward four-word case builds four slice descriptors on the stack and calls the closure at `0x100031488` from `0x100032108`.

This is a plausible contributor to the regression. Static instruction counts cannot isolate its share of elapsed time. The ordinary plan remained faster than the peer in each affected pool. For these repeated transforms on M1, `thin1` avoids this regression and delivers the best median in three of four eight-worker cases.

## Binary128 forward competitors

These are each implementation’s best measured medians in milliseconds. Plonky3 includes all three forward paths. The Binius64 columns use the optimized transform. The schedule in the last column is the fastest external runner with that worker count.

| Workers | Plonky3 | Generic | Prefix | Split | Fastest schedule, profile |
| ---: | ---: | ---: | ---: | ---: | --- |
| 1 | 16.732 | 11.570 | 11.503 | 11.602 | B prefix-2x-c11-s0, thin1 |
| 2 | 10.632 | 7.431 | 7.394 | 7.483 | B prefix-2x-c13-s2, thin1 |
| 3 | 8.247 | 5.697 | 5.667 | 5.744 | B prefix-2x-c12-s5, thin1 |
| 4 | 6.611 | 4.644 | 4.632 | 4.673 | B prefix-2x-c11-s2, thin1 |
| 5 | 6.531 | 4.492 | 4.517 | 4.654 | B generic-2x-c10-s7, thin1 |
| 6 | 5.848 | 4.185 | 4.144 | 4.411 | B prefix-2x-c12-s7, thin1 |
| 7 | 5.710 | 3.925 | 3.939 | 4.148 | B generic-2x-c10-s7, fat1 |
| 8 | 5.068 | 3.699 | 3.733 | 3.934 | B generic-4x-c14-s6, thin1 |

The extra share settings mattered. With five through seven workers the winners used 128 shares, and with eight workers the winner used 64. For the generic control we used the upstream default cutoff of 2¹⁰ words and rounded the worker count up to a power of two to set the share count. Tuning both parameters improved the fastest generic result by 1.007–1.387× across the seven parallel pools. For example, on eight workers the tuned generic schedule was 1.110× faster. Split beat its matching generic schedule in 23 of 84 parallel cases. At five workers under `fat1`, split with two lanes, cutoff 10 and 32 shares took 17.726 ms versus 4.689 ms for generic.

The one-lane Binius64 reference routine was a stronger serial inverse than Plonky3. Its best generic, prefix and split medians were 14.993, 14.894 and 15.171 ms. Plonky3’s LCH took 16.571 ms and its explicit-basis plan took 20.804 ms. The two-lane prefix reference inverse in the same `thin1` build took 17.184 ms and four lanes took 19.062 ms.

The smaller split table did not give a consistent speedup. It won four of twelve serial comparisons against its matching optimized generic schedule by absolute median. Under `fat1` the one-lane, cutoff-12 version took 23.119 ms versus 11.775 ms with `generic`. Under `thin1` the two-lane, cutoff-13 version improved from 11.801 to 11.602 ms. The fastest serial generic, 11.570 ms, used four lanes and the default cutoff.

## What is timed

The [harness](../../benches/ntt-compare/src/bin/million.rs) runs a single full **2²⁰-point polynomial** per observation. Binary64 uses the usual polynomial modulus with low reduction word `0x1b` and Binary128 uses `0x87`. Input and output have the same polynomial-basis word representation. Each direction has its own dense pseudorandom input. Forward maps normalized novel-basis coefficients to natural-order evaluations. Inverse starts with arbitrary evaluations and recovers those coefficients. Each low index bit selects the corresponding Cantor direction. The shift is zero. There is no padding, conversion from monomial coefficients, coset expansion or output permutation.

Every runner starts from identical field words within a round. A deterministic SplitMix64 sequence supplies both limbs for 128-bit inputs. The harness checks every word against the ordinary serial library plan after every call, including warm-ups. It also compares all 20 ordered directions against [Plonky3’s Cantor chain](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/cantor.rs). The two modulus matches and the choice of Cantor roots are detailed [in the original comparison](comparison.md#scope-of-the-comparison). A new input is generated each round. The same seeds are reused across builds, worker counts and passes for direct comparisons.

Each in-place input contains 8 MiB (Binary64) or 16 MiB (Binary128). The harness holds the source, expected output and active runner’s mutable input simultaneously, plus the resident plans and any internal scratch. Creating the domain and reusable plans, initial copying, packing, allocating the input, starting the pool and comparing outputs are outside the timer. The timer includes any allocation, twiddle generation, synchronization and staging internal to the transform call. All transforms start with their input just prepared. These are repeated-domain measurements without a cache flush.

- `kyet` and `kyet-parallel` use the ordinary [additive plan](../../crates/polynomial/src/additive/kernel.rs). The [prepared radix-four plan](../../crates/polynomial/src/additive/binary.rs) in the initial serial screen retained 699,050 field elements for pairs of factors, about 5.33 or 10.67 MiB. In the final measurements every Cantor layer reuses prefixes of one split row. At this size the new plan retains 512 [packed low pairs](../../crates/field/src/arithmetic/radix4.rs) and 512 scalar high pairs. On M1 the extra payload is 16 KiB for Binary64 and 48 KiB for Binary128, plus vector headers. The serial and parallel variants reuse these factors. Both work in place and use constant field scratch per worker.
- `p3-lch` uses Plonky3’s [own scheduler](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/schedule.rs#L59-L140). Its [non-x86 defaults](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/cache.rs#L25-L39) budget 256 KiB per private tile and 2 MiB for a shared tile. It constructs its [short twiddle tables](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/twiddles.rs) during the call. `p3-lch-coset` tests the [alternate forward scheduler](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/schedule.rs#L461-L551) through `ntt_batch_padded` with a zero padding exponent. This processes the same full input in one coset. `p3-basis` uses a prepared [explicit basis](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/basis.rs#L230-L307) and its own serial scheduler, also retained as a fallback comparator in larger pools.
- Binius64 supplies GHASH for Binary128. Its [available field types](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/fields/mod.rs) have no matching Binary64 arithmetic. The [adapter](../../benches/ntt-compare/src/bin/million/binius.rs) passes zero early and zero late skipped layers. It packs adjacent scalar words in 1, 2 or 4 lanes, then checks results in their original order. Both [optimized inverse methods](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L607-L731) are placeholders. We measured its [working serial reference inverse](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/reference.rs#L44-L78) and used Plonky3 as the external parallel inverse.
- `generic` is upstream [GenericPreExpanded](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L98-L145) on precisely the requested directions. It holds n−1 twiddles (almost 16 MiB) plus a triangular table. `prefix` uses the same upstream kernel with our implementation of its public domain interface. Since βᵢ² + βᵢ = βᵢ₋₁, every layer uses a prefix of the last row. We retain that row of n/2 twiddles (8 MiB) and independently check all n−1 entries against the generic context. This uses [Binius64’s own prefix-sharing idea](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L273-L332) on a different ordered chain. `split` is a second adapter. The twiddle is a binary-linear function of the block index. One table stores the contributions of the low 10 bits and another stores the contributions of the high nine. Each lookup XORs two words from 1,536 stored words (24 KiB). It uses the upstream [default twiddle iterator](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/mod.rs#L165-L178). The harness verifies all n−1 entries against `generic` and keeps all tested contexts alive. Neither adapter changes the upstream transform code.
- In a name such as `binius-prefix-2x-c12-s4`, `2x` means two packed lanes. `c12` changes the [depth-first traversal to breadth-first](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L56-L126) at 2¹² scalar entries. `s4` means 16 equal shares for [the independent subtransforms](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L628-L724), after the [shared upper layers](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L386-L493). Shares are tasks. The pool size limits workers. A small share count can leave some workers idle. `s0` denotes the actual single-thread implementation.

## Measurement design

The host was an Apple M1 with four performance and four efficiency cores, 8 GiB of unified memory, macOS 26.6.2 and Rust 1.100.1 (LLVM 23.1.5). Runs were isolated from the other scheduled compute jobs. There was no core affinity, frequency lock or control over background OS scheduling. Four workers need not occupy all four performance cores.

The [separate crate](../../benches/ntt-compare/Cargo.toml) pins Plonky3 `0d803737b681774186cd283b1fd2d8e493655c82` and Binius64 `caaaf3428591e5dffb49e71535fd511b89d848ce`. Each executable contains both sides. The serial build disables parallel dispatch and uses Binius64’s single-threaded kernel. In the parallel build a new Rayon 1.12.0 pool per worker count encloses the *entire* suite. The pool is already active when the timer starts. All parallel calls use the same pool. Plonky3’s Basis path uses one worker even with a larger pool.

The [build script](../../benches/ntt-compare/million.sh) selects thin or fat link-time optimization (LTO). `thin1` and `fat1` use one codegen unit. `thin` and `fat` use Cargo’s release default. The default `aarch64-apple-darwin` target enables AES, NEON and SHA3. We retained the four distinct settings from the [previous target and compiler screen](challenge.md#compiler-and-threshold-screen). A fresh executable hash per profile identifies the actual build used here.

A runner gets two warm-up calls. The first pass then shuffles runners deterministically for each measured round. The second pass reverses the positions within every round, as well as the build, worker, field and direction order. The [reducer](../../benches/ntt-compare/million.py) checks matching rosters, input round numbers, complete positions and exact reversals. All observations count. The middle half of paired ratios is descriptive spread. No significance test was performed, and small differences can come from load changes or picking a winner among many schedules.

The **screen** used four rounds per order for serial and three per order for parallel. It covered both `generic` and `prefix` contexts and all three packings. All cutoff and share numbers in the runner names are base-two logarithms. Serial cutoffs ran from 6 to 20 inclusive. Parallel cutoffs were 10, 12, 13 and 14, crossed with share exponents 1 to 5 at every pool size from two to eight. We also included the generic single-lane serial reference inverse. The shorter screen selects schedules. It provides no matched performance estimate for changes between kyet revisions.

The **final suite** retained the fastest Binius64 forward schedule at each combination of build, worker count, context and packing. The union across builds also includes the upstream default cutoff of 10 with the share count rounded up to a power of two for each generic packing. That left [21 serial](million-peers/screen-serial-leaders.tsv) and [124 parallel](million-peers/screen-parallel-leaders.tsv) worker/schedule combinations. Then we added the following controls.

- In each parallel pool, for each context’s single fastest schedule, change only the cutoff to 8 or 11, or only the share exponent to 6 or 7. These 56 additional settings extend the search past 32 shares and test smaller tiles.
- For each worker count and packing, take the best generic schedule and replace only its table with `split`. The [serial list](million-peers/screen-serial-finalists.tsv) now has 24 entries and the [parallel list](million-peers/screen-parallel-finalists.tsv) has 201. Each build uses all of these.
- Include both directions of the serial Binius64 reference routine in all nine packing and context combinations. Include Plonky3’s second full-input forward dispatch and kyet’s prepared parallel methods.

The final suite measured **12 rounds per order** for every runner. These timings use kyet revision [bf08864](https://github.com/vladfdp/kyet/commit/bf08864d07a6364831d7e9f370db6cfb15f1ab83). The initial screen used [8f82ee3](https://github.com/vladfdp/kyet/commit/8f82ee3112edb396aa7bbeccfba2a0f3b3f06019) and the [screen driver](https://github.com/vladfdp/kyet/commit/cc5d31a423e8d8e0e7e679d55743c753e769462c) without changes to the libraries or Rust harness. The pin and scope differ between these suites. The tables comparing implementations use only calls from the same suite.

## What the initial screen revealed

The initial one-thread leaders across all builds took 4.564 ms for Binary64 forward and 4.637 ms for inverse, versus 6.536 ms and 6.385 ms for Plonky3 LCH. Binary128 took 9.824 ms and 9.774 ms versus 11.751 ms for Binius64 prefix 2× at cutoff 11 and 15.663 ms for Binius64’s unmodified single-lane reference inverse. The best generic forward took 11.785 ms. The nominal reference routine winning the inverse was why all reference packings were included later.

All four parallel minima on each side used eight workers in the initial screen. Kyet’s ordinary Binary128 forward took 3.469 ms versus 3.759 ms for generic 4× at cutoff 14 with 32 shares. It **lost** with three, six and seven workers, with ratios of 0.966, 0.967 and 0.944 across each side’s best builds. The official and adapted Binius64 controls were close. They preferred two packed lanes with two to six workers and four lanes with seven or eight at the fastest overall point for each pool. The other three operations favored kyet at each worker count when each side used its fastest build.

## Data and checks

62,752 complete calls were timed across both phases. Each runner case fixes a build, pool, field, direction and algorithm. The raw A and B files contain nanoseconds. The summaries retain the two pass medians, paired interquartile ranges and the lowest paired ratio against any peer (`strict_speedup`). This last peer may differ from the fastest by median absolute time.

| Suite | Runner cases | Timed calls | Records |
| --- | ---: | ---: | --- |
| screen-serial | 428 | 3,424 | [builds](million-peers/screen-serial-builds.tsv) · [A](million-peers/screen-serial-a.tsv) · [B](million-peers/screen-serial-b.tsv) · [times](million-peers/screen-serial-times.tsv) · [pairs](million-peers/screen-serial-pairs.tsv) · [paired winners](million-peers/screen-serial-best.tsv) · [build minima](million-peers/screen-serial-minima.tsv) · [overall](million-peers/screen-serial-overall.tsv) |
| screen-parallel | 3,696 | 22,176 | [builds](million-peers/screen-parallel-builds.tsv) · [A](million-peers/screen-parallel-a.tsv) · [B](million-peers/screen-parallel-b.tsv) · [times](million-peers/screen-parallel-times.tsv) · [pairs](million-peers/screen-parallel-pairs.tsv) · [paired winners](million-peers/screen-parallel-best.tsv) · [build minima](million-peers/screen-parallel-minima.tsv) · [overall](million-peers/screen-parallel-overall.tsv) |
| serial | 240 | 5,760 | [builds](million-peers/serial-builds.tsv) · [A](million-peers/serial-a.tsv) · [B](million-peers/serial-b.tsv) · [times](million-peers/serial-times.tsv) · [pairs](million-peers/serial-pairs.tsv) · [paired winners](million-peers/serial-best.tsv) · [build minima](million-peers/serial-minima.tsv) · [overall](million-peers/serial-overall.tsv) |
| parallel | 1,308 | 31,392 | [builds](million-peers/parallel-builds.tsv) · [A](million-peers/parallel-a.tsv) · [B](million-peers/parallel-b.tsv) · [times](million-peers/parallel-times.tsv) · [pairs](million-peers/parallel-pairs.tsv) · [paired winners](million-peers/parallel-best.tsv) · [build minima](million-peers/parallel-minima.tsv) · [overall](million-peers/parallel-overall.tsv) |

A `thin1` smoke run on the intermediate library at `a71ba3c` verified every output of all 387 finalist cases once. The standalone benchmark package passed `cargo fmt --all -- --check` and release Clippy with warnings denied in both feature configurations. All four final profiles in both modes passed every timed and warm-up output comparison at the pinned revision. The final reducer reproduced the screen’s summaries and original shortlists byte for byte. A separate recomputation checked absolute medians, paired medians and quartiles, fastest choices, both finalist lists and the internal kyet ratios against the raw rows. The final SHA-256 digests matched the build log, and the full sequence of worker, field and direction groups was mirrored in all four suites.

## Reproduce the measurements

Run these commands at the repository root with the listed Rust toolchain, Git, Python 3 and `shasum`. The initial fetch requires network access. The two archives share a release cache and the second build replaces the first executable set. The raw timing files and executable hashes remain separate. Paths and toolchain details can change hashes across hosts.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_CODEGEN_UNITS
unset CARGO_PROFILE_RELEASE_LTO
base=$(mktemp -d)
work=benches/ntt-compare
inspect="$PWD/$work/million-disassembly.py"
report="$base/data"
mkdir -p "$base/screen" "$base/final" "$report"
export CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$base/screen/$work/target"

git archive cc5d31a423e8d8e0e7e679d55743c753e769462c \
    Cargo.toml Cargo.lock crates "$work" | tar -xf - -C "$base/screen"
git archive bf08864d07a6364831d7e9f370db6cfb15f1ab83 \
    Cargo.toml Cargo.lock crates "$work" | tar -xf - -C "$base/final"
cd "$base/screen"
cargo +1.100.1 fetch --manifest-path "$work/Cargo.toml" --locked
sh "$work/million.sh"
python3 "$work/million.py" run "$report/screen-serial" --rounds 4 \
    --cuts 6,7,8,9,10,11,12,13,14,15,16,17,18,19,20 --reference
python3 "$work/million.py" shortlist "$report/screen-serial"
python3 "$work/million.py" run "$report/screen-parallel" --mode parallel \
    --workers 2,3,4,5,6,7,8 --rounds 3 --cuts 10,12,13,14 --shares 1,2,3,4,5
python3 "$work/million.py" shortlist "$report/screen-parallel"

cd "$base/final"
python3 "$work/million.py" refine "$report/screen-serial"
python3 "$work/million.py" refine "$report/screen-parallel"
sh "$work/million.sh"
python3 "$work/million.py" run "$report/serial" --rounds 12 --reference \
    --cuts 6,7,8,9,10,11,12,13,14,15,16,17,18,19,20 \
    --leaders "$report/screen-serial-finalists.tsv"
python3 "$work/million.py" run "$report/parallel" --mode parallel --rounds 12 \
    --workers 2,3,4,5,6,7,8 --cuts 8,10,11,12,13,14 --shares 1,2,3,4,5,6,7 \
    --leaders "$report/screen-parallel-finalists.tsv"

# Optional on macOS with the same Rust toolchain and Apple command-line tools.
python3 "$inspect" "$CARGO_TARGET_DIR/release" "$report/parallel-builds.tsv" \
    > "$report/parallel-codegen.tsv"
```

The optional [instruction counter](../../benches/ntt-compare/million-disassembly.py) checks the executable digests and uses the Rust symbol format and AArch64 instruction listing on this host. A fresh screen can select different finalist schedules. To replay exactly the measured finalist set, use the two published `*-finalists.tsv` files in place of the two `refine` commands. To recheck the published records without running any Rust code, copy the TSV directory to a temporary directory, then run `python3 benches/ntt-compare/million.py summarize "$temporary/parallel"` and repeat for each other prefix. This rewrites the summary tables from both raw files and their build list.
