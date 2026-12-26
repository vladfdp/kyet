# Full-field block maps, odd-length Fourier transforms and tower tiles

This chapter compares complete, ordered transforms on the M1. The [external challenge](challenge.md) is the measure against Plonky3 and Binius64. Here the control is the existing kyet transform, except for the tile study which uses the [Fast subfield experiment](subfield.md). Across the nine pairs of raw files there are **1,703 labeled cases and 26,098 timing pairs**. A case is a combination of method, workload, direction, size, shift and tuning parameters. Several cases deliberately repeat equivalent arithmetic.

## Sharing polynomial reductions

The [ordinary kernel](../../crates/polynomial/src/additive/kernel.rs) fuses two adjacent layers. For one column of four quarters, write the coefficients as `a,b,c,d`, the parent factor as `t` and the child factors as `l,r`. In the [normalized basis](algorithm.md) both an arbitrary shift and the zero shift have the same four-output map.

```text
Q = b + t d               S = Q + d
A = a + t c + l Q         B = a + c + t c + r S
out = (A, A + Q, B, B + S)
```

A field product is a carryless polynomial product followed by a linear reduction. Keep the product of `t` and `c` **unreduced**. Combine it separately with the products for `l Q` and `r S`, then reduce each sum once. Together with the reduction of `t d`, this uses four products and three reductions. The staged control reduces each of the four products.

For the inverse let the four inputs be `x,y,z,w`. Form `Q=x+y`, `S=z+w`, `d=Q+S`, `b=Q+td`, `c=x+z+lQ+rS` and `a=x+lQ+tc`. Reusing the unreduced `lQ` gives the same count in reverse. No inverse normalization factor is needed.

| [Block formula](../../crates/polynomial/examples/ntt_split/arm.rs) | Products / reductions per general column | Reason for trying it |
| --- | --- | --- |
| staged | 4 / 4 | Control with explicit twiddles and identical register layouts |
| shared | 4 / 3 | Reuse one unreduced product |
| difference | 5 / 3 forward, 6 / 3 inverse | Use the output difference `D=c+(l+r)b+(r+(l+r)t)d` to decouple the right row |
| expanded | 6 / 3 | Also expand `A=a+tc+lb+(lt)d`. Reduce three independent expressions |
| compact | 4 / 3 | Keep only the parent and left factors and skip zero factors in the interior |

The inverse expansions form `a` with `t(x+z)` and the coefficients `l+tl,tr` on `Q,S`, or `l+t(l+r),tr` on `Q,d`. These extra products rarely paid off. The byte correction for two parallel Binary64 products uses a register lookup after folding by `0x1b`. Binary128 stores columns of the factor and its field product with X⁶⁴. For two accumulated 128-bit polynomials p and q, reducing `p + X^64 q` takes p XOR the limb swap of q XOR the carryless product of its high limb by `0x86`. The swap supplies the missing constant bit of `0x87`. See the [field representation and instruction study](hardware.md).

For an unshifted Cantor chain, or any translate, the right child differs from the left by the second basis direction. The [experimental plan](../../crates/polynomial/examples/ntt_split/plan.rs) stores one row per pair of adjacent stages. There are floor(n/3) groups over all rows. Full plans use six slots per group, compact plans two. A slot is 8 bytes for Binary64 or 32 bytes including both Binary128 columns. The benchmark excludes row headers, construction and data reset. Calls use constant scratch. Top odd levels run separately. Each group of two levels reads and writes its full input once. Chunk widths 2, 4 and 8 control the inner loop, with no assumption that the compiler unrolls them. The sweep tries 4, 8, 10, 12, 14 and 24 tile bits. The fixed compact choice uses 12 and 2. The duplicate `compact-12-2` entry measures the same choice.

### Complete polynomial-basis results

Each compact case beat the ordinary plan in both directions. The median of eight paired case ratios per field was 1.27× and 1.30× forward, 1.15× and 1.26× inverse, respectively. All sizes below are zero-shift, width one. Values are median microseconds and median paired ratios, so dividing displayed times can give a slightly different result.

| Workload | Field and size | Ordinary µs | Compact µs | Speedup |
| --- | --- | ---: | ---: | ---: |
| Forward | Binary64 65,536 | 345.69 | 277.92 | 1.23× |
| Inverse | Binary64 65,536 | 260.40 | 236.58 | 1.10× |
| Forward | Binary128 65,536 | 572.67 | 468.90 | 1.26× |
| Inverse | Binary128 65,536 | 563.04 | 463.65 | 1.21× |
| Forward | Binary64 1,048,576 | 6,083.19 | 5,015.75 | 1.22× |
| Inverse | Binary64 1,048,576 | 5,342.38 | 4,762.77 | 1.12× |
| Forward | Binary128 1,048,576 | 11,548.23 | 9,439.31 | 1.23× |
| Inverse | Binary128 1,048,576 | 11,536.85 | 9,710.48 | 1.19× |

The offer of faster reuse has a cost. At 1,048,576 points the compact experimental tables retain 5,592,400 and 22,369,600 bytes. The two forward construction observations per case gave about 1.68 and 3.32 ms at zero shift. Setup samples are indicative only. For the inverse Binary64 expansion at 65,536 points, even the best of the six-slot expanded runs in the fixed comparison was slower than ordinary. Full detail including 256 and 4,096 points, nonzero shifts and losses is in [forward](split/raw/matrix-summary.tsv), [inverse](split/raw/inverse-matrix-summary.tsv), [forward tuning](split/raw/sweep-summary.tsv) and [inverse tuning](split/raw/inverse-sweep-summary.tsv).

## Replacing the inner additive transform by an odd-length Fourier transform

This is a different factorization. It handles arbitrary **full-width coefficients** and uses a complete small subfield of the evaluation domain. It follows the basis interpretation in [Lin, Chung and Han](https://arxiv.org/abs/1404.3458) and [Coxon](https://arxiv.org/abs/1807.07785). The [implementation](../../crates/polynomial/examples/ntt_split/cyclic.rs) combines the following steps.

1. For a Cantor chain write L(x) = x² + x. For d in {2,4,8,16}, the d-fold iterate of L is x^(2^d) + x. The first d directions therefore span the complete degree-d subfield. Factor off the outer m−d stages as one additive transform of width 2^d. Its shift is the d-fold iterate on the original shift.
2. On each remaining coset with representative τ, translate each coordinate by the corresponding iterate of L on τ. These are commuting binary shears, each its own inverse. Convert the translated coefficients to monomials. Both operations are timed.
3. Save the constant coefficient as the value at zero. For the nonzero points, reduce modulo X^N + 1, with N = 2^d − 1. Fold coefficient N into coefficient zero. Find a generator g of the subfield multiplicative group during setup.
4. Use the [Good–Thomas prime factor algorithm](https://fredrikj.net/fdoc/html/algorithms/fft/dft-algorithms.html#the-prime-factor-algorithm) on the initial factors of 3 × 5 × 17 × 257. Place monomial k at the tuple of residues k mod p. Axis p uses root g^(N/p). Output digits jₚ represent g raised to the sum of jₚ N/p. A precomputed permutation restores the original additive point order.
5. The inverse undoes the permutation and applies the same transforms. A Fourier matrix squared reverses exponents up to a factor N. Odd N maps to one in characteristic two. Recover the highest coefficient with the saved sample, invert the basis change and shears, then interpolate the outer transform.

The direct prime DFT stores a dense matrix for the nonzero indices. [Rader's reduction](https://math.mit.edu/~drew/ANTSXIV/HarveySlides.pdf#page=25) replaces a prime length p with a cyclic convolution of length p−1. For these primes that length is a power of two. We compared ordinary Karatsuba followed by folding, circular Karatsuba with the two diagonal half-products folded recursively, and a translated product. The last substitutes X=Y+1, converting X^(p−1)+1 into Y^(p−1). Subset sums implement the substitution in both directions. The translated multiplier is precomputed and the product drops high terms recursively. A cutoff also sends whole axes with p at most the cutoff to the direct kernel. Thus some small d cases coincide across labels.

**Every Fourier variant lost.** Even the best paired ratio among the 720 labeled forward and inverse cases was only 0.43×. The table shows the fastest median candidate per listed zero-shift forward case, including all conversion, gather and scatter work. The original additive control uses the same input and output order.

| Workload | Field and size | Ordinary µs | Fourier µs | Speedup |
| --- | --- | ---: | ---: | ---: |
| Direct d=8 | Binary64 65,536 | 275.10 | 1,718.08 | 0.16× |
| Translated d=8 cutoff 16 | Binary128 65,536 | 561.19 | 2,693.94 | 0.21× |
| Direct d=8 | Binary64 1,048,576 | 5,477.13 | 28,570.52 | 0.19× |
| Translated d=8 cutoff 16 | Binary128 1,048,576 | 11,575.40 | 45,661.79 | 0.25× |

The method reuses N work elements and 8 times the largest prime in scratch words. Retained metadata includes two N-entry permutations, the coset offsets, prime tables and the inner and outer additive plans. The reported byte count excludes the two additive plans and vector headers. Setup also builds a sorted point index and a power list which are released before calls. The [forward](split/raw/cyclic-summary.tsv) and [inverse](split/raw/inverse-cyclic-summary.tsv) summaries cover 256, 4,096 and 65,536 points. The larger [forward](split/large/cyclic-summary.tsv) and [inverse](split/large/inverse-cyclic-summary.tsv) run uses six observations per case. Dimensions below eight were omitted at the two largest sizes.

## Register tiles and upper-byte factors

The [leaf kernel](../../crates/polynomial/examples/ntt_bands/leaf.rs) holds 4, 8 or 16 vectors per tile where they fit, plus a two-vector specialization on the smallest Tower64 input. Multipliers are prepared once by index. The first tile can skip all zero multipliers. Two consecutive 64-bit results use a register permutation and a two-table byte lookup. The [straight-line variant](../../crates/polynomial/examples/ntt_bands/straight.rs) stores adjacent maps in lookup order, expands the stage indices at compile time, and computes output differences independently. Its runtime and static dispatch variants were tested in the [peer suite](challenge.md).

Relative to the Fast experiment, the automatic leaf won at 4–32 points and lost at 64–256 points in both fields. At 16 points it reached 1.28× in Tower64 and 1.41× in Tower128. At 256 points the same choices gave 0.87× and 0.93×. The leaf byte count includes the multiplier payload alone.

For 512 through 65,536 points the [band kernel](../../crates/polynomial/examples/ntt_bands/packed.rs) shares the upper byte of the multiplier over groups of 64 four-point blocks. A tower factor u+vZ acts by `u*x + v*swap(x) + odd(zv*x)` on pairs of bytes where Z² = 1 + zZ. Here `odd` keeps only the second byte of each pair. The first nonzero upper group satisfies zv=1, eliminating a register lookup pair. Direct indexes the maps by XOR of low and upper indices. Cached expands every triple in advance. Shared XORs two sets of map registers. Counts include the inline plan and all kept table payloads. At 512 points the cached path gave 1.09× over Fast in Tower64 and 0.97× in Tower128. It costs 27,448 bytes in the original comparison. At 65,536 the larger cache lost in both fields. See [all tile and band timings](split/raw/bands-summary.tsv).

The follow-up at 512 points also uses two other partitions. Tail runs eight byte layers then corrects the second half of the last layer. Triple runs six byte layers then fuses the last three in an eight-word tile. Only the second half of the final stage requires a nonzero upper-byte term. The [matched peer study](challenge.md) includes these follow-ups.

## Protocol and reproduction

The measured workspace at [6636cc4](https://github.com/vladfdp/kyet/commit/6636cc4) has the same library arithmetic as 753b95f. The original raw campaign predates the follow-up straight-line and 512-point variants, and later example configuration checks. Use 6636cc4 for the exact original roster. The host was an Apple M1 MacBook Air, 8 GiB, macOS 26.6.2. Rust 1.92.0 stable, Cargo release, no custom compiler flags, one thread. Other planned heavy runs were paused. No frequency locking or core pinning was available.

```sh
cargo build --locked --release --example ntt_split --example ntt_bands
cargo test --locked --release --example ntt_split --example ntt_bands
sh reports/additive-ntt/split/collect.sh target/split-run
sh reports/additive-ntt/split/large.sh target/split-large
```

The two scripts and [jq reducer](split/summary.jq) accompany the [main raw data](split/raw) and [million-point Fourier data](split/large). Use the current report directory for the large script added with the results. Matrix and Fourier calls reset before timing and check all output elements afterward. For small inputs the mean of at least 4,096/n calls is recorded. The tile harness alternates two warm methods in groups of 65,536/n consecutive applications, compares a single transform and verifies the entire output at the end of each group. Its control is Fast. Both harnesses alternate which participant goes first and invert the order in pass B. The summaries give the paired median, interpolated quartiles and each pass median. Setup is timed separately once per construction per pass. It is repeated in raw rows for reference, not independently resampled on every call. Raw values and headers distinguish the controls. Timer, scheduling and thermal effects particularly affect small transform and setup times.
