# Direct PMULL transforms at 1,048,576 points

**The fastest retested schedules took 4.164 ms in Binary64 and 8.141 ms in Binary128 on one Apple M1 thread.** Across both builds the gains over kyet’s prepared control were 1.082–1.094× and 1.162–1.167× respectively. Preparation was slower. These timings apply to the unshifted, width-one forward transform.

The [experiment](../../crates/polynomial/examples/ntt_million_pmull.rs) takes a dense vector of 2²⁰ arbitrary Binary64 or Binary128 coefficients in the normalized novel basis. It returns one value at each point of the unshifted Cantor prefix, ordered by the binary index. Both the benchmark control and every candidate use one thread and width one, overwrite the caller's vector and allocate no transform scratch. The control is the library's [prepared radix-four plan](../../crates/polynomial/src/additive/binary.rs). The ordinary, non-prepared `forward` supplies an extra full-output check.

## Arithmetic and layout

For a block index j, the parent multiplier t is the sum of βᵢ₊₁ over the set bits i in j. At the next level the left multiplier l uses βᵢ₊₂ and the right multiplier r is l + β₁. Shorter rows at every depth use prefixes of these same two lists. The [kernel](../../crates/polynomial/examples/ntt_million_pmull/kernel.rs) tabulates n/4 pairs, reusing them across all levels. This reuse requires the Cantor recurrence and zero shift. The public control also handles other bases and offsets.

Let M(x,t) be the unreduced product representation for a selected arithmetic method, and R its binary-linear reduction. The basic two-level step can delay a reduction by reusing P = M(c,t). Its four outputs are

```text
u = b + R(M(d,t))        v = d + u
x = a + R(P + M(u,l))    z = a + c + R(P + M(v,r))
(x, u+x, z, v+z)
```

Expanding the two children after the parent butterflies gives those identities. The delayed step reduces three sums. The eager control reduces all four products individually. The [prior instruction study](hardware.md) derives the table, quotient, Montgomery and shifted-column formulas and measures single-core PMULL issue rates.

| Method | Binary64, two independent lanes | Binary128, one word in two limbs |
| --- | --- | --- |
| 0 | PMULL followed by a high-limb fold and a register table for the final nibble | Two precomputed columns for t and X⁶⁴t, stored in separate arrays |
| 1 | Finish both high-limb folds by PMULL before joining lanes | Compute the two columns at the block boundary |
| 2 | Precompute quotient and residue for Montgomery reduction with a register table | Karatsuba and two folds |
| 3 | Precompute a quotient to overlap two PMULLs and finish by PMULL | Four separate limb products and two folds |
| 4 | As in 0, with a second transposed final-factor array and earlier XOR | Interleave the precomputed columns for a block and accumulate directly into each column |
| 5 | As in 1, with a second transposed final-factor array and earlier lane joins | As in 4 but compute columns at the block boundary |

For 128-bit methods 4 and 5, an input addend can be included in the low column before reduction. When SHA3 instructions are enabled, EOR3 can combine both limb products with that addend in a single instruction. Both columns of a second unreduced product can be accumulated in the same way. All methods use ordinary polynomial-basis coordinates at input and output. Every multiplication table index in memory is a function of public domain positions. The correction shuffles use register indices. There is no constant-time guarantee.

The 64-bit plan stores 4 MiB for methods 0 and 1, and 8 MiB for the others. The 128-bit plan stores 16 MiB for methods 0 and 4, and 8 MiB for the others. Setup also constructs an intermediate factor list of 4 or 8 MiB respectively. The retained library control uses 2 × floor(n/3) elements plus vector metadata and the underlying domain. Each in-place vector occupies 8 or 16 MiB. The driver holds three such vectors for source, expected output and repeated work.

## Traversals

The [schedule](../../crates/polynomial/examples/ntt_million_pmull/kernel.rs) completes upper levels over the whole slice and then traverses contiguous subtrees of 2^tile entries. It can start at any aligned subtree, and exposes stripes of the four quarters separately so parallel drivers can split the earliest blocks. The raw `radix` field records a schedule selector.

| Selector | Descending levels |
| ---: | --- |
| 2 | Fuse two layers at a time |
| 3 | Fuse three layers, using a final pair or single layer for the remainder |
| 4 | Fuse four layers with [16-way register groups](../../crates/polynomial/examples/ntt_million_pmull/blocks.rs) |
| 5 | Fuse pairs with a three-layer ending for an odd remainder |
| 6 | Fuse pairs with a four-layer ending |

A leading single layer can align the tile boundary. The root has a zero multiplier, so that single layer only XORs halves. Each fused group visits its coefficient range once, reading the entire range and writing at most its size. For example, ten two-level passes at tile 12 read 80 MiB for Binary64, and 160 MiB for Binary128. These are logical reads across all cache levels. A selector of 4 at tile 12 uses five passes but exposes sixteen simultaneous streams and more live state. The unroll factor specifies how many neighboring 128-bit vectors to process in a two-level inner loop. A value of 16 uses separate kernels for short rows and unroll 8 on larger ones.

## Measurement protocol

The [driver](../../crates/polynomial/examples/ntt_million_pmull/bench.rs) uses Rust 1.92.0 on an Apple M1, 8 GiB, macOS 26.6.2. The CPU core and frequency were not pinned. The [build script](million-pmull/build.sh) fixes both library sources and candidate at [4f12247](https://github.com/vladfdp/kyet/commit/4f122477f5bda990069314eaef0900a7cd073a03). The standard profile uses `rustc -O`, and thin1 adds one code-generation unit per crate and thin LTO on the final executable. Both use the target's default features. Results are specific to little-endian AArch64 with AES and NEON.

Before timing, the driver checks full transforms, two-level slices, independent stripes and completion at nonzero offsets against the library. It covers dimensions 0–7, 9, 10, 12 and 15 with 96 configurations per field. For the million-point runs the input begins with zero, all ones and individual bits truncated to the field width. The remaining entries use full-width xorshift-generated words. Every measured operation starts on a newly copied warm vector. The driver checks every output against the ordinary plan after each timed call. Copying, comparison, allocation and preparation stay outside the warm transform timers. The separate `setup_ns` timings construct the candidate but exclude its destruction. Each prepared control is built once per field per process, so `base_setup_ns` repeats the same value across many rows.

The [screen](million-pmull/screen-summary.tsv) combines six arithmetic choices, eager or delayed reduction, and 26 scheduled traversals in each field. That gives 624 configurations per build. Each has two consecutive rounds in one order and two rounds in reverse case order, alternating which implementation goes first. Some choices coincide on particular levels. The [summary script](million-pmull/summary.py) takes the six lowest median times for each field in each profile, includes the default schedule, and forms the [union](million-pmull/selected.txt). The separate [confirmation](million-pmull/confirm-summary.tsv) uses 21 rounds per order in each build. This separates initial selection from retesting while leaving some selection bias when choosing among the retested cases.

Times are medians. A ratio is the median of paired baseline time divided by candidate time. Q1 and Q3 are the medians of the lower and upper halves of those ratios. No samples are removed. A ratio below one is a regression. The raw timing files in [million-pmull](million-pmull/) use nanoseconds.

## Confirmed winners

The [sixteen finalists](million-pmull/confirm-summary.tsv) produced 1,344 paired observations after 4,992 screening pairs. In both builds the lowest median for each field used two levels per pass, a tile of 4,096 elements, delayed reductions and the fixed-width short kernels. Binary64 used method 0 and Binary128 method 4. In terms of the [Rust configuration](../../crates/polynomial/examples/ntt_million_pmull/kernel.rs), use `Plan64::with` or `Plan128::with` with `Schedule { method, radix: 2, tile: 12, unroll: 16, eager: false }`. The constructors named `new` use the default comparison schedule.

| Field | Profile | Prepared control, ms | Candidate, ms | Paired speedup | Q1–Q3 |
| --- | --- | ---: | ---: | ---: | ---: |
| Binary64 | standard | 4.5542 | 4.1640 | 1.094× | 1.092–1.095× |
| Binary64 | thin1 | 4.5404 | 4.1951 | 1.082× | 1.082–1.084× |
| Binary128 | standard | 9.5148 | 8.1564 | 1.167× | 1.164–1.169× |
| Binary128 | thin1 | 9.4646 | 8.1409 | 1.162× | 1.161–1.165× |

The best standard-profile rates are about 0.397 ns per binary butterfly at degree 64 and 0.778 ns at degree 128. Binary64 saves roughly 1.33 MiB of retained factors. Binary128 adds roughly 5.33 MiB. The screen also found an 8 MiB Binary128 option using method 5 at 8.4390 ms in the standard profile. That option was outside the confirmation shortlist.

**Preparation was slower in both fields.** Each entry below is the mean of two observations from the two confirmation processes, so the data indicate scale with little precision. These are preparation-only measurements. Domain creation, input allocation and destruction of the plans are outside the timers. Repeated calls amortize the extra construction time.

| Field | Profile | Control preparation, ms | Candidate preparation, ms | Added preparation, ms |
| --- | --- | ---: | ---: | ---: |
| Binary64 | standard | 0.796 | 2.058 | 1.262 |
| Binary64 | thin1 | 0.610 | 2.033 | 1.424 |
| Binary128 | standard | 1.233 | 1.987 | 0.754 |
| Binary128 | thin1 | 0.768 | 1.883 | 1.116 |

### Rejected alternatives

Only 42 of 312 Binary64 configurations and 63 of 312 Binary128 configurations beat the control on paired median ratio in the standard screen. The counts under thin1 were 40 and 62. The table gives the fastest standard-screen schedule by candidate time within each method. Each ratio uses that row's own paired control. The selection step makes these estimates optimistic.

| Method | Binary64, ms | Ratio | Binary128, ms | Ratio |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 4.1660 | 1.092× | 8.6073 | 1.109× |
| 1 | 4.2486 | 1.072× | 8.8051 | 1.080× |
| 2 | 4.8108 | 0.947× | 12.1273 | 0.784× |
| 3 | 5.1801 | 0.878× | 10.8143 | 0.880× |
| 4 | 4.2351 | 1.074× | 8.1477 | 1.167× |
| 5 | 4.5069 | 1.009× | 8.4390 | 1.127× |

Keeping each winning arithmetic method, the fastest eager schedules took 4.7967 and 9.4401 ms. The fastest three-level schedules took 4.9329 and 9.4297 ms. Four-level groups throughout the transform regressed to 7.8699 and 16.7155 ms, despite halving the number of passes. The most expensive cases over all arithmetic choices reached 9.7926 and 22.2317 ms. A smaller reduction count and lower memory traffic each helped some schedules, but neither predicts the winner alone.

### Why these single-core kernels stopped short of 5×

The selected layout executes 2,621,440 scalar quartets. The zero-parent shortcut applies to the first block at log block sizes 20, 18, 16, 14, 12, 10 and 8. This skips three of the four products in 349,504 quartets. The fixed-width and final packed rows process every block uniformly.

In the 64-bit winner each ordinary quartet needs four product PMULLs and three high-limb folds by PMULL. The zero-parent case needs one of each. At 128 bits a product needs four limb PMULLs and each delayed reduction needs one more, so the corresponding counts are 19 and 5. The implied work is 16,602,560 and 44,914,304 PMULL operations, respectively. At the [prior independent-instruction issue rate](hardware.md#throughput-model) of 0.07955 ns per PMULL, issuing just these multiplies would take 1.321 and 3.573 ms. Fivefold gains over the standard controls would require total times of 0.911 and 1.903 ms. This estimate assumes the same issue rate and arithmetic decomposition. It does not bound different representations, algorithms or parallel runs.

## Reproduction

Run at the repository root with Git, Python 3 and Rust 1.92.0 on matching hardware. The build script extracts the pinned source into its output directory and checks both fields. The [binary hashes](million-pmull/builds.sha256) identify the local measured executables. They can depend on paths and the toolchain. The two profiles ran sequentially under the swarm's timing lock.

```sh
set -eu
d=reports/additive-ntt/million-pmull
out=$(mktemp -d)
for profile in standard thin1
do
    sh "$d/build.sh" "$out" "$profile"
    sh "$d/measure.sh" "$out" "$profile" screen 2
done
python3 "$d/summary.py" "$out" screen
for profile in standard thin1
do
    sh "$d/measure.sh" "$out" "$profile" confirm 21
done
python3 "$d/summary.py" "$out" confirm
```

To repeat the same confirmation cases on another machine, copy `"$d/selected.txt"` over `"$out/selected.txt"` before the confirmation loop. To verify the archived raw files independently, run

```sh
set -eu
d=reports/additive-ntt/million-pmull
tmp=$(mktemp -d)
cp "$d"/*-[01].tsv "$tmp"
python3 "$d/summary.py" "$tmp" screen
diff -u "$d/selected.txt" "$tmp/selected.txt"
python3 "$d/summary.py" "$tmp" confirm
for phase in screen confirm
do
    diff -u "$d/$phase-summary.tsv" "$tmp/$phase-summary.tsv"
done
```

The frozen example passed `cargo test --locked --release -p kyet-polynomial --example ntt_million_pmull`, `cargo clippy --locked --release -p kyet-polynomial --example ntt_million_pmull --no-deps -- -D warnings` and a Rustfmt check.

## Parallel follow-up

The [parallel driver](million-pmull/hybrid.rs) reuses the serial winners and also tests Binary128 method 5. This comparison uses the [compact parallel plan](https://github.com/vladfdp/kyet/commit/a71ba3c7f3bd32fd487c72466186fc2b3d1941d5) as control. That plan accepts arbitrary directions and shifts. It retains 2,729 factor pairs at this size, about 42.64 KiB or 85.28 KiB plus headers and the borrowed domain. The candidates require the unshifted Cantor prefix and retain 4 MiB for Binary64, 16 MiB for Binary128 method 4 or 8 MiB for method 5.

Each candidate distributes the leading two, three or four pairs of levels across matching stripes of 512 or 1,024 coefficients in four quarters. Each pair completes before the next starts. That leaves 16, 64 or 256 independent contiguous ranges. Each range then uses the serial winner’s tile of 4,096 words and unroll selector 16. The transform uses no extra field buffer. Rayon supplies worker stacks and scheduling.

The timer runs inside a prestarted Rayon pool of four or eight workers on the same M1, with `rustc -O` and Rayon 1.12.0. It covers a complete warm forward call with task scheduling. Input copying, plan construction, pool setup and comparisons stay outside. Every output, including both warmups per configuration, was checked in full against the ordinary serial transform on the same dense million-point vector as above. Each configuration has 25 alternating pairs and another 25 in reverse order. The [raw observations](million-pmull/hybrid.tsv) and [all 36 comparisons](million-pmull/hybrid-summary.tsv) include both worker counts. Ratios are medians of paired control time divided by candidate time. The parallel summary uses inclusive quartiles. Selecting the fastest medians from this sweep favors the candidates.

| Field | Workers | Method | Ranges | Stripe | Compact control, ms | Hybrid, ms | Paired speedup | Q1–Q3 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Binary64 | 4 | 0 | 16 | 1,024 | 1.65371 | 1.47919 | 1.138× | 1.131–1.147× |
| Binary64 | 8 | 0 | 64 | 1,024 | 1.60312 | 1.49685 | 1.075× | 1.050–1.105× |
| Binary128 | 4 | 4 | 256 | 1,024 | 3.69252 | 3.58710 | 1.063× | 1.045–1.071× |
| Binary128 | 4 | 5 | 16 | 512 | 3.69344 | 3.52906 | 1.040× | 1.035–1.047× |
| Binary128 | 8 | 4 | 256 | 1,024 | 3.01692 | 2.89419 | 1.042× | 1.029–1.073× |
| Binary128 | 8 | 5 | 256 | 1,024 | 3.07235 | 2.99992 | 1.008× | 0.993–1.045× |

The table shows the lowest median candidate time for each combination of field, worker count and method. The unchanged four-worker Binary64 control ranged from 1.654 to 1.986 ms across groups. That variation favors comparisons within each pair. With four workers, method 4 gained 1.063–1.090× over its control despite method 5 recording a lower minimum median. With eight workers, method 5 regressed at 16 ranges. Stripes of 512 yielded 3.36521 ms versus 3.21977 ms (0.962×), and stripes of 1,024 yielded 3.30577 ms versus 3.15008 ms (0.955×). The larger tables brought modest improvements in many cases, with substantial memory costs compared to the compact plan.

To reproduce the parallel follow-up with [the pinned compiler and library](million-pmull/revision.txt), build Rayon from the workspace lockfile and use the [standalone script](million-pmull/hybrid.sh).

```sh
set -eu
d=reports/additive-ntt/million-pmull
out=$(mktemp -d)
cargo build --locked --release -p kyet-polynomial --features parallel --target-dir "$out/deps"
DEPS="$out/deps/release/deps" sh "$d/hybrid.sh" "$out/run" a71ba3c7f3bd32fd487c72466186fc2b3d1941d5 25
python3 "$d/hybrid.py" "$out/run/hybrid.tsv" 25
python3 "$d/hybrid.py" "$d/hybrid.tsv" 25 | diff -u "$d/hybrid-summary.tsv" -
```
