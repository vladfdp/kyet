# Additive NTT challenge on Apple M1

**A 512-point forward transform on native Tower64 words cleared 5× against the fastest external peer we measured in every tested LTO profile.** The domain is the unshifted Cantor prefix, the input is one polynomial and the plan is already prepared. The experimental `bands-triple` kernel ran in 646–672 ns in the primary sweep. Its median paired speedup was 5.281–5.857× against Plonky3, 3.591–3.766× against the library version of kyet at `ce1e7aa` and 1.115–1.155× against our earlier `subfield` experiment. A second sweep confirmed 5.222–5.814× against Plonky3.

This is a narrow result. Zero-shift Tower128 at 512 points was close, with some profiles under 5×. The shared polynomial-basis implementation beat the fastest comparable external transform in every primary unshifted test, by 1.009–1.582×. The evidence covers the pinned implementations and this machine. A general 5× or 10× lead remains unproven.

The table ratios below use **peer time divided by candidate time**, paired by input and round. The peer is the fastest external runner by median elapsed time on the same shape, field, layout, shift, build and single thread. For a second check, we also divide each side’s best median time across all four builds. Different builds can win on each side, so that comparison is unpaired. The [data index](#data-and-checks) links every timing and runner, including regressions. [Reproduction commands](#reproduce-the-measurements) pin all candidate revisions.

## The 512-point result

The [banded kernels](../../crates/polynomial/examples/ntt_bands/packed.rs) use a feature of this domain. The first eight layers use byte-field factors. Only the ninth needs corrections from the next tower level. `tail` runs eight layers on bytes and specializes the last. `triple` runs six layers and then fuses the last three. Both modify one caller-owned buffer in place. Their plans include common byte maps and group corrections. Tail adds 128 triples of 32-byte maps (12 KiB) and Triple adds 64 sets of seven maps (14 KiB).

The [banded run](challenge/bands-best.tsv) took 24 samples per runner in two mirrored passes. Each 512-point sample groups 128 calls. The eight external Tower64 paths include Plonky3’s two native schedules, each schedule on 16- and 32-bit subfield coordinates, and both polynomial schedules with tower conversions in both directions. No full 512-point byte-field transform exists on this chain. The first 256 points alone fit in the byte field.

| Profile | Fastest external path | Peer ns | Tail ns | Tail ratio | Triple ns | Triple ratio [Q1–Q3] |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Thin LTO, one codegen unit (`thin1`) | Plonky3 maps + Basis | 3,535.97 | 669.27 | 5.275 | 668.30 | 5.281 [5.265–5.339] |
| Thin LTO, default units (`thin`) | Plonky3 maps + LCH | 3,781.74 | 649.09 | 5.828 | 645.51 | 5.857 [5.846–5.875] |
| Fat LTO, one codegen unit (`fat1`) | Plonky3 maps + LCH | 3,822.10 | 676.59 | 5.652 | 671.71 | 5.682 [5.635–5.687] |
| Fat LTO, default units (`fat`) | Plonky3 maps + Basis | 3,561.20 | 648.77 | 5.491 | 645.51 | 5.516 [5.514–5.541] |

The [best-build ratios](challenge/bands-minima.tsv) were **5.478× for Triple** and **5.450× for Tail**. Giving the peer its still faster 3,523.76 ns from the [independent tower run](challenge/tower-times.tsv) yields 5.459× and 5.432×. Even the smallest lower quartile among [all paired comparisons](challenge/bands-pairs.tsv) for Triple at this shape exceeded 5.23×. Triple’s 1.001–1.005× paired edge over Tail is too small to treat as conclusive.

For Tower128, the best-build ratios at 512 points were 5.020× for Triple and 5.036× for Tail. The weakest paired medians were 4.915× and 4.932× against the fastest peer in each build. Larger domains also showed the cost of storing all the maps.

The [isolated 512-point confirmation](challenge/repeat-best.tsv) reversed the build order and doubled the measurements to 48 per runner, using the [same executables](challenge/repeat-builds.tsv). Tower64 repeated at **5.222–5.814× for Triple** and **5.211–5.788× for Tail**. The lowest quartile boundary for Triple against the winning peers was 5.215×. [Best-build ratios](challenge/repeat-minima.tsv) were 5.398× and 5.373× respectively. Tower128 repeated at 4.895–5.572× for Triple and 4.914–5.595× for Tail. An earlier attempt at this optional repeat overlapped an unrelated build and was excluded in full.

### Larger banded transforms

Direct combines low and high byte indices at use time. Cached precomputes a triple of maps for each of n/4 blocks. Shared combines precomputed maps with XOR. Tail and Triple apply only at 512 points. The table shows thin1 times in ns and the fastest banded method in that build. The last column is its lowest paired median against any peer in any tested build. At 65,536 points both fields favored the earlier `subfield` implementation over every banded variant in thin1.

| Bits | Points | Peer ns | Subfield | Direct | Cached | Shared | Best band | Best ns | Ratio | Lowest |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| 64 | 512 | 3,535.97 | 745.93 | 769.37 | 726.23 | 748.38 | triple | 668.30 | 5.28 | 5.28 |
| 64 | 1,024 | 7,649.09 | 1,805.33 | 1,829.42 | 1,674.80 | 1,754.23 | cached | 1,674.80 | 4.57 | 4.57 |
| 64 | 2,048 | 15,772.14 | 4,122.41 | 4,505.22 | 4,197.92 | 4,392.58 | cached | 4,197.92 | 3.75 | 3.72 |
| 64 | 4,096 | 31,833.34 | 10,230.47 | 10,234.38 | 9,733.06 | 10,093.75 | cached | 9,733.06 | 3.26 | 3.26 |
| 64 | 65,536 | 557,083.00 | 242,917.00 | 265,083.00 | 256,395.50 | 263,979.00 | cached | 256,395.50 | 2.17 | 2.16 |
| 128 | 512 | 5,763.34 | 1,225.91 | 1,344.73 | 1,278.64 | 1,310.55 | tail | 1,166.34 | 4.94 | 4.93 |
| 128 | 1,024 | 12,133.79 | 2,952.15 | 3,204.10 | 3,097.01 | 3,134.11 | cached | 3,097.01 | 3.92 | 3.92 |
| 128 | 2,048 | 24,445.30 | 7,972.02 | 8,024.08 | 7,767.56 | 7,903.00 | cached | 7,767.56 | 3.13 | 3.13 |
| 128 | 4,096 | 49,610.66 | 17,226.56 | 18,317.69 | 17,911.50 | 18,194.03 | cached | 17,911.50 | 2.76 | 2.76 |
| 128 | 65,536 | 943,438.00 | 426,229.00 | 493,625.50 | 485,771.00 | 491,250.00 | cached | 485,771.00 | 1.94 | 1.94 |

## Other workloads

### Tiny tower polynomials

For zero shift at 16–256 points, the [first byte challenge](challenge/bytes-best.tsv) measured **2.461–4.405×** for `subfield` across four builds. Restricting the peers to tower and GHASH implementations would have led to a much larger claim. For example, at 32 points on Tower64, `leaf` beat the fastest non-Rijndael peer by 9.994× in the thin1 retest. The packed Rijndael adapter cut that lead to 3.945×, including both coordinate maps.

The [4–8 point suite](challenge/tiny-best.tsv) and [16–256 point suite](challenge/leaf-best.tsv) below include the `leaf` candidate. Times in nanoseconds and paired speedups use thin1. “Both fastest” divides the fastest peer median by the fastest leaf median across the four builds. The last column shows how the paired ratio changes when omitting the byte-adapted peer. BF means breadth-first. A suffix such as /7 indicates the base-two logarithm of the recursion cutoff.

| Tower bits | Points | Fastest peer | Peer ns | Subfield ns | Leaf ns | Peer/leaf | Both fastest | Without byte peer |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 4 | P3 basis | 14.47 | 10.09 | 8.23 | 1.758 | 1.693 | 1.758 |
| 64 | 8 | byte 16× BF | 32.07 | 15.90 | 10.92 | 2.938 | 2.942 | 3.529 |
| 64 | 16 | byte 16× BF | 44.82 | 17.25 | 14.28 | 3.140 | 3.077 | 6.642 |
| 64 | 32 | byte 16× BF | 81.55 | 26.96 | 20.67 | 3.945 | 3.987 | 9.994 |
| 64 | 64 | byte 32× BF | 155.05 | 52.12 | 53.14 | 2.921 | 2.929 | 7.336 |
| 64 | 128 | byte 32× BF | 305.91 | 121.01 | 128.17 | 2.385 | 2.387 | 6.931 |
| 64 | 256 | byte 32× BF | 647.95 | 256.67 | 293.46 | 2.208 | 2.208 | 6.505 |
| 128 | 4 | P3 basis | 18.89 | 6.31 | 6.23 | 3.033 | 2.838 | 3.033 |
| 128 | 8 | byte 16×/7 | 34.38 | 12.24 | 9.14 | 3.764 | 3.780 | 6.055 |
| 128 | 16 | byte 16× BF | 51.86 | 18.61 | 13.30 | 3.902 | 3.913 | 9.834 |
| 128 | 32 | byte 16× BF | 108.52 | 39.10 | 34.40 | 3.155 | 3.158 | 7.902 |
| 128 | 64 | byte 32× BF | 234.17 | 83.31 | 88.58 | 2.643 | 2.642 | 6.429 |
| 128 | 128 | byte 32× BF | 515.95 | 208.25 | 212.00 | 2.433 | 2.438 | 5.799 |
| 128 | 256 | byte 32× BF | 1,124.68 | 457.03 | 493.41 | 2.280 | 2.280 | 5.467 |

Four same-build leaf comparisons cleared 5× with thin LTO and default codegen units. They were Tower64 at 16 and 32 points (5.515× and 5.916×), and Tower128 at 8 and 16 points (5.468× and 5.846×). Every one dropped below 4× when both sides used their fastest builds. Within thin1, leaf improved on subfield at 4–32 points and regressed at 64–256 points in both fields.

### Straight-line schedules for 4–32 points

[The straight-line experiment](../../crates/polynomial/examples/ntt_bands/straight.rs) unrolls the transform. `straight` dispatches on the plan length on every call. `static` selects a fixed-length function once during benchmark setup. The ratio columns compare the named peer to the indicated algorithm under thin1. “Best static” gives the unpaired ratio with each side using its own fastest build. Single-digit nanosecond timings include the harness overhead of passing an owned buffer through the optimization barrier. Runtime dispatch and wrapper size matter at this scale.

| Tower bits | Points | Peer | Peer ns | Leaf ns | Straight ns | Static ns | Straight ratio | Static ratio | Best static |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 4 | P3 basis | 14.48 | 8.23 | 8.21 | 8.23 | 1.76 | 1.76 | 1.69 |
| 64 | 8 | byte 16× BF | 32.10 | 10.92 | 10.44 | 10.28 | 3.08 | 3.12 | 3.12 |
| 128 | 4 | P3 basis | 18.86 | 6.23 | 5.72 | 5.72 | 3.29 | 3.30 | 3.07 |
| 128 | 8 | byte 16×/9 | 34.43 | 9.14 | 8.50 | 8.50 | 4.05 | 4.05 | 4.05 |
| 64 | 16 | byte 16× BF | 44.82 | 14.28 | 13.35 | 13.29 | 3.36 | 3.37 | 3.32 |
| 64 | 32 | byte 16× BF | 81.57 | 23.58 | 21.99 | 21.97 | 3.71 | 3.71 | 3.72 |
| 128 | 16 | byte 16× BF | 51.82 | 13.25 | 13.12 | 13.00 | 3.95 | 3.99 | 3.99 |
| 128 | 32 | byte 16× BF | 108.52 | 34.40 | 42.28 | 42.46 | 2.57 | 2.56 | 2.77 |

The best-build ratio reached 4.046× for both variants on eight Tower128 points. At 32 Tower128 points, the leaf plan was faster than either specialization in thin1. The thin/default profile alone gave 5.986× for static on 16 Tower128 points. The same case was 3.986× across fastest builds. [4–8 points](challenge/straight-tiny-best.tsv) · [16–32 points and controls through 256](challenge/straight-best.tsv)

### Native tower words at 512 points and above

The [broader tower test](challenge/tower-best.tsv) compares direct subfield arithmetic with full-field and adapted smaller-field kernels. At these lengths the ninth direction rules out a full transform using only byte-field operations. The fastest measured Tower64 peer used Plonky3’s two maps around Poly64, and the fastest Tower128 peer paired these maps with Binius64 GHASH. The lowest paired ratio column considers every peer across all four builds, and “Both fastest” uses separate build minima. Times in µs use thin1.

| Tower bits | Points | Peer | Peer µs | Subfield µs | Paired | Lowest paired | Both fastest |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 64 | 512 | P3 mapped-basis | 3.54 | 0.75 | 4.724 | 4.724 | 4.733 |
| 64 | 1,024 | P3 mapped | 7.65 | 1.80 | 4.241 | 4.228 | 4.227 |
| 64 | 2,048 | P3 mapped | 15.60 | 4.12 | 3.787 | 3.772 | 3.774 |
| 64 | 4,096 | P3 mapped-basis | 31.72 | 10.22 | 3.104 | 3.072 | 3.100 |
| 64 | 65,536 | P3 mapped | 555.08 | 242.52 | 2.291 | 2.274 | 2.283 |
| 64 | 1,048,576 | P3 mapped | 10,826.40 | 6,261.63 | 1.730 | 1.710 | 1.726 |
| 128 | 512 | GHASH+maps 1×/10 | 5.75 | 1.24 | 4.663 | 4.663 | 4.703 |
| 128 | 1,024 | GHASH+maps 1×/10 | 11.82 | 2.95 | 4.005 | 4.005 | 4.006 |
| 128 | 2,048 | GHASH+maps 1×/12 | 24.05 | 7.88 | 3.048 | 3.048 | 3.052 |
| 128 | 4,096 | GHASH+maps 1×/12 | 49.55 | 17.13 | 2.890 | 2.882 | 2.885 |
| 128 | 65,536 | GHASH+maps 1×/12 | 948.19 | 425.37 | 2.231 | 2.214 | 2.220 |
| 128 | 1,048,576 | GHASH+maps 1×/12 | 17,547.50 | 12,176.67 | 1.441 | 1.439 | 1.440 |

At 512 points, thin/default gave 5.058× on Tower64 and 5.258× on Tower128. Thin1 reduced these to 4.724× and 4.663×. Across all profiles and the six sizes above, the median paired ratio was 3.446× for Tower64 and 3.093× for Tower128. The `tower` files also include 16–256 points for continuity. Use the byte comparisons above for those sizes.

### Polynomial-basis inputs

At the five primary unshifted shapes per field, [the shared radix-four maps](challenge/binary-best.tsv) beat the selected peer in all 40 shape/build combinations. Median paired ratios were **1.291× [1.009–1.582] for Binary64** and **1.163× [1.088–1.406] for Binary128**. The smallest edges are close to timing noise. Against kyet directly, shared won 38 of the same 40 comparisons. Binary64 at 4,096 × 1 lost about 1% in thin1.

All times are µs per complete matrix in thin1. The four ratios use the named peer divided by each local implementation. GHASH here denotes Binius64 packing width and cutoff. `subfield` pays for conversion between polynomial and tower words where it uses tower arithmetic.

| Bits | Rows × columns | Peer | Peer µs | kyet µs | Shared µs | kyet ratio | Shared | Boolean | Subfield |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 4,096 × 1 | P3 basis | 17.07 | 11.82 | 12.02 | 1.448 | 1.433 | 1.130 | 0.766 |
| 64 | 4,096 × 8 | P3 basis | 88.85 | 91.47 | 88.04 | 0.971 | 1.009 | 0.739 | 0.582 |
| 64 | 65,536 × 1 | P3 lch | 307.02 | 253.31 | 243.46 | 1.214 | 1.267 | 0.963 | 0.742 |
| 64 | 65,536 × 8 | P3 basis | 2,046.27 | 1,997.00 | 1,897.17 | 1.025 | 1.079 | 0.797 | 0.685 |
| 64 | 1,048,576 × 1 | P3 lch | 6,385.12 | 5,118.77 | 4,859.40 | 1.247 | 1.315 | 0.977 | 0.711 |
| 64 | 1,048,576 × 8 | P3 basis | 47,285.62 | 44,956.44 | 40,880.04 | 1.063 | 1.173 | 0.831 | 0.617 |
| 128 | 4,096 × 1 | GHASH 1×/12 | 24.01 | 25.84 | 21.48 | 0.929 | 1.118 | 0.796 | 0.424 |
| 128 | 4,096 × 8 | GHASH 1×/12 | 187.08 | 196.40 | 171.54 | 0.947 | 1.094 | 0.778 | 0.412 |
| 128 | 65,536 × 1 | GHASH 2×/12 | 549.77 | 555.23 | 459.98 | 0.991 | 1.195 | 0.844 | 0.520 |
| 128 | 65,536 × 8 | GHASH 1×/12 | 4,120.50 | 4,313.81 | 3,684.94 | 0.955 | 1.118 | 0.800 | 0.496 |
| 128 | 1,048,576 × 1 | GHASH 2×/12 | 11,203.96 | 11,452.17 | 9,622.23 | 0.979 | 1.165 | 0.843 | 0.502 |
| 128 | 1,048,576 × 8 | GHASH 4×/12 | 95,564.37 | 101,912.81 | 84,999.50 | 0.947 | 1.160 | 0.820 | 0.483 |

The [million-row width-eight add-on](challenge/wide-best.tsv) uses six rounds per pass and cutoffs 10 and 12 on all three GHASH packings. It was the only unshifted size in the thin1 table where Binius64’s four-lane packing won. Shared also won all eight profile/field comparisons in this add-on. Boolean substitution lost ground to the best peers in all 20 primary Binary128 cases. Converting polynomial words into tower coordinates to exploit subfield twiddles was costly in both fields.

### Nonzero shift

With [shifted polynomial inputs](challenge/shifted-best.tsv), the shared maps beat both Plonky3 schedules in all 40 primary comparisons. Binius64 does not expose a matching affine shift in the tested schedules. The [shifted native towers](challenge/shifted-tower-best.tsv) lost the small-twiddle advantage. Switching all tower work to the specialized algorithm would regress some valid domains. The table shows medians [minimum–maximum] of per-case paired ratios across the four builds, including all 11 tower lengths from 16 to 1,048,576.

| Workload | Library | Shared | Boolean | Subfield |
| --- | ---: | ---: | ---: | ---: |
| Binary64, five shapes | 1.180 [0.916–1.393] | 1.283 [1.012–1.601] | 1.005 [0.805–1.248] | 0.546 [0.453–0.669] |
| Binary128, five shapes | 1.272 [1.163–1.560] | 1.556 [1.359–1.881] | 1.176 [1.022–1.380] | 1.007 [0.918–1.223] |
| Tower64, one column | 1.438 [0.800–1.591] | — | — | 0.911 [0.520–1.087] |
| Tower128, one column | 0.912 [0.704–1.024] | — | — | 0.838 [0.661–0.893] |

The [shifted 1,048,576 × 8 add-on](challenge/shifted-wide-best.tsv) likewise favored shared, by 1.206–1.285× on Binary64 and 1.535–1.609× on Binary128.

## Compiler and threshold screen

The upstream revisions at the time of the rerun were [Plonky3 0d80373](https://github.com/Plonky3/Plonky3/tree/0d803737b681774186cd283b1fd2d8e493655c82) and [Binius64 caaaf34](https://github.com/binius-zk/binius64/tree/caaaf3428591e5dffb49e71535fd511b89d848ce). Both are pinned in the [independent package](../../benches/ntt-compare/Cargo.toml). The serial build disables parallel features. Plonky3’s [wide polynomial option](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/Cargo.toml#L17-L25) targets AVX-512.

We screened thin and fat link-time optimization (LTO), each with default and single codegen units, each with and without `-C target-cpu=native`. On this host the native and default targets both enable AES, NEON and SHA3. Each pair of executables had [identical SHA-256 digests](challenge/screen-builds.tsv). We kept all eight timings in the screen and rebuilt the four distinct profiles with candidates enabled. `thin1` follows [Plonky3’s optimized profile](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/Cargo.toml#L192-L195). `thin` uses [Binius64’s release LTO setting](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/Cargo.toml#L13-L15) with default codegen units and without its debug information. Ordinary release can severely penalize Binius64 on this machine, as the [earlier disassembly comparison](comparison.md#why-the-large-binius64-ratios-need-a-control) showed.

The [screen](challenge/screen-best.tsv) measured five shapes per field, including both widths at 4,096 and 65,536 points and one column at 1,048,576 points. The table gives the median of ten paired speedups per cell across shapes and both target settings. The parenthesized values are the minimum and maximum. The fastest peer was Plonky3 for all 40 Binary64 tests and Binius64 for all 40 Binary128 tests.

| Build | Library Binary64 | Library Binary128 |
| --- | ---: | ---: |
| `thin1` | 1.212 (0.961–1.421) | 0.953 (0.925–1.000) |
| `thin` | 1.191 (0.961–1.450) | 1.136 (1.009–1.172) |
| `fat1` | 1.211 (0.962–1.406) | 0.958 (0.932–1.007) |
| `fat` | 1.378 (0.941–1.430) | 1.035 (1.026–1.061) |

The screen varied the one-lane Binius64 cutoff from 6 to 16 plus 24, and held the two- and four-lane cutoffs at 10. The full binary run tests all three packings at 8, 10, 12 and 14. These comparisons show why a single convenient build gives an unreliable lead estimate, especially for Binary128.

## Which computations were compared?

Each [runner](../../benches/ntt-compare/src/bin/challenge.rs) evaluates normalized novel-basis coefficients on the same ordered affine Cantor domain. Point index bit *i* selects direction βᵢ. The transform consumes and returns row-major words in the specified field. Width eight means eight independent columns, timed together. The shift is zero by default. Shifted controls use `0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348` truncated to the field width **in the caller’s coordinates**. The nonzero tower and polynomial shifts therefore need separate comparisons.

The [polynomial controls](../../benches/ntt-compare/src/bin/challenge/peers.rs) check each direction against [Plonky3’s Cantor chain](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/cantor.rs#L1-L31). `p3-lch` and `p3-basis` are its [LCH](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/lch/mod.rs#L30-L46) and [explicit basis](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/basis.rs#L238-L307) routines. Poly64 and Ghash128 agree bit for bit with Binary64 and Binary128. Binius64 supplies a matching GHASH field. Its [explicit subspace](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/domain_context.rs#L98-L145) accepts the exact same chain. `binius-2x-12`, for example, runs two packed GHASH lanes with the [depth-first to breadth-first transition](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L56-L126) at 2¹² scalar entries. For width eight, [skipping the three late layers](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/mod.rs#L39-L79) preserves the three low column bits exactly. Binius64’s unshifted API participates only where the domain matches.

The [tower controls](../../benches/ntt-compare/src/bin/challenge/tower.rs) test several ways to consume the same native tower words.

- Direct Plonky3 LCH and Basis use BinaryField64 or BinaryField128, including their [small-subfield butterflies](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/butterfly/subfield/mod.rs#L1-L131). `p3-fused` is the [PolyBasisNtt](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-dft/src/poly/mod.rs#L30-L89) for 128 bits.
- A numerical suffix on P3 LCH or Basis treats each native word as interleaved tower coordinates of 8, 16, 32 or 64 bits. This works on these [little-endian layouts](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/extension.rs#L284-L301) when every ordered direction lies in that smaller field. The harness verifies this condition and every output coordinate.
- `p3-mapped-basis` times Plonky3’s maps to and from polynomial coordinates around its explicit-basis transform. `p3-mapped` does the same around Poly64 LCH. `binius-mapped-*` combines Plonky3’s two maps with Binius64 GHASH, including packing and unpacking inside the measurement.
- The [byte control](../../benches/ntt-compare/src/bin/challenge/bytes.rs) adapts the upstream [packed Rijndael field](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/packed_fields/rijndael.rs#L13-L45) to Tower64 and Tower128. Binius64 supplies [native 16-byte widening multiply on M1](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/aarch64/packed_aes_128.rs#L8-L23). We also tested scalar, 32-byte and 64-byte breadth-first packings plus four recursion cutoffs for the 16-byte path. These adapters are benchmark compositions around unmodified upstream kernels. At four and eight points we keep all packings, including the [upstream fallback](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L511-L536) when the transform fits in a single packed word. Any unused lanes lie outside the logical input and the byte conversions.

### Why the byte control is valid

For 4–256 unshifted points, all twiddles lie in Tower8. Multiplication by any such twiddle acts independently on each of the 8 or 16 bytes of a native tower word. The first eight directions in hex are `01 02 0c 06 66 be 36 ac`. The ninth is `1444`, which explains the 256-point limit.

Tower8 and Rijndael have different byte coordinates. The adapter finds the first Tower8 root of [the Rijndael modulus](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/fields/rijndael.rs#L16-L31), evaluates the polynomial basis there and inverts the resulting linear map. It checks bijectivity, all 65,536 pairs for both addition and multiplication, and both NEON maps on every byte. It maps the exact Cantor directions at setup. **Both coordinate changes run on every timed application**, using two 16-entry register lookups per vector per map. Skipping three or four late layers preserves the byte index. Each group finishes with all original tower coordinates checked against kyet.

### Setup, storage and timing

The tests run on one thread of an Apple M1 with four performance and four efficiency cores, 8 GiB of unified memory, macOS 26.6.2 and Rust 1.100.1 (LLVM 23.1.5). No affinity or frequency lock was available. Other benchmark workers paused during these runs. This is a warmed repeated-domain test. Initialization, reusable allocations, raw input cloning or layout-compatible packing and output comparison are outside the clock. Calls pay for their own internal setup and allocation. The initial input and reference consume two full buffers, each of `n × width` words, in addition to the active runner’s input and all resident plans and scratch buffers.

- `kyet` uses the library plan at the pinned revision. For towers it keeps a full polynomial-basis scratch buffer. `kyet-public` uses byte-indexed coordinate maps. The [access-pattern notes](comparison.md#scope-of-the-comparison) also describe data-dependent upstream tables. The [scalar Rijndael packing](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/field/src/arch/portable/pairwise_table_arithmetic.rs#L11-L40) also uses operand-indexed tables. Treat the results as throughput tests on public data. They establish no side-channel guarantee.
- [`shared`](../../crates/polynomial/examples/ntt_split/plan.rs) stores a radix-four map per block, about n/3 records of 16 or 64 bytes at this revision. [`boolean`](../../crates/polynomial/examples/ntt_alternatives/boolean.rs) combines affine substitution and subset sums and stores n−1 field offsets plus a triangular table.
- [`subfield`](../../crates/polynomial/examples/ntt_subfield/kernel.rs) uses prepared NEON maps and two split twiddle tables. It allocates a full scratch vector for each representation needed by its mixed schedule. Even the direct tiny tower path retains the reusable tower scratch allocated by its general plan. [The leaf candidate](../../crates/polynomial/examples/ntt_bands/leaf.rs) holds n/2 prepared 32-byte maps and applies its tiles in place. The byte-adapted Binius64 path converts in place. Its explicit context and the GHASH controls each hold n−1 scalar twiddles plus a triangular basis table. The mapped GHASH controls also reserve a full packed buffer.
- [The harness](../../benches/ntt-compare/src/bin/challenge.rs) verifies a single call, warms a full group, then shuffles runners on every fresh deterministic input. A group performs `max(1, 65536 / (n × width))` in-place transforms, feeding each output into the next. The reverse pass mirrors positions, shape order, field order and build order. The exact output of every group is checked, including warm-ups. Small problems measure cache-hot throughput.
- [The reducer](../../benches/ntt-compare/challenge.py) checks matching rosters, repeats, rounds and mirrored positions. `times` contains per-transform nanoseconds and per-pass medians. `pairs` contains each peer/local ratio’s median, lower and upper quartiles and pass medians. `best` selects the lowest peer median time per profile and records the lowest paired ratio separately. `minima` also compares both sides’ fastest builds. Those minima can come from different processes and are unpaired. `a` and `b` are raw grouped timings. `builds` gives SHA-256 per executable. All samples count, including interruptions. These are exploratory selections on one machine.

## Data and checks

Each sample is one elapsed time for one group from one runner. The same observations contribute to multiple local-versus-peer comparisons. The runner counts below include each shape and build separately. Later suites repeat controls from earlier ones. For tiny towers use the suites with the byte adapters when ranking peers. All measured groups passed exact output checks. A separate pass over the raw files verified the runner medians, paired quartiles and selected peers. These counts exclude the later production API tests.

| Run | Raw | Runners | Samples | Comparisons | Selections |
| --- | --- | ---: | ---: | ---: | --- |
| `screen` | [A](challenge/screen-a.tsv) · [B](challenge/screen-b.tsv) | [800](challenge/screen-times.tsv) | 9,600 | [720](challenge/screen-pairs.tsv) | [paired](challenge/screen-best.tsv) · [builds](challenge/screen-minima.tsv) · [hashes](challenge/screen-builds.tsv) |
| `binary` | [A](challenge/binary-a.tsv) · [B](challenge/binary-b.tsv) | [480](challenge/binary-times.tsv) | 9,600 | [1,280](challenge/binary-pairs.tsv) | [paired](challenge/binary-best.tsv) · [builds](challenge/binary-minima.tsv) · [hashes](challenge/binary-builds.tsv) |
| `wide` | [A](challenge/wide-a.tsv) · [B](challenge/wide-b.tsv) | [72](challenge/wide-times.tsv) | 864 | [160](challenge/wide-pairs.tsv) | [paired](challenge/wide-best.tsv) · [builds](challenge/wide-minima.tsv) · [hashes](challenge/wide-builds.tsv) |
| `shifted` | [A](challenge/shifted-a.tsv) · [B](challenge/shifted-b.tsv) | [240](challenge/shifted-times.tsv) | 4,800 | [320](challenge/shifted-pairs.tsv) | [paired](challenge/shifted-best.tsv) · [builds](challenge/shifted-minima.tsv) · [hashes](challenge/shifted-builds.tsv) |
| `shifted-wide` | [A](challenge/shifted-wide-a.tsv) · [B](challenge/shifted-wide-b.tsv) | [48](challenge/shifted-wide-times.tsv) | 576 | [64](challenge/shifted-wide-pairs.tsv) | [paired](challenge/shifted-wide-best.tsv) · [builds](challenge/shifted-wide-minima.tsv) · [hashes](challenge/shifted-wide-builds.tsv) |
| `tower` | [A](challenge/tower-a.tsv) · [B](challenge/tower-b.tsv) | [1,284](challenge/tower-times.tsv) | 25,680 | [3,060](challenge/tower-pairs.tsv) | [paired](challenge/tower-best.tsv) · [builds](challenge/tower-minima.tsv) · [hashes](challenge/tower-builds.tsv) |
| `shifted-tower` | [A](challenge/shifted-tower-a.tsv) · [B](challenge/shifted-tower-b.tsv) | [616](challenge/shifted-tower-times.tsv) | 9,856 | [1,056](challenge/shifted-tower-pairs.tsv) | [paired](challenge/shifted-tower-best.tsv) · [builds](challenge/shifted-tower-minima.tsv) · [hashes](challenge/shifted-tower-builds.tsv) |
| `bytes` | [A](challenge/bytes-a.tsv) · [B](challenge/bytes-b.tsv) | [940](challenge/bytes-times.tsv) | 22,560 | [2,460](challenge/bytes-pairs.tsv) | [paired](challenge/bytes-best.tsv) · [builds](challenge/bytes-minima.tsv) · [hashes](challenge/bytes-builds.tsv) |
| `tiny` | [A](challenge/tiny-a.tsv) · [B](challenge/tiny-b.tsv) | [392](challenge/tiny-times.tsv) | 12,544 | [1,312](challenge/tiny-pairs.tsv) | [paired](challenge/tiny-best.tsv) · [builds](challenge/tiny-minima.tsv) · [hashes](challenge/tiny-builds.tsv) |
| `leaf` | [A](challenge/leaf-a.tsv) · [B](challenge/leaf-b.tsv) | [980](challenge/leaf-times.tsv) | 23,520 | [3,280](challenge/leaf-pairs.tsv) | [paired](challenge/leaf-best.tsv) · [builds](challenge/leaf-minima.tsv) · [hashes](challenge/leaf-builds.tsv) |
| `straight-tiny` | [A](challenge/straight-tiny-a.tsv) · [B](challenge/straight-tiny-b.tsv) | [424](challenge/straight-tiny-times.tsv) | 13,568 | [1,968](challenge/straight-tiny-pairs.tsv) | [paired](challenge/straight-tiny-best.tsv) · [builds](challenge/straight-tiny-minima.tsv) · [hashes](challenge/straight-tiny-builds.tsv) |
| `straight` | [A](challenge/straight-a.tsv) · [B](challenge/straight-b.tsv) | [1,012](challenge/straight-times.tsv) | 24,288 | [3,936](challenge/straight-pairs.tsv) | [paired](challenge/straight-best.tsv) · [builds](challenge/straight-minima.tsv) · [hashes](challenge/straight-builds.tsv) |
| `bands` | [A](challenge/bands-a.tsv) · [B](challenge/bands-b.tsv) | [700](challenge/bands-times.tsv) | 16,800 | [2,832](challenge/bands-pairs.tsv) | [paired](challenge/bands-best.tsv) · [builds](challenge/bands-minima.tsv) · [hashes](challenge/bands-builds.tsv) |
| `repeat` | [A](challenge/repeat-a.tsv) · [B](challenge/repeat-b.tsv) | [148](challenge/repeat-times.tsv) | 7,104 | [672](challenge/repeat-pairs.tsv) | [paired](challenge/repeat-best.tsv) · [builds](challenge/repeat-minima.tsv) · [hashes](challenge/repeat-builds.tsv) |
| Total |  | 8,136 | 181,360 | 23,120 |  |

## Reproduce the measurements

Run on little-endian Apple Silicon at the repository root with Rust 1.100.1, Python 3 and the listed commits available. The [build script](../../benches/ntt-compare/profiles.sh) uses Cargo’s locked offline mode after the initial fetch. The example uses an isolated directory and retains the output there. The screen uses `afe2b5e`. The main runs use `ce1e7aa`. The byte comparison keeps the same `ce1e7aa` candidate sources with the harness subtree from `7d2d6d0`. The leaf retest adds its module and harness from `b2369c1`. The straight-line retest uses both tiny tower modules and the harness at `ce3e56b`, again on the `ce1e7aa` base. The banded retest uses `d8895cb` for the tower experiments and harness and `6636cc4` for the two subfield modules to expose their NEON helpers.

```sh
set -eu
suite=benches/ntt-compare
run_dir=$(mktemp -d)
export CARGO_TARGET_DIR="$run_dir/target"
export CARGO_BUILD_JOBS=3
release="$CARGO_TARGET_DIR/release"
mkdir "$run_dir/out"
for stage in screen primary bytes leaf straight bands
do
    mkdir "$run_dir/$stage"
    rev=ce1e7aa
    if [ "$stage" = screen ]
    then
        rev=afe2b5e
    fi
    git archive "$rev" Cargo.toml Cargo.lock crates benches/common "$suite" |
        tar -xf - -C "$run_dir/$stage"
done
git archive 7d2d6d0 "$suite" | tar -xf - -C "$run_dir/bytes"
git archive b2369c1 "$suite" crates/polynomial/examples/ntt_bands/leaf.rs |
    tar -xf - -C "$run_dir/leaf"
git archive ce3e56b "$suite" crates/polynomial/examples/ntt_bands/leaf.rs \
    crates/polynomial/examples/ntt_bands/straight.rs | tar -xf - -C "$run_dir/straight"
git archive d8895cb "$suite" crates/polynomial/examples/ntt_bands |
    tar -xf - -C "$run_dir/bands"
git archive 6636cc4 crates/polynomial/examples/ntt_subfield/kernel.rs \
    crates/polynomial/examples/ntt_subfield/neon.rs |
    tar -xf - -C "$run_dir/bands"
cp "$run_dir/primary/$suite/challenge.py" "$run_dir/"
cargo +1.100.1 fetch --locked --manifest-path "$run_dir/primary/$suite/Cargo.toml"

cd "$run_dir"
(cd screen && sh "$suite/profiles.sh")
python3 challenge.py run out/screen \
    --profiles thin1,native-fat,thin,native-fat1,fat1,native-thin,fat,native-thin1 \
    --cuts 6,7,8,9,10,11,12,13,14,15,16,24 --rounds 6 --peers-only

(cd bytes && sh "$suite/profiles.sh" thin1 thin fat1 fat)
for profile in thin1 thin fat1 fat
do
    cp "$release/challenge-$profile" "$release/challenge-byte-$profile"
done
python3 challenge.py run out/bytes --profiles byte-thin1,byte-thin,byte-fat1,byte-fat \
    --bytes --rounds 12
(cd leaf && sh "$suite/profiles.sh" thin1 thin fat1 fat)
for profile in thin1 thin fat1 fat
do
    cp "$release/challenge-$profile" "$release/challenge-leaf-$profile"
done
leaf_profiles=leaf-thin1,leaf-thin,leaf-fat1,leaf-fat
python3 challenge.py run out/tiny --profiles "$leaf_profiles" --tiny --rounds 16
python3 challenge.py run out/leaf --profiles "$leaf_profiles" --bytes --rounds 12

(cd straight && sh "$suite/profiles.sh" thin1 thin fat1 fat)
for profile in thin1 thin fat1 fat
do
    cp "$release/challenge-$profile" "$release/challenge-straight-$profile"
done
straight_profiles=straight-thin1,straight-thin,straight-fat1,straight-fat
python3 challenge.py run out/straight-tiny --profiles "$straight_profiles" --tiny --rounds 16
python3 challenge.py run out/straight --profiles "$straight_profiles" --bytes --rounds 12

(cd primary && sh "$suite/profiles.sh" thin1 thin fat1 fat)
python3 challenge.py run out/binary --cuts 8,10,12,14 --rounds 10
python3 challenge.py run out/tower --tower --rounds 10
python3 challenge.py run out/shifted --shifted --rounds 10
python3 challenge.py run out/shifted-tower --shifted --tower --rounds 8
python3 challenge.py run out/wide --wide --log-rows 20 --width 8 --cuts 10,12 --rounds 6
python3 challenge.py run out/shifted-wide --shifted --wide --log-rows 20 --width 8 --rounds 6
(cd bands && sh "$suite/profiles.sh" thin1 thin fat1 fat)
for profile in thin1 thin fat1 fat
do
    cp "$release/challenge-$profile" "$release/challenge-bands-$profile"
done
band_profiles=bands-thin1,bands-thin,bands-fat1,bands-fat
python3 challenge.py run out/bands --profiles "$band_profiles" --bands --rounds 12
python3 challenge.py run out/repeat --profiles bands-fat,bands-fat1,bands-thin,bands-thin1 \
    --bands --log-rows 9 --rounds 24
printf 'Tables and executables in %s\n' "$run_dir"
```

To audit or regenerate a summary without running the binaries, copy the corresponding pass A and B files into a separate directory and use `python3 benches/ntt-compare/challenge.py summarize /path/to/copy/bytes` from the repository root, substituting the desired prefix.
