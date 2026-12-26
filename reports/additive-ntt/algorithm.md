# Domains, algorithms and storage

## Choosing a call

| Starting data | Operation | Result | Extra field elements beyond the plan and caller's input |
| --- | --- | --- | --- |
| n normalized novel coefficients | `forward` | n values, in place | Constant |
| n values | `inverse` | n novel coefficients, in place | Constant |
| w columns of n coefficients or values | `forward_batch`, `inverse_batch` | Same interleaved layout | Constant |
| Repeated Binary64 or Binary128 transforms | `prepare_radix4` then `forward`, `inverse` or their batch forms | Same interleaved layout | O(√n) retained field elements, constant scratch per worker |
| Repeated monomial conversions on a public domain | `prepare_monomial` then either conversion | Same length in place | O(√n) retained field elements on general directions, constant call scratch |
| Tower8 or Tower16 columns on a public domain | `prepare_batch` then `forward_batch` or `inverse_batch` | Same interleaved layout | 8 KiB table per prepared plan on little-endian NEON and two 16-entry temporaries for partial vectors |
| n extension coefficients or values on a base-field domain | `forward_ext`, `inverse_ext` | Same extension field, in place | Constant |
| n monomial or normalized coefficients with trailing zeros retained | `monomial_to_novel`, `novel_to_monomial` | Other basis, in place | Constant |
| Borrowed monomial polynomial of degree < n | `evaluate` | n values | One owned output of n |
| Owned vector of n values | `interpolate` | Trimmed monomial polynomial | Constant, consumes the vector |
| k novel coefficients, k a power of two ≤ n | `forward_padded` | n values, coefficients implicitly padded | n caller-supplied output |
| k evaluations on the first k points, same size constraints | `extend` | n evaluations, original prefix retained | n caller-supplied output |
| n tower inputs | `forward_tower`, `inverse_tower` on a binary plan | n tower outputs, in place | n caller-supplied binary scratch |
| Native Tower64 or Tower128, unshifted canonical Cantor domain up to 512 points | `prepare_tower_bytes` then `forward` or `inverse` | Native words in place | At most 12 KiB of triples on little-endian NEON or 3 KiB elsewhere, one inline correction, constant call scratch |
| One large transform with the optional `parallel` feature | `forward_parallel`, `inverse_parallel` | n entries, in place | No extra field buffer, Rayon task and stack space |

All transform checks precede mutation. The zero-dimensional domain is a valid one-point transform. A zero-length message, zero batch width, an oversized monomial polynomial and linearly dependent directions are errors. The field type chooses the representation. All public-value-only conversion methods end in `_public`. No timing-independence guarantee applies to these variable-time fields.

## Why these are evaluations

Let n = 2ᵐ. The ordered basis is β₀ through βₘ₋₁. The point at index j is the shift plus βᵢ for every set bit i in j. All additions are field additions. In particular, repeatedly adding one would visit only two points.

Let Vᵢ be the span of the first i directions and sᵢ the monic product of (X − v) for v in Vᵢ. Then

```text
s₀(X)      = X
dᵢ         = sᵢ(βᵢ)
sᵢ₊₁(X)   = sᵢ(X)² + dᵢ sᵢ(X)
wᵢ(X)      = sᵢ(X) / dᵢ
Bⱼ(X)      = ∏ wᵢ(X) over the set bits of j
```

The recurrence follows by splitting Vᵢ₊₁ into Vᵢ and βᵢ + Vᵢ and using additivity. Squaring preserves additivity in characteristic two. Induction therefore proves both the recurrence and additivity. The zero set gives a dependence test for free. If dᵢ vanishes, βᵢ is in Vᵢ. Otherwise wᵢ is well defined and has degree 2ⁱ. Since deg Bⱼ = j, these n polynomials form a triangular basis for degree below n.

At layer i, write the polynomial as a + wᵢ b. Every point in the left child differs from its representative by an element of Vᵢ. Thus wᵢ is constant there, say t. On the right it equals t+1. The two children can be evaluated from the coefficient tables for a and b by the in-place updates below.

| Forward, high bit first | Inverse, low bit first |
| --- | --- |
| a ← a + t b | b ← b + a |
| b ← b + a | a ← a + t b |

The forward pair is (a+t b, a+(t+1)b). Adding the outputs recovers b, then the original a. There is no final division by n. The same proof holds for an extension-valued table by applying the specified embedding to each twiddle. Each batch column is independent. See [Lin, Chung and Han, §II](https://arxiv.org/pdf/1404.3458#page=3) and [Lin et al., Algorithms 1–2](https://homepage.citi.sinica.edu.tw/papers/whc/5524-F.pdf).

The [CompPoly affine specification at 565d075](https://github.com/Verified-zkEVM/CompPoly/blob/565d0759ea4a8e6541f833fa170937f22390bf00/CompPoly/Fields/Binary/AdditiveNTT/Coset.lean) gives `point`, `normalized`, `network_ntt`, `inetwork_ntt` and `ntt_pad`. Its use of scalar multiplication also covers extension coefficients. The [ArkLib specification at 5ef00c6](https://github.com/Verified-zkEVM/ArkLib/blob/5ef00c63169a9e5a51afcc72930b8eefc8a1a5cc/ArkLib/Data/CodingTheory/ReedSolomon.lean) defines `evalOnPoints` and a degree-bounded code. Its `encode` starts with monomial coefficients. For that convention use `evaluate`. Here `extend` starts with a systematic evaluation prefix. These Lean results explain the contract. They do not verify the Rust code, intrinsics or device kernels.

## Execution and memory

A layer has n/2 butterflies, each with at most one product and two additions. Blocks differ in their high bits. A block-counter increment toggles a prefix of bits, so storing prefix sums of the corresponding normalized basis images allows one addition per advance. For random access to a block b, adjacent selected prefix sums cancel. Its Gray code `b ^ (b >> 1)` gives exactly the indices that remain. The shift contributes the layer offset. No hash table, branch on coefficient values or global bit-reversal step is needed in this schedule.

The [plan](../../crates/polynomial/src/additive.rs) stores m basis directions, the shift, m offsets and m(m−1)/2 deltas. A Cantor plan needs no divisor array. For m = 16 these are 153 field elements, or 1,224 bytes at 64 bits, plus vector headers, capacities, alignment and allocator overhead. The full-table experiment stores 65,535 twiddles alone. A general plan also stores two field scalars per divisor and at most m(m−1)/2 non-leading (degree, coefficient) pairs. Construction uses O(m²) work, at most m inversions and O(m) temporary field elements beyond the result. A table length is checked for representability before computing any stage.

The [kernel](../../crates/polynomial/src/additive/kernel.rs) processes two layers across four quarters, with a special case when the parent and left factors both vanish. A one-layer pass handles an odd layer count. The lowest three scalar layers are fused into eight-point blocks. For a single polynomial with m ≥ 3 and tile depth b = min(m, 12), the schedule performs ceil((m−b)/2) passes over the whole table, then ceil((b−3)/2)+1 local passes per tile. The inverse reverses the two regions. These are logical reads and writes. At m = 16, four local pairs plus one single layer and the leaf follow two upper passes. This gives eight logical reads and writes of a 512 KiB Binary64 table. Cache traffic, register spills and DRAM traffic differ. Each full traversal is contiguous within each of up to four streams.

For a width w, tiling uses at most max(0, 12−floor(log₂(w))) low dimensions. The target is 4,096 elements. A width like three can give a 6,144-element tile and a wider row always stays intact. A length check validates both element count and the byte layout of the actual coefficient type. No truncation or padding is required of callers.

### Paired forward products

On Apple AArch64 with AES and NEON, [`Binary64::mul_pair`](../../crates/field/src/arithmetic.rs) forms two carryless products with a shared factor. For a product with low and high halves p and q, the first fold XORs in q · 0x1b because X⁶⁴ = X⁴ + X³ + X + 1. Its overflow fits in four bits. The second fold maps each overflow nibble to its product by 0x1b. One NEON register shuffle handles both corrections, with all higher bytes indexing zero. This removes one PMULL per product compared with the scalar double fold. The memory reads for the correction table do not depend on coefficients.

For a nontrivial two-layer block with quarter length divisible by four, each pair of columns follows exactly the scalar parent and child order. The zero-coset shortcut takes precedence. The other lengths keep the general kernel. The paired path serves the forward direction. Preliminary inverse timings gave little or no benefit, so inverse continues to use the scalar schedule. The [hardware study](hardware.md) includes alternative reductions and the [final comparison](final/README.md) measures the integrated path. These routines remain variable-time.

For Tower8 and Tower16, a [prepared plan](../../crates/polynomial/src/additive/small.rs) evaluates 16 independent butterflies per vector with a table indexed by **public domain** factors. Nibble selection by data happens in registers. A partial final vector pads both halves with zeros and copies back valid entries. On scalar targets preparation stores no tables. For Tower64 and Tower128, [coordinate conversion](costs.md) gives a separate option that needs one n-element binary buffer and converts the results back into tower coordinates.

### Reusing factors

The [prepared radix-four plan](../../crates/polynomial/src/additive/binary.rs) accepts arbitrary independent public directions over Binary64 and Binary128. For two consecutive levels, the parent and left factors are affine functions of the block index j. The right factor is the left factor plus the first child increment. When j advances, the changed parent factor uses increment k where k is the number of trailing zero bits in the new j. The left factor uses increment k+1 plus increment zero, since the low bit of 2j stays clear.

For a row of 2^b blocks split j into high and low bits at s = min(b, max(8, ceil(b/2))). Each factor pair T obeys

```text
j = h · 2^s + r
T(j) = T(r) + (T(h · 2^s) + T(0))
```

The two sets of index bits are disjoint. The second parenthesis removes the affine offset. The implementation also subtracts T(0) from the low table and restores it as a separate stage offset, so both tables are independent of the shift. The low table contains 2^s pairs and the high table contributes 2^(b−s) more only when b > s. To advance h, remove the first s parent directions or the corresponding child prefix from the increment for that jump. The [translated field operations](../../crates/field/src/arithmetic/radix4.rs) apply one high pair across a slice of the low table. A power-of-two tile starts at a multiple of its own block count, so its blocks fit in one low table or cover an integer number of them. Interleaved widths scale the byte offsets without changing block indices. This works on every ordered independent basis, including nonzero shifts.

The counts decrease geometrically across rows once b exceeds 16. Total preparation and field storage are O(√n). On a Cantor chain the stage directions for later levels are prefixes of the first row’s directions. Store that row only, remove its origin and supply the two actual stage offsets at use time. This also handles nonzero shifts. On the M1, [Binary128 factor packing](../../crates/field/src/arithmetic/radix4/pmull.rs) stores each low factor and its X⁶⁴ multiple in two transposed columns. The upper contribution and shift are converted once per group. Multiplication by X⁶⁴ and column packing are binary linear, so these changes preserve each factor exactly.

| 2²⁰ points | Factor pairs | Binary64 bytes | Binary128 bytes on M1 |
| --- | ---: | ---: | ---: |
| Previously expanded | 349,525 | 5,592,400 | 11,184,800 |
| General independent directions | 1,877 low + 852 high | 43,664 | 147,392 |
| Cantor chain | 512 low + 512 high | 16,384 | 49,152 |

These are payload bytes. Add two vector headers per stored row, the outer vector and the borrowed domain. The portable Binary128 implementation uses two scalar elements per pair. The [field operations](../../crates/field/src/arithmetic/radix4.rs) use a scalar fallback and share unreduced products on Apple AArch64 with AES and NEON. The [derivation](split.md) covers both directions. An unpaired top level runs first for evaluation and last for interpolation. An empty set of levels is the identity.

When both parent and left factors vanish and the quarter has more than 16 entries, the M1 path leaves the first quarter a untouched. Write the other three inputs as b, c and d. Forward evaluation returns the remaining quarters as m = a + b, y = a + c + δu and z = y + u, with u = b + d and δ the right-child increment. The inverse recovers b = a + m, u = y + z, c = a + y + δu and d = b + u. Both directions therefore use one product instead of four. Binary64 processes two columns per vector. An odd Binary64 column count uses the scalar fallback. Binary128 uses the same transposed multiplication columns as the general butterfly.

The [tower plan](../../crates/polynomial/src/additive/prepared_tower.rs) is a separate choice for native coordinate words on tiny domains. Preparation returns `None` if the shift is nonzero, the basis is not the selected Cantor prefix or its length exceeds nine. At preparation, little-endian NEON uses an 8 KiB table and up to 256 factors to form the packed triples. Both directions use the same triples. At 512 points a shared correction applies to the upper half of the last layer, as in the Tail experiment. The [subfield study](subfield.md) explains the byte linear maps.

### Parallel and systematic transforms

The parallel implementation distributes the largest layers across disjoint column ranges and then assigns independent subtransforms to Rayon tasks. Each task reconstructs starting twiddles from its absolute block index. There is no in-place permutation or shared writable scratch. Pool startup, task balance and scheduling can dominate small jobs. Serial calls never require Rayon.

For `prepare_radix4()`, the parallel methods evaluate the broad layers by processing four matching ranges of columns per task. The layers inside a block have a common pair of factors and an offset for the right child. Each work item has exclusive access to its four slices. Rayon completes a broad layer pair before starting the next. Once enough independent contiguous ranges exist, a worker processes all remaining pairs in its range, tiling inside it with at most 4,096 words per tile. The inverse walks the pairs in the opposite order, preserving each block’s absolute index. Short inputs and single-worker pools take the serial path. No permutation, extra field buffer or per-call twiddle allocation is required.

The systematic path first copies the prefix into the output. When k < n the first parity block holds the inverse of that prefix. This is the unique degree-below-k interpolant. Every skipped upper layer would pair a coefficient with zero, producing two copies. Copying these coefficients and starting the transform at depth log₂ k therefore evaluates the parity blocks directly. This saves the butterflies for the already known prefix. The total is n log₂(k)/2 butterflies plus linear input and output traffic. For k = n the result is a copy. For k = 1 every result equals the input constant.

## Monomial conversion

For repeated conversions on general directions, the [prepared converter](../../crates/polynomial/src/additive/monomial/prepared.rs) uses Gao–Mateer Taylor expansion in pairs of levels. The scales already stored in the plan supply the pivots and inverse pivots. Each geometric diagonal stores high and low exponent tables so the retained count grows as the square root of n. Cantor chains retain their dyadic path. See the [Taylor and truncated study](alternatives.md) for all trial layouts and the end-to-end evaluation measurement.

For an arbitrary basis, split a block of length 2h by its monic subspace polynomial sᵢ of degree h. Store the remainder below and dᵢ times the quotient above, since the normalized basis uses sᵢ/dᵢ. All its lower powers are at most h/2. Only the top half of the quotient can affect the lower half of that quotient. One correction by these top coefficients suffices. The [sparse converter](../../crates/polynomial/src/additive/monomial.rs) then updates the remainder in contiguous runs. Undo the scale and reverse the XOR updates for reconstruction. The bound is O(n log² n) with constant scratch.

On a Cantor chain, β₀ = 1 and βᵢ₊₁² + βᵢ₊₁ = βᵢ. Therefore sᵢ is the ith iterate of X²+X and all dᵢ are one. For a power-of-two k, the intermediate binomial coefficients vanish and sₖ = X^(2ᵏ)+X. Also sₖ₊ⱼ = sⱼ ∘ sₖ. This allows expansion in a high variable sₖ and a low variable X, recursively. In the iterative schedule, a set bit k of i identifies a split by `X^(2^i) + X^(2^(i-k))`. Descending stages divide, ascending stages reconstruct. Each active bit costs n/2 XORs. The total is (n/2) times the sum of popcounts of 0 through m−1, or n·m·log₂(m)/4 additions when m is a power of two. No multiplications are needed during this conversion.

This uses the binomial division in [Gao and Mateer, §II](https://www.math.clemson.edu/~sgao/papers/GM10.pdf) and the iterative expansion and inverse in [Coxon, §3.5](https://arxiv.org/pdf/1807.07785#page=31). [Samanta, Badakhshan and Gong, Algorithms 4–5](https://arxiv.org/pdf/2608.20855#page=18) motivate comparing a recursively interleaved schedule with separate basis conversion and evaluation. [Frobenius partition methods](https://arxiv.org/pdf/1803.11301#page=9) exploit coefficients fixed by a suitable Frobenius power. An arbitrary dense Binary64 polynomial can have coefficients outside every proper subfield. Those savings cannot be assumed here.
