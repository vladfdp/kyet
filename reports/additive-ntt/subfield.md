# Full-width Cantor transforms through small subfields

The [standalone experiment](../../crates/polynomial/examples/ntt_subfield.rs) computes complete forward transforms on arbitrary Binary64 and Binary128 coefficients or the corresponding native Tower64 and Tower128 coordinates. A tower word contains one whole field element. A separate batch dimension, when present, interleaves multiple polynomials at each index.

**Use native tower data for this path.** On the M1, the fastest experimental method beat kyet’s mapped single-polynomial forward transform by 5.32–8.22× for Tower64 and 8.52–12.98× for Tower128 on unshifted Cantor domains of 16–256 points. At 1,048,576 points the gains fell to 1.35× and 1.87×. Starting in polynomial-basis coordinates lost time in every tested case. These are warm comparisons against kyet’s own baseline. The [external comparisons](challenge/) include stronger controls.

## Where the savings come from

Let β₀ = 1 and βᵢ₊₁² + βᵢ₊₁ = βᵢ be the same ordered Cantor chain used by the library. Write L(x) = x² + x. The normalized subspace factor at level i is L iterated i times. For d a power of two, L iterated d times sends x to x^(2ᵈ) + x. Thus β₀ through β_{d−1} lie in the degree-d subfield. The [general transform derivation](algorithm.md) gives the normalization. The [Cantor shift identity in CompPoly](https://github.com/Verified-zkEVM/CompPoly/blob/565d0759ea4a8e6541f833fa170937f22390bf00/CompPoly/Fields/Binary/AdditiveNTT/Coset.lean#L311-L350) explains the common factor list.

For 2ᵐ points, level i has 2^(m−i−1) blocks. The factor at block j is L iterated i times on the shift plus βₖ₊₁ for each set bit k in j. At zero shift the first eight levels need only Tower8 factors, the next eight at most Tower16 and the next sixteen at most Tower32. The experiment caps m at 24. A shift inside the same subfield preserves the bound. Otherwise the [plan](../../crates/polynomial/examples/ntt_subfield/kernel.rs) checks the actual shifted offset at each level in tower coordinates. It uses polynomial-basis arithmetic for the suffix outside the selected subfield. Arbitrary dense input coefficients are allowed because only the factors need to belong to the subfield.

The [tower coordinates](../../crates/field/src/tower.rs) are nested. A degree-eight factor multiplies every byte of a full tower word independently. For a degree-sixteen factor u + vZ with Z² = 1 + zZ, a pair of bytes (p,q) becomes (up + vq, vp + (u+zv)q). In degree 32 the same matrix identity applies to two halves over Tower16. The [NEON code](../../crates/polynomial/examples/ntt_subfield/neon.rs) expands that matrix again to four byte positions. A diagonal term and three permutations, indexed by XOR of the byte position with 1, 2 and 3, produce the four contributions to each output byte. The low seven block-index bits affect only the constant byte. The remaining matrix terms can be shared across groups of 128 blocks.

Each byte product uses the two 16-entry register tables described in the [small-field study](small.md). TBL2 and TBL4 can select different maps at different byte positions. The memory indices depend on the public transform domain. Coefficient nibbles select register lanes. No path makes a constant-time guarantee. This experiment builds on [Plank et al., §§6–7](https://web.eecs.utk.edu/~jplank/plank/papers/FAST-2013-GF.pdf#page=5), [Arm's table lookup operations](https://arm-software.github.io/acle/neon_intrinsics/advsimd.html) and the [Plonky3 subfield path](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/butterfly/subfield/neon.rs).

## Alternatives

| Method | Change |
| --- | --- |
| Native | Staged polynomial arithmetic, with both coordinate maps for tower input. This is an experimental control. Every reported speedup uses the separate library baseline. |
| Byte | Only factors in Tower8 use byte shuffles. |
| Packed | Add degree-sixteen factors using a packed two-table lookup and a swap. |
| Split | Separate adjacent byte positions with LD2 and ST2 where a complete 32-byte group fits. |
| Extended | Also use the 4 × 4 byte matrix for degree-32 factors. |
| Tile | Process the lower layers on a tile targeting 32 KiB. |
| Fused | Combine two adjacent byte stages in registers. |
| Dual | Also combine two adjacent degree-sixteen stages. |
| Static | Add the varying byte product separately from a shared degree-32 matrix correction. |
| Short | Specialize half-blocks of 8, 16, 32 and 64 bytes. |
| Paired | Process two distinct final 64-bit butterflies together. |
| Masked | Try a separate odd-byte correction in short degree-sixteen rows. |
| Fast | Prepack triples for the zero-offset byte levels and specialize the final lane exchange. |

These switches overlap. Static branches from Dual. Short branches from Dual, Paired from Short, and Masked and Fast from Paired. Some schedules coincide when the input never uses the changed case. In the Fast path, block j in a two-level pass reads the factors indexed by j, 2j and 2j+1. The first two factors in the first block vanish. The final Tower64 pass loads two pairs of coefficients, computes the parent butterflies, unzips their two lanes, applies the different child maps and stores the interleaved answers.

## Timing protocol

The [driver](../../crates/polynomial/examples/ntt_subfield/measure.rs) compares with the compact plan in kyet at [791c15e](https://github.com/vladfdp/kyet/commit/791c15e1dd7c7bfa94a9244b05356d19c3831711). Both sides run in the same process, single-threaded, on an Apple M1 with 8 GiB, macOS 26.6.2, Rust 1.92.0 and LLVM 21.1.3. The release build uses the default target features. Core selection and clock frequency were uncontrolled.

The baseline for binary inputs is `forward` or `forward_batch`. For one tower polynomial the baseline is `forward_tower`. For a tower batch it maps both ways around `forward_batch`. Each method pays for all coordinate changes within the timed call. The candidate starts in tower coordinates when subfield levels exist and finishes in binary coordinates when it needs a wide suffix. The caller receives results in its original representation. A tower input with no wide suffix needs no conversion. A binary input with any tower levels pays for both maps.

The shifts Zero, Byte, Word and Full use zero, tower words 0xa7 and 0xb6a7, and binary word 0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348 truncated to the field width. A deterministic xorshift64 stream supplies full-width coefficients, with zero and all ones at the beginning and single-bit words in the larger cases. The benchmark checks the whole output once before measuring, then after every measured pair. Each group starts on a fresh warm copy. It repeats max(1, floor(8192/(n × width))) calls in place, feeding outputs to the next call. Plan construction, scratch allocation, copying the initial input and output checks stay outside the timer.

Two runs reverse case order within each width and alternate which implementation runs first. The reports combine 11 pairs from each run. Each time is the median per transform after division by the group count. Speedup is the median of baseline time divided by candidate time in each pair. The quartiles are the medians of the lower and upper 11 ratios. No samples are removed.

## Results of the experiment

[All 470 cases](subfield/summary.tsv) retain the paired quartiles. The [eight raw files](subfield/) contain 10,340 measured pairs. The separate release test also compared 2,400 combinations across two fields, five sizes including the singleton, three widths, four shifts, ten methods and two coordinate systems. It uses the library as the reference. The production tests additionally check the order against known linear-polynomial values.

Fast had the highest measured median ratio in all 22 unshifted, width-one tower cases. Times below are nanoseconds per transform. The baseline uses kyet’s two ordinary coordinate maps and binary arithmetic. Both sides start and finish with the same tower words.

| Points | Tower64 baseline | Fast | Ratio | Tower128 baseline | Fast | Ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 142.78 | 17.33 | 8.22× | 237.55 | 18.23 | 12.98× |
| 32 | 209.15 | 25.80 | 8.15× | 443.93 | 36.78 | 12.07× |
| 64 | 359.05 | 49.81 | 7.22× | 912.92 | 82.20 | 11.15× |
| 128 | 690.75 | 116.86 | 5.92× | 1,858.40 | 203.45 | 9.12× |
| 256 | 1,334.64 | 251.31 | 5.32× | 3,867.17 | 451.17 | 8.52× |
| 512 | 2,720.06 | 738.28 | 3.70× | 7,886.72 | 1,216.16 | 6.49× |
| 1,024 | 5,585.94 | 1,789.06 | 3.13× | 16,338.56 | 2,929.69 | 5.58× |
| 2,048 | 11,609.50 | 4,078.13 | 2.85× | 33,604.13 | 7,885.38 | 4.28× |
| 4,096 | 24,083.25 | 10,177 | 2.36× | 70,729.25 | 17,458.50 | 4.07× |
| 65,536 | 458,479.50 | 241,666.50 | 1.90× | 1,291,979 | 433,854 | 2.98× |
| 1,048,576 | 8,655,583.50 | 6,400,479.50 | 1.35× | 24,040,500 | 12,886,709 | 1.87× |

A separate [byte-coordinate control](challenge/bytes-best.tsv) adapts Binius64’s Rijndael kernels with both required maps. Against those controls the measured subfield ratios at 16–256 points ranged from 2.46× through 4.41× over four build profiles. At 512 points [one thin-LTO profile](challenge/tower-best.tsv) reached 5.06× for Tower64 and 5.26× for Tower128 against the available peers. Comparing the [lowest medians across profiles](challenge/tower-minima.tsv) gave 4.73× and 4.70×. The latter ratios are unpaired. The 5× result for this experimental kernel depends on the workload, baseline and build.

### Which changes mattered

Each entry is the paired ratio against the same library algorithm for a single unshifted tower polynomial. Column labels give tower degree and log₂ of the point count. Ratios below one indicate regressions.

| Method | 64, 8 | 64, 16 | 64, 20 | 128, 8 | 128, 16 | 128, 20 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Native | 0.679 | 0.600 | 0.570 | 0.881 | 0.847 | 0.807 |
| Byte | 2.877 | 0.779 | 0.714 | 5.308 | 0.955 | 0.894 |
| Packed | 2.879 | 1.434 | 0.823 | 5.301 | 2.278 | 0.903 |
| Split | 2.880 | 1.492 | 0.865 | 5.305 | 2.429 | 0.937 |
| Extended | 2.880 | 1.493 | 0.983 | 5.305 | 2.424 | 1.518 |
| Tile | 2.878 | 1.631 | 1.016 | 5.301 | 2.635 | 1.577 |
| Fused | 2.858 | 1.661 | 1.050 | 5.814 | 2.683 | 1.639 |
| Dual | 2.858 | 1.646 | 1.068 | 5.807 | 2.686 | 1.676 |
| Static | 2.857 | 1.644 | 0.951 | 5.808 | 2.687 | 1.527 |
| Short | 3.197 | 1.773 | 1.228 | 5.808 | 2.834 | 1.802 |
| Paired | 3.084 | 1.844 | 1.321 | 5.804 | 2.834 | 1.802 |
| Masked | 3.083 | 1.830 | 1.322 | 5.805 | 2.804 | 1.799 |
| Fast | 5.316 | 1.896 | 1.352 | 8.521 | 2.975 | 1.865 |

At 256 points the prepacked triples and fixed quarter lengths account for the largest late improvement. At 65,536 points keeping all factors within the degree-sixteen kernel eliminates two conversions. At 1,048,576 points four degree-32 layers are necessary. Static sharing across a run of 128 blocks was slower than Dual in that case. These observations apply to the tested schedules. The benchmark does not identify a unique cause for each timing change.

### Representation, shifts and batches

Fast won 62 of 70 tower comparisons. All eight losses used the Full shift. For the two Full words, L iterated 51 times is nonzero. Even the shift after 19 applications of L lies outside the kernel of L iterated 32 times, so none of the levels through dimension 20 use the small-subfield kernels. The remaining experimental polynomial schedule is slower than the library. Byte and Word shifts still admit subfield multiplication. At 256 points and width one, a Byte shift gave 3.23× and 5.99× for Tower64 and Tower128. A Word shift gave 2.02× and 3.44×.

**All 112 binary-coordinate comparisons regressed**, including all 56 with Fast. Their best Fast ratio was 0.826×. Conversion dominates some cases even though the transformed arithmetic is cheaper in tower coordinates. The table gives selected full-call times in microseconds, including both maps where needed. Width eight means eight independent polynomials per call.

| Coordinates | Points | Width | Shift | Baseline µs | Fast µs | Ratio |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Tower64 | 256 | 8 | Zero | 9.896 | 1.969 | 5.04× |
| Tower128 | 256 | 8 | Zero | 29.636 | 3.760 | 7.88× |
| Binary64 | 256 | 8 | Zero | 3.724 | 8.146 | 0.46× |
| Binary128 | 256 | 8 | Zero | 7.401 | 26.021 | 0.28× |
| Tower64 | 65,536 | 1 | Full | 484.396 | 777.230 | 0.62× |
| Tower128 | 65,536 | 1 | Full | 1,339.834 | 1,517.125 | 0.88× |
| Binary64 | 65,536 | 1 | Zero | 279.250 | 433.230 | 0.65× |
| Binary128 | 65,536 | 1 | Zero | 569.854 | 1,152.605 | 0.49× |
| Binary64 | 1,048,576 | 1 | Zero | 5,803.438 | 9,742.104 | 0.60× |
| Binary128 | 1,048,576 | 1 | Zero | 11,877.730 | 24,199.188 | 0.49× |

## Storage and passes

The input and output share one buffer of S = n × width × word size bytes. The general experimental plan reserves a further S bytes of tower storage whenever a tower stage exists and S bytes of binary storage whenever a binary stage exists. A hybrid can therefore retain 3S including input. A pure tower run on a tower input retains 2S even though the conversion buffer is unused. At 2²⁰ points and width one, S is 8 MiB or 16 MiB. The baseline tower call uses one S-byte scratch buffer. The benchmark also holds the input and separate controls for verification.

For m ≥ 1, let A = 2^min(m−1,7) and B = 2^max(m−8,0). Besides vector headers, capacity rounding, alignment and m stage descriptors, the experimental plan holds A + B binary field elements, A bytes, B 32-bit words, a 256-byte generator map, 8,192 bytes of shuffle maps and 96 × floor(A/2) bytes of triples. Constructing the maps also uses a temporary 8,192-byte table. These buffers support many methods, fields and shifts.

Each unfused level visits the full array once, and each fused pair makes one such pass. At zero shift and width one, Fast uses four passes at 256 points and nine at 65,536. At 1,048,576 points it makes twelve passes for Tower64 and thirteen for Tower128. The 32 KiB tile boundary separates a pair of degree-sixteen levels in the latter case. Each pass reads S bytes and writes at most S. Zero-factor shortcuts can save stores. After the initial degree-eight levels, independent lower subtrees can be traversed one tile at a time. Each actual representation change adds one full read and write. These are logical accesses, independent of cache hits.

## Prepared tower plan

The [production plan](../../crates/polynomial/src/additive/prepared_tower.rs) specializes the small-domain case. On an existing Binary64 or Binary128 domain, `prepare_tower_bytes()` accepts the exact unshifted Cantor prefix with zero to nine directions. It returns `None` for other domains. The result owns its factors and does not borrow the original plan. Its `forward` and `inverse` operate directly on Tower64 or Tower128 words, in the same order as the mapped reference. They check the entire slice length before writing and need neither conversion scratch nor heap allocation. Use public domains. The coefficients do not index memory tables. There is no constant-time guarantee.

Each [field pass](../../crates/field/src/arithmetic/tower/packed.rs) takes a power-of-two prefix of the same triples. For the first min(m, 8) levels, the forward schedule starts with a single zero-factor butterfly level if the count is odd, then applies pairs of levels from top to bottom. Inverse visits the pairs in reverse order. Within each pair it undoes the two children before undoing their parent. A single butterfly inverts by `y += x` followed by `x += t*y`. This also handles four-word blocks where the two children share a vector on [NEON](../../crates/field/src/arithmetic/tower/packed/neon.rs).

At 512 points, four paired passes cover the first eight levels. The final level has 256 multipliers. The first 128 use the same byte products. For the other 128, the ninth direction β₈ contributes one shared upper byte v in the Tower16 coordinates u + vZ. The constructor checks z v = 1, with z the Tower8 generator. For a byte pair (p,q), the extra term beyond (up,uq) is therefore (vq,vp + q). The [final layer](../../crates/field/src/arithmetic/tower/packed/neon.rs) computes that term by swapping adjacent bytes, applying the shared map, and adding the original odd bytes. The inverse undoes this layer first. This saves two register lookups per corrected vector compared with separately multiplying by z v.

On other targets the [portable code](../../crates/field/src/arithmetic/tower/packed/scalar.rs) stores the eight basis products for each factor. For bit i it isolates that bit in each byte and shifts the selected bits into the low bit of each byte. Ordinary integer multiplication by the i-th basis product broadcasts it to the selected bytes. Each multiplier digit is zero or one and the product is at most 255 in each byte, so no carry enters another byte. XOR combines the eight results. Both directions use the same maps.

The packed plan has floor(n/4) triples. At 512 points the triples occupy 12,288 bytes on little-endian AArch64 with NEON, 3,072 bytes elsewhere. One additional inline upper-byte map holds 32 or 8 payload bytes respectively. Setup uses a temporary list of 256 byte factors and, on NEON, an 8 KiB table. Transform calls only need the input buffer and constant local storage. The [field tests](../../crates/field/tests/tower_radix4.rs) exercise every possible byte in each factor position, arbitrary first triples and invalid lengths. The [polynomial tests](../../crates/polynomial/tests/prepared_tower.rs) cover all supported dimensions and every input position, both directions on dense values, the evaluation order of X, round trips, unsupported domains and length errors.

### Timing the production API

The [direct driver](subfield/production.rs) compares the public plan with the frozen Fast kernel from 791c15e and the ordinary mapped methods in the same process. The [first run](subfield/production-summary.tsv) covers the original byte-only plan at [5345556](https://github.com/vladfdp/kyet/commit/53455563c0326d31135d05ceb07e114adff54602) for 4–256 points. The [second run](subfield/production9-summary.tsv) covers 4–512 points at [e3f7fa0](https://github.com/vladfdp/kyet/commit/e3f7fa0255ae091c7e8e4fae35f7d4919b5f3e29), including the mixed last layer. The [original](subfield/production.tsv) and [extended](subfield/production9.tsv) raw files give total nanoseconds for each group. This separate build uses Rust 1.92.0 with `rustc -O` and default target features on the same M1. It uses 32 observations for each field and size. Two passes reverse the size order and the direction of rotation of all eight operations. Each operation occupies each position four times in total. Every group starts from a copy of the same deterministic full-width input. Warm measurements reuse the plans and buffers for 131,072/n calls in place. Setup measurements use 128 repetitions per observation. **Preparation** builds and drops just the packed plan from an existing domain. **One shot** constructs a fresh domain, allocates a scratch vector or prepares the packed plan, runs a forward transform and drops all temporaries each time. The caller’s input buffer is outside all timers. Full outputs are checked before and after timing. Ratios are medians of observation-wise ratios.

**At 512 points, the public plan reached 643 ns for Tower64 and 1,149 ns for Tower128.** The paired gains over Fast were 1.138× and 1.054×. For many smaller domains the public plan lagged Fast slightly. At 32 Tower128 points Fast took 38.21 ns against 43.91 ns for the public plan. The large gains against the mapped reference at four and eight points reflect the cost of the short-input coordinate conversions.

The separate [production peer runs](challenge/prod-bands-best.tsv) include four LTO and code-generation profiles. At 512 points, Tower64 beat the fastest matched peer in each profile by 5.421–5.815×. Tower128 ranged from 4.988× to 5.523×. The thin-LTO single-codegen-unit run fell just below 5× for Tower128. The [cross-profile minima](challenge/prod-bands-minima.tsv) give unpaired ratios of 5.421× and 5.001×. These results apply to the zero-shift native tower case.

The following tables use e3f7fa0. Ratios compare a single implementation pair on the same input. The builds for the two library revisions ran separately.

Tower64 warm medians, in nanoseconds per transform.

| Points | Mapped | Fast | Prepared | Mapped ÷ prepared | Fast ÷ prepared | Mapped inverse | Prepared inverse | Inverse ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 101.46 | 10.06 | 9.99 | 10.18× | 1.01× | 101.19 | 10.50 | 9.63× |
| 8 | 177.82 | 15.61 | 14.29 | 12.45× | 1.09× | 172.19 | 14.70 | 11.73× |
| 16 | 138.90 | 18.50 | 18.21 | 7.62× | 1.02× | 128.19 | 17.81 | 7.20× |
| 32 | 211.33 | 26.43 | 27.13 | 7.78× | 0.97× | 195.68 | 27.04 | 7.24× |
| 64 | 361.38 | 49.95 | 53.94 | 6.70× | 0.93× | 334.54 | 55.03 | 6.08× |
| 128 | 678.35 | 117.55 | 121.62 | 5.58× | 0.97× | 621.60 | 120.22 | 5.17× |
| 256 | 1,339.52 | 250.90 | 256.88 | 5.21× | 0.98× | 1,255.33 | 255.53 | 4.90× |
| 512 | 2,725.91 | 731.52 | 642.74 | 4.23× | 1.14× | 2,520.26 | 594.08 | 4.24× |

Tower128 warm medians, in nanoseconds per transform.

| Points | Mapped | Fast | Prepared | Mapped ÷ prepared | Fast ÷ prepared | Mapped inverse | Prepared inverse | Inverse ratio |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 282.22 | 6.24 | 6.47 | 43.62× | 0.96× | 285.66 | 6.36 | 44.89× |
| 8 | 497.42 | 12.05 | 11.78 | 42.17× | 1.02× | 503.37 | 11.13 | 45.19× |
| 16 | 239.89 | 18.35 | 19.09 | 12.56× | 0.96× | 250.29 | 18.13 | 13.80× |
| 32 | 448.45 | 38.21 | 43.91 | 10.21× | 0.87× | 449.89 | 40.56 | 11.09× |
| 64 | 923.53 | 82.70 | 87.48 | 10.49× | 0.95× | 915.11 | 79.53 | 11.50× |
| 128 | 1,865.60 | 204.35 | 220.91 | 8.44× | 0.92× | 1,851.97 | 202.62 | 9.14× |
| 256 | 3,850.99 | 451.82 | 457.93 | 8.41× | 0.99× | 3,825.07 | 408.94 | 9.35× |
| 512 | 7,908.28 | 1,211.91 | 1,149.09 | 6.88× | 1.05× | 7,793.86 | 1,048.58 | 7.43× |

Setup and one-shot medians in nanoseconds. The last column estimates how many calls repay preparation if the original domain and baseline scratch already exist. It rounds preparation time divided by the difference in warm forward times up to the nearest integer.

| Tower | Points | Preparation | Mapped once | Prepared once | Ratio | Calls |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 4 | 1,751.14 | 237.14 | 1,863.77 | 0.13× | 20 |
| 64 | 8 | 1,757.65 | 342.61 | 1,897.30 | 0.18× | 11 |
| 64 | 16 | 1,770.51 | 334.80 | 1,955.57 | 0.17× | 15 |
| 64 | 32 | 1,792.97 | 438.48 | 2,018.88 | 0.22× | 10 |
| 64 | 64 | 1,818.36 | 627.45 | 2,103.19 | 0.30× | 6 |
| 64 | 128 | 1,862.14 | 983.40 | 2,240.56 | 0.44× | 4 |
| 64 | 256 | 1,924.97 | 1,668.62 | 2,468.59 | 0.68× | 2 |
| 64 | 512 | 2,028.00 | 3,103.68 | 2,992.19 | 1.04× | 1 |
| 128 | 4 | 1,799.96 | 420.90 | 1,922.69 | 0.22× | 7 |
| 128 | 8 | 1,850.91 | 685.87 | 2,017.91 | 0.34× | 4 |
| 128 | 16 | 1,906.57 | 450.03 | 2,104.33 | 0.21× | 9 |
| 128 | 32 | 1,965.66 | 700.20 | 2,218.42 | 0.31× | 5 |
| 128 | 64 | 2,015.46 | 1,217.12 | 2,354.82 | 0.51× | 3 |
| 128 | 128 | 2,098.96 | 2,219.08 | 2,613.12 | 0.85× | 2 |
| 128 | 256 | 2,190.11 | 4,222.66 | 2,953.94 | 1.43× | 1 |
| 128 | 512 | 2,341.96 | 8,352.86 | 3,822.75 | 2.18× | 1 |

**Reuse the plan where possible.** Fresh preparation lost time for all measured Tower64 sizes below 512 and all Tower128 sizes below 256. At 256 Tower64 points the earlier byte-only plan took 258 ns warm and 1,875 ns for a full one-shot call. The extended plan took 257 ns warm and 2,469 ns one-shot. At 256 Tower128 points the corresponding earlier times were 459 ns and 2,226 ns, compared with 458 ns and 2,954 ns. The earlier preparation timings at this size were 1,322 ns and 1,463 ns. The higher preparation costs in the second build can erase a warm gain. Several files and the build layout changed between those runs, so the data do not isolate the cost of the extra branch.

The four focused field and polynomial tests passed at both revisions on native AArch64 and under x86_64 via Rosetta. A separate [direct multiplication check](subfield/check_tail.rs) compared the 512-point final layer against ordinary recursive field products, with all 256 low bytes and both upper-byte cases represented. It passed for both builds of the mixed layer and checked the inverse round trip.

## Reproduction

Use the repository root with a fresh output directory and jq. Build the executable from the pinned revision. Use the collection and summary scripts from the checkout containing this report.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
base=$(mktemp -d)
git worktree add --detach "$base/ref" 791c15e1dd7c7bfa94a9244b05356d19c3831711
export CARGO_TARGET_DIR="$base/target"
cargo test --manifest-path "$base/ref/Cargo.toml" --locked --release -p kyet-polynomial --example ntt_subfield
cargo build --manifest-path "$base/ref/Cargo.toml" --locked --release -p kyet-polynomial --example ntt_subfield
d=reports/additive-ntt/subfield
sh "$d/collect.sh" "$CARGO_TARGET_DIR/release/examples/ntt_subfield" "$base/measurements"
jq -nRr -f "$d/summary.jq" "$d"/*-[01].tsv | diff -u "$d/summary.tsv" -
```

For the prepared plan use the production snapshot and the same frozen example. The script compiles both libraries and the standalone driver directly, with no external crates. Run it on little-endian AArch64 with NEON.

```sh
set -eu
unset MAX_LOG
d=reports/additive-ntt/subfield
base=$(mktemp -d)
git worktree add --detach "$base/prod" 53455563c0326d31135d05ceb07e114adff54602
cargo test --manifest-path "$base/prod/Cargo.toml" --locked --release --workspace \
    --test prepared_tower --test tower_radix4
sh "$d/production.sh" "$base/prod" "$base/run"
jq -nRr -f "$d/production.jq" "$d/production.tsv" | diff -u "$d/production-summary.tsv" -

git worktree add --detach "$base/extended" e3f7fa0255ae091c7e8e4fae35f7d4919b5f3e29
MAX_LOG=9 sh "$d/production.sh" "$base/extended" "$base/run9"
MAX_LOG=9 jq -nRr -f "$d/production.jq" "$d/production9.tsv" | diff -u "$d/production9-summary.tsv" -
```

For the focused correctness checks, run the following in the same shell after the production commands. The x86_64 checks on Apple Silicon need Rosetta and the Rust standard library for that target.

```sh
for t in aarch64-apple-darwin x86_64-apple-darwin
do
    sh "$d/check.sh" "$base/prod" "$base/original-$t" "$t"
    sh "$d/check.sh" "$base/extended" "$base/extended-$t" "$t"
done
```
