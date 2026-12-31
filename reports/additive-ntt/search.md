# Single-thread Binary64 schedule search

At 65,536 points, the strongest retested schedule took **339.5 µs** against **434.7 µs** for a conventional precomputed additive FFT. Its median paired speedup was **1.277×**. At 1,048,576 points the same schedule reached **1.350×**. The kernel fused two stages at a time and finished with eight-point leaves. Both sides used the same field arithmetic and full twiddle tables. This experiment measures the benefit of scheduling within one implementation. The [external comparison](comparison.md) addresses the separate question of competitiveness.

## Results

The [screen](search/grid.tsv) covered 2,106 configurations plus a control at 65,536 points. All candidates passed exact output checks. Of these, 1,312 beat the control on median paired time. The median across candidates was 1.071× and the range was 0.564× to 1.282×. We [retested](search/retest.tsv) 17 candidates at four sizes, with a separate control for each observation.

| Workload | Field and input size | Baseline time | New time | Speedup |
| --- | --- | ---: | ---: | ---: |
| Forward 1774, packed four-point leaves | Binary64, 4,096 | 18.583 µs | 15.375 µs | 1.212× |
| Forward 1720, eight-point leaves | Binary64, 4,096 | 18.583 µs | 16.167 µs | 1.149× |
| Forward 1720 | Binary64, 65,536 | 434.667 µs | 339.541 µs | 1.277× |
| Forward 1720 | Binary64, 262,144 | 1,846.375 µs | 1,440.000 µs | 1.280× |
| Forward 1720 | Binary64, 1,048,576 | 9,376.208 µs | 6,925.333 µs | 1.350× |
| Forward 1330, screen winner | Binary64, 65,536 | 433.583 µs | 340.750 µs | 1.275× |
| Forward 1660, no manual unrolling | Binary64, 65,536 | 434.584 µs | 342.791 µs | 1.267× |
| Forward 1722, split lookup | Binary64, 65,536 | 435.166 µs | 360.625 µs | 1.205× |
| Forward 1438, one stage at a time | Binary64, 65,536 | 434.291 µs | 345.833 µs | 1.255× |
| Forward 1360, three stages together | Binary64, 65,536 | 435.208 µs | 361.250 µs | 1.201× |
| Forward 407, slowest in screen | Binary64, 65,536 | 434.208 µs | 772.084 µs | 0.564× |

Times are medians of three run medians. Speedups are medians of three within-run median paired ratios, so dividing the printed times may differ slightly. For 1720 the three speedups ranged from 1.277× to 1.279× at 65,536 and from 1.347× to 1.356× at 1,048,576. The control against itself ranged from 0.998× to 1.003× over all twelve retests. These ranges describe the observed runs only.

**What mattered**

- The top 15 screen results shared radix four, eight-point leaves and full rows of twiddles. Schedule 1720 descends depth-first until reaching 8,192 elements, then traverses by stage inside each tile. It unrolls 16 columns. Schedule 1330 changes only the tile to 2,048 and performed nearly as well. Schedule 1660 drops manual unrolling and remained within 1% of 1720 at the three largest sizes.
- All 324 schedules with unroll two lost to the control, with median speedup 0.735×. Schedule 407 combined this with a 128-element tile, radix two, no specialized leaves and four-bit split tables. At 4,096 points its retested speedup fell to 0.484×.
- Packed twiddles helped the smallest retest. Schedule 1774 uses a single tile, fused radix four, no manual unrolling and consecutive triples of twiddles for the four-point leaves. It reached 1.243× at 65,536, behind ordinary rows on the strongest schedules.
- Splitting each twiddle index after eight bits cut the table from 65,535 to 2,566 words at 65,536 points. Compared with 1720, otherwise identical 1722 cost about 6% more time at that size. The smaller table gives a concrete option when the plan footprint matters.

## Workload and correctness

This is a forward transform of one dense polynomial of degree below N in the normalized novel basis. The field is kyet's Binary64, with bit i representing the coefficient of Xⁱ modulo X⁶⁴ + X⁴ + X³ + X + 1. Direction i has bit pattern 1 << i. Point j is the field addition of bit pattern j and shift `0x816a5f2dfc49e6c2`. Input coefficients are deterministic SplitMix64 words starting from seed `0xffc7451a8e63019b`.

For the span of the first i directions, let sᵢ be its monic vanishing polynomial. The coefficient at j multiplies the product of sᵢ(X)/sᵢ(βᵢ) over set bits of j. Linearity gives the recurrence sᵢ₊₁(z) = sᵢ(z) · (sᵢ(z) + sᵢ(βᵢ)). In a node at level i, the normalized polynomial is constant on each of its two child cosets, taking values t and t+1. The control visits levels from high to low, applying a ← a + t·b, then b ← b + a. These are exactly the two child evaluations. The [paper by Lin, Al-Naffouri, Han and Chung, equations 5–10 and Algorithm 1](https://homepage.citi.sinica.edu.tw/papers/whc/5524-F.pdf) gives the underlying basis and butterfly.

The [tests](../../crates/polynomial/examples/ntt_search.rs) independently multiply the defining factors at 16 points with shifts zero, five and the high-bit shift. They also compare every schedule to the staged control at 1,024 points. Each timing process checks every candidate against the control on the complete measured input before sampling. The small direct check shares field arithmetic with the control.

## Search space and cost

The [kernels](../../crates/polynomial/examples/ntt_search/kernels.rs) keep the same dependency order within every root-to-leaf path. After a parent butterfly, the two halves are independent. Combining two or three levels processes columns across four or eight equal slices before moving to the next column. Every candidate performs N·log₂(N)/2 field products. The savings come from how the computation accesses the data and schedules those products.

| Choice | Values | Combinations |
| --- | --- | ---: |
| Traversal and tile | Untiled, or breadth-first or depth-first above 128, 512, 2,048 or 8,192 entries | 9 |
| Radix and column unroll | Radix two or four with 1, 2, 4, 8, 16 or 32 columns, plus radix eight with one column | 13 |
| Leaf and twiddle layout | No specialized leaf or 2, 4, 8, 16 entries, each with full or split-four or split-eight rows, plus full packed leaves of 4, 8 or 16 | 18 |
| Total | Product of the three rows | 2,106 |

These are distinct parameter tuples. Compiler optimizations and small input sizes may make some executions equivalent. In the TSV, block 0 means the whole input, leaf 1 disables the fixed-size path, and split 0 selects full rows. Each ordinary row stores one normalized value per node. A split row decomposes the block number into low and high bits and XORs the two table entries, assigning the affine offset to the low table. This is valid by linearity. Packing groups the last L−1 factors per L-entry leaf into one contiguous record.

The in-place kernel uses one N-word buffer and a read-only plan. Each word occupies eight bytes. No kernel allocates. The leaf temporary contains at most 16 elements. Depth-first execution also uses a stack proportional to the number of fused groups above the tile. Full or packed rows take N−1 words. For a row indexed by b bits, split K requires 2^min(b,K) + 2^max(0,b−K) words. At 65,536 entries the search process holds all six layouts together (269,012 words) plus input, reference and work buffers (196,608 words), totaling 3,724,960 bytes of live field payload outside setup. Timing records, vector headers, stack and allocator metadata are additional.

At 65,536 entries schedule 1720 traverses two groups above each tile, five inside it and one final leaf, versus 16 full passes for the control. Counting a read and write per logical data pass gives 8 MiB versus 16 MiB. Both use 65,535 twiddles. This accounting excludes register spills and cache effects. It is not a measurement of DRAM traffic.

## Timing protocol

The host was an Apple M1 MacBook Air with 8 GiB of unified memory, macOS 26.6.2, Rust 1.92.0 (`ded5c06cf`), LLVM 21.1.3, `aarch64-apple-darwin`. The workspace HEAD was `ef8b9167b0b1278fcb60a0ec3ed7eb5c8233a080` with the search example added. The control and candidates share one executable and the field implementation from `ae42fa258b8f3d77919b238bc7ee72fe58d6cdba`. That base had no additive FFT, so a cross-revision FFT speedup is unavailable. The Cargo release profile used default flags with AES and NEON enabled, which select [PMULL](https://doc.rust-lang.org/stable/core/arch/aarch64/fn.vmull_p64.html). The later `--zero` switch changes input setup only.

The [driver](search/run.py) times a complete in-place transform on one thread. Reset copies occur immediately before each call and outside the timer. Plans, allocation, correctness checks and basis conversion are excluded. Results include dispatch, table reads and writes. The benchmark uses a fixed input at each size, changes the visit order by shuffling each round, and alternates whether the control or candidate runs first within each pair. The OS controls core placement and frequency. No samples were removed. The control's absolute times varied across sessions, so comparisons use adjacent pairs.

The screen used 11 pairs per configuration with shuffle seed 7103. Selection took the top eight, the worst, and each leader by radix, packing, split, traversal and tile. After deduplication this gave 17 candidates. Each retest used a new process per size and seed, 15 pairs, seeds 1901–1903 and a changed size order. The screen and retest contain 26,417 paired observations including controls. This is a finite search over one algorithm and machine. A speedup over the selected control does not establish a world ranking.

## Shift and build sensitivity

The [alternate build driver](search/flags.py) compiled both kyet-field and the standalone search with `rustc -O`. It repeated eight schedules and the control on both the affine coset and the unshifted subspace, at 4,096 and 65,536 points. All [4,860 additional pairs](search/flags.tsv) use fresh processes with three shuffle seeds (4021–4023), 15 pairs each. In this table, times and ratios for 1720 are within each build. In the TSV `zero=1` selects the unshifted subspace.

| Workload | Field and input size | Baseline time | New time | Speedup |
| --- | --- | ---: | ---: | ---: |
| Default, affine | Binary64, 65,536 | 504.000 µs | 393.750 µs | 1.278× |
| Default, zero | Binary64, 65,536 | 502.584 µs | 393.792 µs | 1.278× |
| `-C target-cpu=native`, affine | Binary64, 65,536 | 505.500 µs | 394.042 µs | 1.279× |
| `-C target-cpu=native`, zero | Binary64, 65,536 | 504.125 µs | 394.000 µs | 1.277× |
| `-C target-feature=-aes`, affine | Binary64, 65,536 | 14,411.500 µs | 14,487.958 µs | 0.991× |
| `-C target-feature=-aes`, zero | Binary64, 65,536 | 12,174.792 µs | 12,082.041 µs | 0.993× |

The fused benefit persisted on both PMULL builds. With portable multiplication the paired ratios show a slight regression. Independent time medians can even change the sign, as in the final row. The [portable multiplier](../../crates/field/src/arithmetic.rs) uses operand-dependent window counts and shortcuts. An unshifted domain changes its twiddle inputs. This harness has no explicit transform-level zero shortcut. Disassembly with `otool -tvV` showed PMULL instructions in the default and native builds and none in the portable build.

Each of the three builds passed the direct checks and the complete 1,024-point shifted schedule test. A separate 1,024-point unshifted run checked every candidate in all three builds.

## Reproduction

Run at the workspace root with stable Rust and Python 3.10 or later. Commit `3caad81` contains the driver, scripts, `--zero` option and original field arithmetic. These experiments use a dedicated executable because the parameter search and paired timings require direct control over each sample. The [workspace guide](../../benches/README.md#stable-comparisons-across-revisions) covers revision comparisons with fixed Criterion definitions.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
search=reports/additive-ntt/search
out=$(mktemp -d)
cargo test --locked --release --example ntt_search
cargo build --locked --release --example ntt_search
python3 -B "$search/run.py" "$out"
python3 -B "$search/flags.py" --build --measure "$out"
for variant in default native portable
do
    "target/ntt-search-flags/$variant/search" --zero 10 1 11 > /dev/null
done
python3 -B "$search/verify.py" "$out"
```

The [verifier](search/verify.py) can also recompute the medians in the committed tables and check the Cartesian product of schedules and retest cases. The alternate flag comparison assumes an Apple Silicon host. A fresh screen can select different finalists. To inspect specific schedules without an initial search, run the executable with a log size, odd sample count, shuffle seed and optional numeric IDs.

```sh
python3 -B reports/additive-ntt/search/verify.py reports/additive-ntt/search
target/release/examples/ntt_search 16 15 1901 1330 1720 1722 407
target/release/examples/ntt_search --zero 16 15 1901 1330 1720
```
