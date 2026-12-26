# Batched additive transforms in Tower8 and Tower16

On an Apple M1, the vector kernel evaluated 256 Tower8 polynomials of length 256 in 10.71 µs and 64 Tower16 polynomials of length 4,096 in 309.54 µs. Those are **9.71× and 5.55×** the throughput of the faster scalar lookup in the same experiment. For a single polynomial the fastest scalar lookup beat the vector kernel at all four sizes. These comparisons use kyet implementations on the same host and do not establish an external ranking.

The public prepared methods use the compact plan and take 12.88 µs and 330.69 µs for those two batches. They cost 14.48 µs and 332.83 µs including table preparation. Their much larger speedups against ordinary kyet batch methods reflect the cost of recursive scalar tower multiplication. For a throughput target, prefer a multiple of 16 interleaved columns.

The measured workload is an interleaved batch on one public affine domain. A column is one polynomial, and coefficient j of column c occupies `j × width + c`. Every transform starts in native packed tower coordinates. Forward input uses the [normalized novel basis](README.md) with direction i given by the coordinate word `1 << i`. The shift is `0xa7` for Tower8 or `0xb6a7` for Tower16. The output follows the bit order of the point index. Inverse input is an arbitrary evaluation table, and the output recovers novel coefficients without a scale factor.

## Prepared API

```rust
use kyet_field::{Field, Tower16};
use kyet_polynomial::AdditiveNtt;

let basis = [Tower16::ONE, Tower16::from_bits(2).unwrap()];
let plan = AdditiveNtt::new(&basis, Tower16::ZERO).unwrap();
let prepared = plan.prepare_batch();
let mut data = vec![Tower16::ZERO; 4 * 16];
data[16] = Tower16::ONE;
prepared.forward_batch(&mut data, 16).unwrap();
assert_eq!(data[32], basis[1]);
prepared.inverse_batch(&mut data, 16).unwrap();
assert_eq!(data[16], Tower16::ONE);
```

[Preparation](../../crates/polynomial/src/additive/small.rs) borrows the ordinary compact plan. On little-endian AArch64 with NEON the same 8 KiB table handles every width and stage. Both transform directions validate the positive width and exact length before writing. There is no heap allocation beyond the original plan and the caller's data. The ordinary methods remain available without this extra table.

**The domain must be public.** The factor selects addresses in memory and controls fast paths. Coefficient nibbles select register lanes in the vector kernel. Neither method makes a constant-time guarantee. The experimental log, full-byte and hybrid kernels also index memory by data values and require **public coefficients and evaluations**. Those strategies live only in the [field example](../../crates/field/examples/ntt_small.rs).

## Why a byte map suffices

For fixed t, multiplication in Tower8 is binary-linear. Write an input byte as the XOR of its low nibble and its high nibble shifted left by four. Store the products of t with those two 16-entry sets separately. Each vector product takes two register lookups and one XOR. The [builder](../../crates/field/src/arithmetic/tower.rs) multiplies the 8 × 8 pairs of coordinate basis vectors, then expands both inputs by linearity. Storage is 256 × 2 × 16 bytes, independent of domain size.

In Tower16 write the factor as u + vZ and the operand as p + qZ. The [tower relation](../../crates/field/src/tower.rs) is Z² = 1 + zZ, where z is the Tower8 word 16. The output coordinates are

- `u·p + v·q`
- `v·p + (u + z·v)·q`

This symmetric matrix uses only three byte maps. The product z·v already appears at index one of v's high-nibble row. When v is zero the off-diagonal terms vanish. The [NEON implementation](../../crates/field/src/arithmetic/tower/neon.rs) uses LD2 and ST2 to separate and recombine the coordinates, so the caller keeps the original 16-bit layout. All pointer accesses are confined to complete 16-element chunks. Each field is a transparent integer wrapper accepting every bit pattern of that width. The module requires little-endian AArch64 and NEON. Other targets use scalar multiplication without an inline table.

The technique adapts the nibble-shuffle method described by [Plank et al., §§6–7](https://web.eecs.utk.edu/~jplank/plank/papers/FAST-2013-GF.pdf#page=5) to these tower coordinates. [Arm ACLE](https://arm-software.github.io/acle/neon_intrinsics/advsimd.html) identifies `vqtbl1q_u8`, `vld2q_u8` and `vst2q_u8` with TBL, LD2 and ST2. [Rust's intrinsic documentation](https://doc.rust-lang.org/stable/core/arch/aarch64/fn.vqtbl1q_u8.html) gives the NEON target requirement.

For each half-block the forward update is `a += t·b`, then `b += a`. The two expressions give the child evaluations at normalized values t and t+1. Reversing the operations and level order recovers the input. The prepared schedule makes one pass per level and advances factors with the compact plan's increment deltas. For N points, W columns and element size B, the data occupies NWB bytes and the logical passes read and write NWB·log₂(N) bytes each. Actual DRAM traffic depends on caching. The library stores no full twiddle table. Apart from registers and the prepared table it uses at most two 16-element temporaries, totaling 32 or 64 bytes according to field size.

## Controlled arithmetic experiment

The [field harness](../../crates/field/examples/ntt_small.rs) precomputes the same N−1 twiddles for every method, with direct zero and one shortcuts. It times forward and inverse separately on the same input sequence.

| Method | Implementation | Additional table payload |
| --- | --- | ---: |
| Native | Existing recursive scalar tower arithmetic | 0 |
| LogPublic | Add nonzero logarithms and index a doubled exponential table, with a special case for zero | 1,022 bytes for Tower8 or 393,212 for Tower16 |
| BytePublic | Scalar 256 × 256 byte products, using the matrix above for Tower16 | 65,536 bytes |
| Shuffle | Prepared vector butterflies with ordinary scalar arithmetic for narrow stages | 8,192 bytes |
| HybridPublic | Use the full byte table for narrow stages | 73,728 bytes |
| Padded | Copy halves of length 1, 2, 4 or 8 to zero-filled vectors and copy the active lanes back | 8,192 bytes plus two 16-element temporaries |

A nonzero multiplicative generator passes an order check for each distinct prime dividing 255 or 65,535. The logarithm stores a 16-bit exponent for each input word. The doubled exponential table avoids a remainder calculation. No external basis or field polynomial enters that comparison. Hybrid and padded runs are omitted at widths divisible by 16, where every half-block already contains complete vectors.

The following rows compare the vector path with the faster scalar lookup by median time for that workload. They use Padded for single columns and Shuffle for full vectors. All times cover a complete transform in microseconds. The final column compares the same vector path with ordinary recursive tower multiplication. The speedup against a scalar lookup is the more demanding of these two comparisons.

| Workload | Field, points × columns | Lookup | Lookup µs | Vector µs | vs lookup | vs native |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| Forward | Tower8, 256 × 1 | Byte | 0.688 | 1.631 | 0.42× | 7.51× |
| Forward | Tower8, 256 × 16 | Byte | 7.125 | 1.562 | 4.54× | 121.46× |
| Forward | Tower8, 256 × 64 | Byte | 27.334 | 3.437 | 8.04× | 216.62× |
| Forward | Tower8, 256 × 256 | Byte | 102.688 | 10.708 | 9.71× | 262.48× |
| Forward | Tower16, 256 × 1 | Log | 1.415 | 2.690 | 0.52× | 18.05× |
| Forward | Tower16, 256 × 16 | Byte | 17.802 | 4.250 | 4.24× | 174.77× |
| Forward | Tower16, 4096 × 1 | Byte | 28.406 | 41.343 | 0.68× | 26.64× |
| Forward | Tower16, 4096 × 16 | Byte | 420.333 | 86.209 | 4.83× | 206.54× |
| Forward | Tower16, 4096 × 64 | Byte | 1722.604 | 309.541 | 5.55× | 246.48× |
| Forward | Tower16, 65536 × 1 | Byte | 619.000 | 799.896 | 0.78× | 30.26× |
| Forward | Tower16, 65536 × 16 | Byte | 8463.292 | 1868.771 | 4.54× | 206.21× |
| Inverse | Tower8, 256 × 1 | Byte | 0.723 | 1.644 | 0.44× | 7.47× |
| Inverse | Tower8, 256 × 16 | Byte | 7.063 | 1.500 | 4.70× | 125.54× |
| Inverse | Tower8, 256 × 64 | Byte | 28.417 | 3.104 | 8.76× | 233.93× |
| Inverse | Tower8, 256 × 256 | Byte | 112.541 | 10.271 | 11.31× | 295.02× |
| Inverse | Tower16, 256 × 1 | Log | 1.403 | 2.663 | 0.53× | 17.66× |
| Inverse | Tower16, 256 × 16 | Byte | 18.280 | 3.937 | 4.92× | 200.54× |
| Inverse | Tower16, 4096 × 1 | Byte | 29.020 | 42.291 | 0.67× | 26.20× |
| Inverse | Tower16, 4096 × 16 | Byte | 415.834 | 74.896 | 5.48× | 238.07× |
| Inverse | Tower16, 4096 × 64 | Byte | 1738.146 | 263.604 | 6.62× | 292.52× |
| Inverse | Tower16, 65536 × 1 | Byte | 629.375 | 827.125 | 0.77× | 29.66× |
| Inverse | Tower16, 65536 × 16 | Byte | 8001.396 | 1515.208 | 5.25× | 245.86× |

The field experiment showed why a scalar tail can dominate one polynomial. On Tower16 at 65,536 points, ordinary shuffles left four narrow stages to scalar multiplication and took 7,265 µs forward. Padding those stages reduced this to 800 µs. HybridPublic reached 416 µs by using data-indexed byte lookups for the tail. The public plan therefore pads **every** partial vector in the NEON path, including a remainder following complete vectors. It copies active lanes to a pair of zero-filled vectors, evaluates independent butterflies, and copies back only the active lanes. Lengths 1, 2, 4 and 8 get constant-size copies. A width divisible by 16 avoids every copy. The lower-level `TowerButterflies` methods use scalar arithmetic on incomplete vectors when called directly.

The setup rows include allocation where necessary, table construction and destruction. The compact and full byte tables are shared algorithms between the two field sizes. The two columns show independent setup calls.

| Setup | Tower8 | Tower16 |
| --- | ---: | ---: |
| Multiplication logs and doubled exponentials | 8.792 µs | 3,403.355 µs |
| Scalar byte products | 2.375 µs | 2.292 µs |
| Compact vector maps | 1.438 µs | 1.563 µs |
| 256-point expanded twiddles | 2.542 µs | 5.500 µs |
| 4,096-point expanded twiddles | — | 14.667 µs |
| 65,536-point expanded twiddles | — | 73.959 µs |

## End-to-end public method calls

The [API harness](../../crates/polynomial/examples/ntt_small_batch.rs) compares calls on a common `AdditiveNtt` domain. Ordinary uses the generic blocked schedule. Prepared reuses one table across calls. PrepareAndRun builds a fresh table inside each timed call. These cases include the API checks. Domain construction and initial input conversion are excluded. Both sides start with native tower words and share the same ordering.

| Workload | Field, points × columns | Ordinary µs | Prepared µs | Speedup | Prepare and run µs | Speedup |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Forward | Tower8, 256 × 1 | 18.744 | 1.760 | 10.84× | 3.216 | 5.81× |
| Forward | Tower8, 256 × 7 | 136.608 | 6.745 | 20.15× | 8.591 | 16.49× |
| Forward | Tower8, 256 × 8 | 155.911 | 1.198 | 130.68× | 2.676 | 58.12× |
| Forward | Tower8, 256 × 15 | 278.521 | 7.055 | 39.52× | 8.486 | 32.86× |
| Forward | Tower8, 256 × 16 | 296.740 | 1.375 | 215.64× | 2.792 | 106.27× |
| Forward | Tower8, 256 × 17 | 314.771 | 2.271 | 138.62× | 3.719 | 85.20× |
| Forward | Tower8, 256 × 31 | 572.740 | 7.896 | 72.52× | 9.333 | 61.35× |
| Forward | Tower8, 256 × 32 | 546.042 | 2.125 | 256.88× | 3.583 | 153.58× |
| Forward | Tower8, 256 × 64 | 1182.917 | 3.625 | 325.94× | 5.083 | 232.68× |
| Forward | Tower8, 256 × 256 | 4731.458 | 12.875 | 367.19× | 14.479 | 327.24× |
| Forward | Tower16, 256 × 1 | 57.404 | 2.756 | 20.83× | 4.220 | 13.60× |
| Forward | Tower16, 256 × 16 | 920.635 | 4.916 | 187.32× | 6.354 | 144.85× |
| Forward | Tower16, 4096 × 1 | 1377.833 | 45.229 | 30.46× | 47.375 | 29.07× |
| Forward | Tower16, 4096 × 3 | 4133.188 | 108.854 | 38.04× | 110.167 | 37.48× |
| Forward | Tower16, 4096 × 8 | 11012.208 | 63.605 | 173.07× | 68.501 | 168.13× |
| Forward | Tower16, 4096 × 15 | 21592.541 | 204.417 | 110.12× | 206.250 | 109.22× |
| Forward | Tower16, 4096 × 16 | 21193.041 | 95.374 | 222.61× | 96.791 | 218.92× |
| Forward | Tower16, 4096 × 17 | 22504.937 | 128.417 | 176.54× | 130.333 | 172.61× |
| Forward | Tower16, 4096 × 32 | 40945.395 | 164.313 | 248.52× | 166.292 | 244.91× |
| Forward | Tower16, 4096 × 64 | 85551.188 | 330.688 | 264.77× | 332.834 | 263.71× |
| Forward | Tower16, 65536 × 1 | 26984.770 | 682.313 | 39.56× | 691.563 | 39.02× |
| Forward | Tower16, 65536 × 16 | 436545.042 | 1720.104 | 253.52× | 1726.458 | 252.98× |
| Inverse | Tower8, 256 × 1 | 19.439 | 1.786 | 10.92× | 3.269 | 5.95× |
| Inverse | Tower8, 256 × 7 | 137.542 | 6.646 | 20.68× | 8.412 | 16.88× |
| Inverse | Tower8, 256 × 8 | 150.400 | 1.093 | 136.97× | 2.521 | 59.70× |
| Inverse | Tower8, 256 × 15 | 280.382 | 6.930 | 40.43× | 8.368 | 33.55× |
| Inverse | Tower8, 256 × 16 | 299.781 | 1.323 | 225.72× | 2.792 | 107.55× |
| Inverse | Tower8, 256 × 17 | 317.677 | 2.281 | 139.28× | 3.708 | 85.63× |
| Inverse | Tower8, 256 × 31 | 578.396 | 7.771 | 74.40× | 9.208 | 62.79× |
| Inverse | Tower8, 256 × 32 | 570.500 | 2.041 | 280.67× | 3.500 | 164.36× |
| Inverse | Tower8, 256 × 64 | 1191.854 | 3.458 | 346.05× | 4.875 | 244.35× |
| Inverse | Tower8, 256 × 256 | 4766.395 | 11.917 | 399.97× | 13.500 | 353.80× |
| Inverse | Tower16, 256 × 1 | 58.035 | 2.733 | 21.35× | 4.184 | 13.89× |
| Inverse | Tower16, 256 × 16 | 940.333 | 4.271 | 220.00× | 5.729 | 163.92× |
| Inverse | Tower16, 4096 × 1 | 1399.229 | 44.312 | 31.57× | 46.479 | 30.07× |
| Inverse | Tower16, 4096 × 3 | 4238.750 | 106.750 | 39.68× | 108.355 | 39.09× |
| Inverse | Tower16, 4096 × 8 | 11824.354 | 59.209 | 200.43× | 62.229 | 193.64× |
| Inverse | Tower16, 4096 × 15 | 21130.333 | 177.792 | 118.91× | 179.979 | 117.46× |
| Inverse | Tower16, 4096 × 16 | 21677.709 | 82.730 | 262.44× | 84.646 | 256.42× |
| Inverse | Tower16, 4096 × 17 | 23508.063 | 119.916 | 198.45× | 123.084 | 193.25× |
| Inverse | Tower16, 4096 × 32 | 41587.604 | 140.625 | 295.94× | 142.146 | 292.34× |
| Inverse | Tower16, 4096 × 64 | 87764.583 | 279.334 | 323.24× | 282.250 | 320.52× |
| Inverse | Tower16, 65536 × 1 | 27546.771 | 667.896 | 41.28× | 676.333 | 40.72× |
| Inverse | Tower16, 65536 × 16 | 455587.438 | 1515.022 | 298.79× | 1526.229 | 296.01× |

### Partial-vector follow-up

The [initial run](small/initial-summary.tsv) padded a half-block only when its entire length was 1, 2, 4 or 8. The high cost of the scalar tail at irregular widths prompted the change above. Each column pair in this table comes from a separate round of measurements with the ordinary batch method as its own control. The ordinary times varied across sessions, so each speedup uses the control in its own session.

| Forward workload | Initial µs | Initial vs ordinary | All tails padded µs | Padded vs ordinary |
| --- | ---: | ---: | ---: | ---: |
| Tower8, 256 × 7 | 34.150 | 3.37× | 6.745 | 20.15× |
| Tower8, 256 × 15 | 49.403 | 4.97× | 7.055 | 39.52× |
| Tower8, 256 × 17 | 8.396 | 33.19× | 2.271 | 138.62× |
| Tower8, 256 × 31 | 51.239 | 10.11× | 7.896 | 72.52× |
| Tower16, 4096 × 3 | 946.854 | 3.70× | 108.854 | 38.04× |
| Tower16, 4096 × 15 | 2502.625 | 7.08× | 204.417 | 110.12× |
| Tower16, 4096 × 17 | 465.541 | 42.53× | 128.417 | 176.54× |

Irregular widths remain noticeably costlier. For example, 15 Tower16 columns take over twice as long as 16 at 4,096 points. When the caller controls layout, including an extra zero column at input can be worthwhile. These measurements exclude the cost of changing an existing layout.

## Evidence and limits

The [field tests](../../crates/field/tests/tower_butterflies.rs) include every Tower8 operand pair, Tower16 coordinate vectors, lengths across vector boundaries, zero, one and a length mismatch. The [polynomial tests](../../crates/polynomial/tests/small_ntt.rs) cover arbitrary directions, singleton domains, shifts, selected widths from one through 64, overflow and unchanged invalid buffers. Full-domain tests check known linear polynomials at all 256 Tower8 points and distinguish both top-level cosets at all 65,536 Tower16 points. The field example checks direct products at every point of small domains, the entire log table, every Tower16 factor on all 16 binary basis vectors, scalar agreement and restoration of the original input. The public benchmark checks all output words and inverts each result before sampling.

The machine was an Apple M1 MacBook Air with 8 GiB, macOS 26.6.2, Rust 1.92.0 (`ded5c06cf`), LLVM 21.1.3, `aarch64-apple-darwin`. The ordinary API was present at `341e640961bd2ef26ce75a494467f9f17face9b5`. The field experiment and initial partial-vector method correspond to `64d6d0acfca0d44129471ba529b6a68aa8439fd8`. The final comparison used the added partial-vector path and stricter layout checks, both included in `779dabd`. The timing run preceded the unrelated Binary64 paired-product changes in that commit. All comparisons use a single release executable per experiment with both methods compiled together and no extra flags. The speedups cover these kyet kernels on this host. We have no matched external small-field performance result.

Each transform case uses 11 rounds in each of two processes. The second process reverses case order and method order within each round. The starting method rotates across rounds. For the API runs the direction order also reverses. Each round measures `ceil(65536 / (N·W·log₂(N)))` independent in-place transforms per method, dividing by that count. Input copies, allocations and result checks occur outside timing, except for explicit setup rows. Setup includes creation and destruction. The data stream is xorshift64 seeded with `0xffc7451a8e63019b` and includes explicit zeros and all-ones words. Times are medians, and speedups are medians of matched baseline-to-candidate ratios. No outliers are discarded. The OS controls core placement and frequency.

The field driver retains all competing tables, the N−1 factors and an input buffer. During timing it also holds one fresh work buffer per repetition. During checking it holds a reference and one candidate output. The API driver keeps the ordinary plan, a prepared plan, source and reference, the work buffers, and in the preparation case one more table during a call. Counts exclude small descriptors, saved timings and allocator overhead. Both libraries passed compile checks for `wasm32-unknown-unknown` and `x86_64-apple-darwin`. Only the host AArch64 implementation received the performance measurements.

## Reproduction

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
cargo test --locked --release --test tower_butterflies --test small_ntt
cargo test --locked --release --example ntt_small
cargo build --locked --release --example ntt_small --example ntt_small_batch
out=$(mktemp -d)
for kind in field api
do
    bin=target/release/examples/ntt_small
    if [ "$kind" = api ]; then bin=target/release/examples/ntt_small_batch; fi
    "$bin" > "$out/$kind-a.tsv"
    "$bin" --reverse > "$out/$kind-b.tsv"
    python3 reports/additive-ntt/small/reduce.py "$out/$kind-a.tsv" "$out/$kind-b.tsv" \
      > "$out/$kind-summary.tsv"
done
```

The [reducer](small/reduce.py) checks every saved median and joins matching samples. To reproduce the initial API series, use the same `ntt_small_batch` command pair at `64d6d0a` and reduce those captures separately with the reducer from the report checkout. The archived [field summary](small/field-summary.tsv) and [API summary](small/api-summary.tsv) include quartiles. The [capture directory](small/) also includes all raw timings.
