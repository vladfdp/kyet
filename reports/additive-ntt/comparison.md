# Comparisons with Plonky3 and Binius64

The [independent Cargo package](../../benches/ntt-compare/Cargo.toml) links the actual upstream transforms and kyet into one executable. Its dependencies stay out of both library crates and the main workspace lockfile.

## Results on Apple M1

Plonky3 was the strongest external implementation for each serial, single-column test on its own Cantor chain in the primary runs. Across the 16 combinations of size, direction and shift per field, kyet's median paired speedup was **1.24× for Binary64** and **1.48× for Binary128**. All 32 cases favored kyet. **No 5× lead over the fastest comparable peer was established.** Eight interleaved Binary64 polynomials consistently favored Plonky3 at the measured revision. On Binius64’s own chain with thin link-time optimization, kyet led Binius64 by 1.142–1.226×.

The primary runs at `3813da7` covered 272 serial and 112 parallel cases. The controls at `341e640` added 160 cases. All 10,880 measured pairs passed exact output comparisons. Counts below select the lowest external median time on each identical ordered domain, keeping the kyet samples paired with that implementation. The ranges use all tested sizes and shifts. Ratios above 1 favor kyet. The median of paired ratios can differ from the ratio of the two separate time medians. A ratio near one can mask substantial variation across samples.

| Serial workload | Binary64 median [range] | Binary128 median [range] | Cases per field |
| --- | ---: | ---: | ---: |
| Cantor, one column, forward and inverse | 1.24 [1.01–1.85] | 1.48 [1.29–1.59] | 16 |
| Bit directions, one column, forward and inverse | 1.62 [1.48–1.93] | 1.62 [1.43–1.90] | 16 |
| Cantor, eight columns, forward and inverse | 0.90 [0.79–0.98] | 1.34 [1.19–1.53] | 8 |
| Bit directions, eight columns, forward and inverse | 0.91 [0.83–0.98] | 1.37 [1.19–1.53] | 8 |
| Fresh Cantor plan, forward, both widths | 1.06 [0.79–1.26] | 1.36 [1.26–1.50] | 12 |
| 4× coefficient padding or evaluation extension | 1.48 [1.19–2.35] | 1.88 [1.42–2.15] | 8 |

### Representative unshifted serial cases

Times in µs include every column. The baseline column identifies the Plonky3 schedule used. The fourfold-encoding rows include allocation.

| Workload | Field and size | External baseline | kyet | Paired speedup |
| --- | --- | ---: | ---: | ---: |
| Cantor forward | Binary64, 65,536 | LCH 418.08 | 392.44 | 1.062× |
| Cantor inverse | Binary64, 65,536 | LCH 401.83 | 326.46 | 1.230× |
| Cantor forward | Binary128, 65,536 | LCH 933.96 | 701.29 | 1.330× |
| Cantor inverse | Binary128, 65,536 | LCH 964.46 | 685.17 | 1.404× |
| Cantor forward | Binary64, 1,048,576 | LCH 9,251.08 | 8,547.02 | 1.082× |
| Cantor forward | Binary128, 1,048,576 | LCH 23,860.04 | 15,897.31 | 1.500× |
| Cantor forward | Binary64, 65,536 × 8 | Basis 2,942.81 | 3,413.00 | 0.861× |
| Cantor forward | Binary128, 65,536 × 8 | Basis 7,134.54 | 5,666.92 | 1.259× |
| Bit directions forward | Binary64, 65,536 | Basis 623.15 | 392.98 | 1.573× |
| Bit directions forward | Binary128, 65,536 | Basis 1,198.98 | 764.15 | 1.625× |
| Padded coefficients | Binary64, 16,384 → 65,536 | LCH 434.81 | 366.94 | 1.188× |
| Extended evaluations | Binary128, 16,384 → 65,536 | LCH 1,175.31 | 697.13 | 1.686× |

### Parallel results

Across 64 paired cases on the Plonky3 Cantor chain, 58 favored kyet. In 42 cases the lower quartile exceeded 1. None had the entire interquartile range below 1. All six median regressions were Binary64. At eight workers the largest Binary64 runs often approached parity. The host has four efficiency cores, and worker placement was uncontrolled.

| Workers | Field | Median [range] over 16 cases | Median > 1 | Lower quartile > 1 |
| ---: | --- | ---: | ---: | ---: |
| 4 | Binary64 | 1.22 [0.95–1.54] | 15 | 11 |
| 4 | Binary128 | 1.48 [1.39–1.70] | 16 | 16 |
| 8 | Binary64 | 1.07 [0.89–1.20] | 11 | 4 |
| 8 | Binary128 | 1.32 [1.04–1.56] | 16 | 11 |

### Same Cantor chain, different compiler settings

The Binius64 control at `341e640` evaluates one Binary128 polynomial on Binius64’s unshifted Cantor chain. Plonky3 uses `BasisNtt<Ghash128>` with precisely those directions. Each build times all three Binius64 packing widths. The fastest Binius64 variant used one lane at every size. Plonky3 was the strongest external implementation under ordinary release. Binius64 was strongest with thin LTO. Times are µs per transform, with a paired kyet time from the fastest thin-LTO peer.

| Rows | Release Binius64 | Release Plonky3 | Thin LTO Binius64 | Thin LTO Plonky3 | Thin LTO kyet | Speedup over fastest with thin LTO |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 256 | 21.95 | 1.97 | 1.71 | 2.10 | 1.39 | 1.226× |
| 4,096 | 566.10 | 47.68 | 37.87 | 51.91 | 32.65 | 1.164× |
| 65,536 | 12,769.38 | 1,049.85 | 829.96 | 1,145.10 | 699.88 | 1.188× |
| 1,048,576 | 260,334.87 | 25,098.35 | 17,551.94 | 25,876.50 | 15,515.77 | 1.142× |

At 65,536 rows the ordinary release build gave 19.662× against Binius64 alone and 1.636× against Plonky3. Thin LTO reduced the Binius64 gap to **1.188×**. The instruction-level explanation is [below](#why-the-large-binius64-ratios-need-a-control). All primary results, including the parallel Binius64 runs, use ordinary release. Extrapolating the large ordinary-release Binius64 ratios to optimized builds would be misleading.

### Tower conversion costs

The supplemental runs at `341e640` repeat all 32 distinct tower workloads for each kyet path. Each cell reports the median paired ratio [minimum–maximum] against the fastest of Plonky3’s two strategies. Both conversions count. A single tower polynomial uses one additional n-element scratch slice. The new defaults close much of the original gap. Tower128 still trails in 14 of 16 cases. Its two faster cases were the million-row inverses at zero and nonzero shift. There was no consistent advantage to switching to input-indexed tables.

| kyet conversion method | Tower64 | Tower128 |
| --- | ---: | ---: |
| Scalar fixed column scan, `3813da7` | 0.406 [0.393–0.463] | 0.289 [0.228–0.364] |
| Default NEON register shuffles, `341e640` | 1.338 [1.179–1.602] | 0.958 [0.908–1.044] |
| Public values only, `341e640` | 1.341 [1.180–1.661] | 0.949 [0.856–1.045] |

For the unshifted 65,536-point forward transform, the default Tower64 path measured 625.50 µs against Plonky3's 762.19 µs. Default Tower128 took 1,707.92 µs against 1,621.85 µs. In the earlier build the corresponding kyet times were 1,910.69 and 5,395.33 µs. The two kyet revisions ran in separate windows, so those cross-revision times are descriptive.

### Full tables

| Suite | Raw ascending | Raw descending | Every pair of implementations | Lowest external median per workload |
| --- | --- | --- | --- | --- |
| Serial | [Pass A](comparison/serial-a.tsv) | [Pass B](comparison/serial-b.tsv) | [272 cases](comparison/serial-summary.tsv) | [172 rows](comparison/serial-best.tsv) |
| Parallel | [Pass A](comparison/parallel-a.tsv) | [Pass B](comparison/parallel-b.tsv) | [112 cases](comparison/parallel-summary.tsv) | [72 rows](comparison/parallel-best.tsv) |
| NEON tower conversions | [Pass A](comparison/tower-only-a.tsv) | [Pass B](comparison/tower-only-b.tsv) | [64 cases](comparison/tower-only-summary.tsv) | [32 rows](comparison/tower-only-best.tsv) |
| Public tower conversions | [Pass A](comparison/tower-public-a.tsv) | [Pass B](comparison/tower-public-b.tsv) | [64 cases](comparison/tower-public-summary.tsv) | [32 rows](comparison/tower-public-best.tsv) |
| Binius domain, release | [Pass A](comparison/binius-control-a.tsv) | [Pass B](comparison/binius-control-b.tsv) | [16 cases](comparison/binius-control-summary.tsv) | [4 rows](comparison/binius-control-best.tsv) |
| Binius domain, thin LTO | [Pass A](comparison/binius-thin-a.tsv) | [Pass B](comparison/binius-thin-b.tsv) | [16 cases](comparison/binius-thin-summary.tsv) | [4 rows](comparison/binius-thin-best.tsv) |

I independently recalculated the medians and quartiles from the raw rows and checked the selected baselines. When each pass is summarized separately, the two passes agreed on the direction of the paired speedup in 172 of 172 serial rows and 63 of 72 parallel rows, using the same peer selections in both passes. The two passes agreed on 32 of 32 NEON tower rows, 30 of 32 public tower rows and all eight Binius domain control rows.

The primary tables also cover the original tower conversions and Binius64’s distinct Cantor chain. The controls revisit those cases. A `best` file ranks the peers included in that suite alone.

## Scope of the comparison

Each timed pair computes the same mathematical map on the same input words. The [harness](../../benches/ntt-compare/src/main.rs) checks every output word after a single transform before sampling, then again after each warm-up and timed group. This checks the ordering, normalization, shift, packing and inverse on the sampled inputs. The tower cases include coordinate changes. All comparisons use the natural output order. SplitMix64 supplies deterministic inputs. The nonzero shift is `0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348`, truncated to the field width.

| Label | External API | Corresponding kyet work |
| --- | --- | --- |
| `p3-lch` | `LchNtt<Poly64>` or `LchNtt<Ghash128>` | `cantor` on the Plonky3 directions, same affine shift |
| `p3-cantor` | `BasisNtt::new` with the same Cantor directions | Same `cantor` plan as the first row |
| `p3-bits` | `BasisNtt::new` with polynomial coordinate bits | `new` with direction i equal to the field word `1 << i` |
| `p3-tower-lch` | `LchNtt<BinaryField64>` or `LchNtt<BinaryField128>` in tower coordinates | `forward_tower` or `inverse_tower` with reusable binary scratch |
| `p3-tower-poly` | Polynomial-coordinate computation with tower input and output, detailed below | Same tower API and scratch |
| `binius64-{1,2,4}x` | `NeighborsLastSingleThread` or `NeighborsLastMultiThread`, `GaoMateerPreExpanded` and 1, 2 or 4 packed GHASH elements | `new` on the exact ordered directions read from Binius64, zero shift, one Binary128 polynomial |
| `p3-binius` | `BasisNtt<Ghash128>` on the exact ordered Binius64 directions | `new` on those directions, zero shift, one Binary128 polynomial |
| `p3-tower-{lch,poly}-public` | Same tower peers as above | `forward_tower_public` or `inverse_tower_public` |
| `binius64-p3-{1,2,4}x` | Same packed implementations with `GenericPreExpanded` on Plonky3’s exact ordered basis | Same `cantor` plan as the first row, zero shift, one Binary128 polynomial |

`Poly64` and `Ghash128` use the same bit order and reduction polynomials as Binary64 and Binary128. The harness independently compares kyet’s generated Cantor directions to Plonky3’s. Plonky3 starts at one, chooses a solution of βᵢ² + βᵢ = βᵢ₋₁ with low bit clear in its tower, then applies the field isomorphism. The direction at index 63 in Poly64 is `0xc517e9c6e21daf4c`. Index 127 in Ghash128 is `0x2290948ea63c1979f88dad559b9fe35a`. [Cantor roots](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/cantor.rs#L264-L299) · [Poly64](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/poly64.rs#L29-L69) · [Ghash128](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/ghash.rs#L61-L94)

Binius64 chooses a different Cantor chain, starting from the trace-one word `1 << 121` in its GHASH field. Its optimized routines expose the forward transform. The pinned inverse methods are placeholders. We compare all three packing widths from its benchmark on the forward map with no skipped layers. The second set of Binius64 cases uses the [explicit subspace constructor](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L98-L145) on Plonky3’s directions and retains a separate table per stage totaling n−1 twiddles. This makes a direct ranking possible on the same ordered domain. [GHASH field](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/fields/ghash.rs#L23-L31) · [Basis construction](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L166-L223) · [Packed benchmarks](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/benches/ntt.rs#L200-L215) · [Optimized methods](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L552-L735)

### Tower inputs and outputs

Tower tests use the same coefficient bits, the same native tower shift and the same tower directions in each pair. The [tower harness](../../benches/ntt-compare/src/tower.rs) checks every mapped direction. kyet converts to polynomial coordinates, runs the transform and converts back. The default methods use fixed memory access patterns in these maps. The plan and an additional n-element scratch buffer are reusable. At 2²⁰ entries scratch alone is 8 MiB for Tower64 or 16 MiB for Tower128. The timed interval includes **both** conversions.

Plonky3's [own tower path](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/butterfly/mod.rs#L215-L309) can use small-subfield byte maps. Its 128-bit path can switch to GHASH coordinates. We also try [PolyBasisNtt](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/poly/mod.rs#L17-L93), which incorporates the 128-bit changes of basis into the first and last touches of the data. At 64 bits, `p3-tower-poly` is a composition in our harness of Plonky3’s [public conversions](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/poly64.rs#L346-L359), reusable scratch and its Poly64 LCH transform. These conversions can index memory by input value. The comparison measures speed on public test data and gives no constant-time guarantee.

### Which operations access memory using the input?

- Direct Poly64 and GHASH butterfly multiplication on this target uses register arithmetic. Plonky3 documents [Poly64’s arithmetic](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/poly64.rs#L59-L63) and [GHASH’s exceptions](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/ghash.rs#L75-L85). GHASH inversion in explicit-basis setup may index by the domain parameters. Binius64's [forward kernel](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L90-L110) indexes the twiddle table using layer and block. The inspected [AArch64 multiplication](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/aarch64/arithmetic/ghash.rs#L161-L184) uses PMULL. I found no coefficient-indexed memory lookup in those directly timed polynomial-basis butterfly operations.
- Plonky3’s [tower conversion maps](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/clmul/basis.rs#L321-L378) index memory by operand bytes. This includes the composed 64-bit path and the 128-bit [fused conversion path](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/poly/stages.rs#L107-L152). Its native tower LCH strategy depends on twiddle size and transform dimensions. The [NEON one-byte multiplier](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/butterfly/subfield/neon.rs#L107-L137) uses lookup indices inside registers, while a conversion to polynomial coordinates can require byte-indexed memory.
- kyet's default tower transform at `3813da7` scans basis columns. At `341e640` the [NEON conversion](../../crates/field/src/conversions/bulk/neon.rs) instead transposes sixteen elements into byte planes. An input nibble selects a byte in a register. Memory loads depend on the input and output byte positions only. Each direction has 2 KiB of static tables at 64 bits or 8 KiB at 128 bits. The [public variants](../../crates/polynomial/src/additive/tower.rs) explicitly index memory by operand byte. Use them only when coefficients and evaluations are public.

These observations describe source and generated instructions on this machine. They do not certify constant-time behavior.

### Why the large Binius64 ratios need a control

The unmodified Binius64 [workspace release profile](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/Cargo.toml#L13-L23) requests thin link-time optimization (LTO). That workspace profile does not apply when the crate is linked as a dependency in our standalone Cargo package. Plonky3 also has an [optional optimized profile](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/Cargo.toml#L188-L196) with thin LTO and a single codegen unit. We compared standard release with `CARGO_PROFILE_RELEASE_LTO=thin` applied to the entire harness. All other profile options stayed at release defaults. The control uses exactly the Binius64 Cantor directions for both Plonky3 and kyet.

On the M1, `otool -tvV` showed that the single-lane `forward_depth_first` specialization for `GaoMateerPreExpanded` in the original executable retained six PMULL instructions per nonzero-twiddle product and eight out-of-line helper calls. Four calls were for [NEON lane reinterpretation](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/aarch64/m128.rs#L94-L112) and four for [XOR assignment](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/aarch64/m128.rs#L276-L290). The compiler can fold equivalent reinterpretation functions into one symbol. Thin LTO removed all eight calls at each of the two static multiply sites while retaining the twelve PMULL instructions in total. The full-program build also changes code generation elsewhere, so the timings cannot isolate an exact cost per helper call.

## Timing boundaries

- `forward` evaluates normalized novel-basis coefficients and `inverse` recovers them from evaluations. Both use a reusable plan. With width 8 each row holds eight polynomials at the same index, and the reported time covers all eight columns. Pairs start with identical input buffers cloned outside the timer. The implementations own any internal setup or scratch required by a call.
- `fresh-forward` also constructs and drops kyet's Cantor plan on **every** call. Plonky3's `LchNtt` is a zero-sized handle and builds its twiddle increments inside every transform. This case measures the cost of using a domain once. It compares with the LCH handle only.
- `padded-4x` starts with borrowed novel-basis coefficients of length n/4 and produces n evaluations on the unshifted domain. Both allocate the output. Plonky3 uses `ntt_batch_borrowed` and kyet writes into a freshly zeroed vector through `forward_padded`.
- `extend-4x` starts with borrowed **evaluations** of length n/4, interpolates, and returns n evaluations. Plonky3 consumes the message, so its work includes a clone. Both pay for output allocation. Each allocation case drops the preceding output inside its group and retains the last output for comparison.
- A group repeats the transform `max(1, 65536 / (n × width))` times. In-place calls feed the previous output directly to the next call. The two encoding cases always read the same borrowed input. Each pass has one warm-up pair and 10 measured pairs per case. The second pass reverses the order of sizes and the first implementation timed within each pair. The [jq reducer](../../benches/ntt-compare/summary.jq) requires the full case count and both orders for every pair. It reports the per-transform median times and the median **paired** ratio external/kyet. Q1 and Q3 are the medians of the lower and upper ten ratios. All samples count, including interruptions. Differences close to one need caution.
- Parallel cases use four or eight workers in the same dedicated Rayon pool for both implementations. Pool creation, input setup, packing and result comparison are outside the timer. Scheduling and synchronization inside each call count. Binius64 gets one share per worker. Serial comparisons use a separate build with the kyet and Plonky3 parallel features disabled.

## What changes between implementations

| Implementation | Twiddles and memory schedule |
| --- | --- |
| [kyet](../../crates/polynomial/src/additive/kernel.rs) | Stores m offsets and m(m−1)/2 increments. Two-stage groups use four quarters of a buffer. Scalar transforms finish with eight-point leaves. A tile holds up to 4,096 field elements for single columns. The general basis also holds sparse divisors, while Cantor plans omit them. |
| [Plonky3 LCH](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/twiddles.rs) | Stores m coset offsets and m−1 increments for n = 2ᵐ. The Cantor identity makes increments independent of the stage. Its [scheduler](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/schedule.rs) can gather and scatter upper passes through staging tiles. On non-x86 it assumes a [256 KiB private budget and 2 MiB shared budget](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/cache.rs#L25-L39). |
| [Plonky3 explicit basis](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/basis.rs#L238-L307) | Retains a triangular table of normalized basis values plus shift and computes subset sums as needed. Its [Poly64 NEON path](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/butterfly/poly64/neon.rs) fuses triples of stages with paired lanes, three PMULL operations per product and conditional XOR3. Its explicit-basis stage scheduling is serial. |
| [Binius64](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L24-L126) | Switches from depth-first recursion to breadth-first passes at 1,024 entries. The [expanded context](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L282-L328) reserves n field elements and fills n/2 twiddles shared across stages. Its AArch64 implementation has a [native 128-bit path and portable wider packings](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/mod.rs#L27-L43). |

## Machine and build

The runs used an Apple M1 with four performance and four efficiency cores, 8 GiB of unified memory and macOS 26.6.2. Rust 1.100.1 (`20ddd0171`, LLVM 23.1.5) enabled AES, NEON and SHA3 by default on `aarch64-apple-darwin`. There was no core pinning or frequency lock. A four-worker pool need not land entirely on the performance cores.

Both primary executables were built from [kyet 3813da7](https://github.com/vladfdp/kyet/commit/3813da76f7cea0848fdf27710bd39748f5db42fd) before the measurement window. The same executable ran both orders in each mode. The build checked for modifications to both libraries and this harness before and after compilation. The SHA-256 digests identify the local binaries. Build paths and toolchain details can change them.

| Mode | SHA-256 |
| --- | --- |
| Serial | `3db198aef72131aa560ae5d339c4a7d1bef809d48084e5c60c14aaf720891b04` |
| Parallel | `3edf47375f95835033614f3aaaf8ab374dc46a61488213cd45ccdbce7188bbd5` |

## Reproduction

At kyet revision `3813da76f7cea0848fdf27710bd39748f5db42fd`, run at the repository root with Rust 1.100.1, the release profile, default target features and unset `RUSTFLAGS` and `CARGO_ENCODED_RUSTFLAGS`. The checked-in Cargo lockfile pins Plonky3 `0d803737b681774186cd283b1fd2d8e493655c82` and Binius64 `caaaf3428591e5dffb49e71535fd511b89d848ce`. The initial fetch requires network access. The ordinary workspace suite does not fetch these sources.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
manifest=benches/ntt-compare/Cargo.toml
run_dir=$(mktemp -d)
cargo +1.100.1 fetch --manifest-path "$manifest" --locked
for mode in serial parallel; do
    set --
    if [ "$mode" = parallel ]; then set -- --features parallel; fi
    cargo +1.100.1 build --release --offline --locked --manifest-path "$manifest" "$@"
    binary=benches/ntt-compare/target/release/kyet-ntt-compare
    "$binary" --check
    "$binary" > "$run_dir/$mode-a.tsv"
    "$binary" --reverse > "$run_dir/$mode-b.tsv"
    jq -nRrf benches/ntt-compare/summary.jq "$run_dir/$mode-a.tsv" "$run_dir/$mode-b.tsv" \
      > "$run_dir/$mode-summary.tsv"
    jq --arg best yes -nRrf benches/ntt-compare/summary.jq "$run_dir/$mode-a.tsv" "$run_dir/$mode-b.tsv" \
      > "$run_dir/$mode-best.tsv"
done
printf 'Tables in %s\n' "$run_dir"
```

This comparison has its own sampler because the workspace's starting revision had no additive NTT benchmark and the external packages require separate dependencies. The regular Criterion recorder remains useful for comparing kyet revisions with identical benchmark definitions. The same-host comparisons here measure public transform calls across libraries.

### Reproducing the controls

The controls use a clean source archive of [kyet 341e640](https://github.com/vladfdp/kyet/commit/341e640961bd2ef26ce75a494467f9f17face9b5) containing `Cargo.toml`, `Cargo.lock`, `crates` and `benches/ntt-compare`. The two builds each compiled both kyet packages at this revision. Use the same environment and toolchain described above. At that revision or in its extracted archive, run the following from the source root.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_LTO
manifest=benches/ntt-compare/Cargo.toml
run_dir=$(mktemp -d)
cargo +1.100.1 fetch --manifest-path "$manifest" --locked
binary=benches/ntt-compare/target/release/kyet-ntt-compare
cargo +1.100.1 build --release --offline --locked --manifest-path "$manifest"
cp "$binary" "$run_dir/controls"
CARGO_PROFILE_RELEASE_LTO=thin cargo +1.100.1 build --release --offline --locked --manifest-path "$manifest"
cp "$binary" "$run_dir/thin"
for mode in tower-only tower-public binius-thin binius-control; do
    binary="$run_dir/controls"
    arg="--$mode"
    if [ "$mode" = binius-thin ]; then
        arg=--binius-control
        binary="$run_dir/thin"
    fi
    "$binary" "$arg" --check
    "$binary" "$arg" > "$run_dir/$mode-a.tsv"
    "$binary" "$arg" --reverse > "$run_dir/$mode-b.tsv"
    jq -nRrf benches/ntt-compare/summary.jq "$run_dir/$mode-a.tsv" "$run_dir/$mode-b.tsv" \
      > "$run_dir/$mode-summary.tsv"
    jq --arg best yes -nRrf benches/ntt-compare/summary.jq "$run_dir/$mode-a.tsv" "$run_dir/$mode-b.tsv" \
      > "$run_dir/$mode-best.tsv"
done
printf 'Tables and executables in %s\n' "$run_dir"
```

The standalone harness passed `cargo fmt --all -- --check`. Release Clippy passed with `-D warnings` in both serial and parallel configurations. Formatting an extracted source tree also needs `benches/common` from the same commit.

Local SHA-256 digests for the release control and thin-LTO executables were `b5756527bb72f8f514be010b4c72a70456ac1bce2b778d2825542ad3137a49b1` and `2bfdd49e9c295ad4ac1720fb9cf97c82b0b5691069230ad4553ff3cdff2f1c8b`.

## Mathematical and implementation references

The distinction between two different input bases matters for the timings. A polynomial already expressed in the normalized novel basis needs only a butterfly network. A monomial polynomial requires either a change of basis or an algorithm that integrates the change into the traversal. Comparing these input conventions directly would conflate conversion with evaluation.

| Source inspected | Consequence for the comparison |
| --- | --- |
| [Lin, Chung and Han, §§II–III](https://arxiv.org/pdf/1404.3458#page=2) and [Lin et al., §§II–IV](https://arxiv.org/pdf/1503.05761#page=2) | The first paper's equation (6) divides each selected vanishing polynomial by its value on the next basis vector. The later paper also discusses a monic convention. The two coincide when those values equal one. Non-Cantor cases test the distinction. |
| [Gao and Mateer](https://www.math.clemson.edu/~sgao/papers/GM10.pdf) and [Samanta, Badakhshan and Gong, Algorithm 4](https://arxiv.org/pdf/2608.20855#page=16) | Taylor expansion permits monomial input. With a Cantor chain, splitting the dimension at a power of two makes the relevant vanishing polynomial a binomial. The later paper's [C implementation](https://github.com/mtbadakhshan/additive-fft/blob/484011a38a9bd5dd79528f7ea57a648811db3a4a/C/dyadic/dyadic_fft.c) uses x86 vector types and a tuned Taylor block size. Its published x86 times are outside these M1 comparisons. |
| [Coxon §3.5](https://arxiv.org/pdf/1807.07785#page=31) | The iterative Taylor expansion and its inverse use powers of a binomial. In [kyet's Cantor conversion](../../crates/polynomial/src/additive/monomial.rs) each set bit of stage i costs exactly n/2 field additions. The total is (n/2) times the sum of the bit counts of i from 0 to m−1, or n·m·log₂(m)/4 for power-of-two m. This cost is outside an already normalized transform. |
| [CompPoly affine transform](https://github.com/Verified-zkEVM/CompPoly/blob/565d0759ea4a8e6541f833fa170937f22390bf00/CompPoly/Fields/Binary/AdditiveNTT/Coset.lean#L628-L684) and [Cantor identity](https://github.com/Verified-zkEVM/CompPoly/blob/565d0759ea4a8e6541f833fa170937f22390bf00/CompPoly/Fields/Binary/AdditiveNTT/Coset.lean#L311-L350) | `network_ntt`, `inetwork_ntt` and `ntt_pad` describe forward, inverse and zero padding. `twiddle_cantor` explains why one increment table can serve every stage. The [array implementation](https://github.com/Verified-zkEVM/CompPoly/blob/565d0759ea4a8e6541f833fa170937f22390bf00/CompPoly/Fields/Binary/AdditiveNTT/Executable.lean#L211-L302) explicitly computes stage twiddle tables. |
| [ArkLib Binary Basefold](https://github.com/Verified-zkEVM/ArkLib/blob/5ef00c63169a9e5a51afcc72930b8eefc8a1a5cc/ArkLib/ProofSystem/Binius/BinaryBasefold/Domain.lean#L81-L140) | `normalizedVanishing_eq_normalized` and the vanishing recurrence match the same subspaces. This is specification evidence. The Rust implementation and upstream libraries have no Lean proof here. |
| [Earlier Binius packed stages](https://github.com/IrreducibleOSS/binius/blob/47675e19c86c0fb676f75437073a77af8e337938/crates/ntt/src/single_threaded.rs#L215-L245) and [twiddle storage](https://github.com/IrreducibleOSS/binius/blob/47675e19c86c0fb676f75437073a77af8e337938/crates/ntt/src/twiddle.rs#L86-L194) | When a butterfly spans less than a packed word, interleaving lanes exposes the pairs and allows distinct twiddles per lane. Its full-table and incremental choices motivate keeping setup and transform timings separate. |
| [libiop affine FFT](https://github.com/scipr-lab/libiop/blob/a2ed2ec2f3e85f29b6035951553b02cb737c817a/libiop/algebra/fft.tcc#L37-L151) | This route copies and pads ordinary coefficients, applies twists, changes radix and evaluates recursively. Its public input and allocation contract differs from a reusable novel-basis transform. |
| [Chen et al., §§3–4](https://arxiv.org/pdf/1708.09746#page=10) and [BitPolyMul](https://github.com/fast-crypto-lab/bitpolymul/blob/c13769d3d6bd656d81c7f333a09523fd606543ae/Makefile#L1-L15) | Tower coordinates can turn a subfield twiddle into a vector of small products. The corresponding implementation targets AVX2 and PCLMUL. A general shift can lift the twiddle outside the small subfield. Testing both shifts matters. |
| [Frobenius additive FFT](https://arxiv.org/pdf/1802.03932#page=4) | Recovering conjugate values by Frobenius relies on coefficients fixed by that map. The random full-field coefficients here do not have that guarantee. |
| [reed-solomon-simd NEON](https://github.com/AndersTrier/reed-solomon-simd/blob/df1b4fee7f28e2ea9b02e05169b7b93150fdf932/src/engine/engine_neon.rs#L112-L163) and [Leopard](https://github.com/catid/leopard/blob/1f9ef7773a4887b947747a8e2561dbdf5776e5f8/README.md) | Byte-table vector lookups and truncated transforms are useful for shard encoders. Their small-field layouts and parity targets measure different work from a dense Binary64 or Binary128 transform. |

Further library documentation suggests useful follow-ups. [Ligerito VEIL 0.9.0](https://docs.rs/ligerito-veil/0.9.0/ligerito_veil/ntt/struct.AdditiveNtt.html) offers forward evaluation on GHASH polynomial bit directions, close to the `p3-bits` forward workload. [Hekate 0.12.1](https://docs.rs/crate/hekate-math/0.12.1/source/README.md) starts its tower at the AES byte field and uses a different sequence of extension polynomials. An exact native tower comparison would require a compatible coordinate map. [butterfly-fft 1.0.0](https://docs.rs/butterfly-fft/1.0.0/butterfly_fft/kernel/index.html) documents AArch64 kernels for 8- and 16-bit butterflies. These three libraries were reviewed through documentation only. Only Plonky3 and Binius64 contributed measured external runtimes.
