# kyet-metal

`kyet-metal` runs batched multilinear folds and evaluations on an Apple Silicon Mac. It also exposes experiments for equality weights and field basis changes. The [field](../field/src/lib.rs) and [polynomial](../polynomial/src/lib.rs) crates remain independent CPU implementations with `no_std` support.

The native API requires an `aarch64-apple-darwin` build, an Apple7 or newer GPU and runtime support for Metal Shading Language 3.0. `MetalContext::new()` compiles the embedded [shaders](shaders/). The context builds pipelines on demand and runs one synchronous operation at a time. Reuse it across calls.

## Bind a variable and evaluate a batch

Each dense table stores arbitrary `Binary64` values on a Boolean hypercube. A batch must contain at least one table, all of the same power-of-two length. Coordinate zero is the low index bit. A fold binds it by combining adjacent values `a, b` at a shared `Quadratic128` challenge `r`, giving `a + r · (b − a)`. The remaining variables shift down by one.

```rust
use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn main() -> Result<(), Error> {
    let (zero, one) = (Binary64::ZERO, Binary64::ONE);
    let tables = [
        Table::from_evaluations(vec![zero, one, one, zero]).unwrap(),
        Table::from_evaluations(vec![one, one, zero, zero]).unwrap(),
    ];
    let r = Quadratic128::new(zero, one);
    let point = [r, Quadratic128::ONE];
    let mut gpu = MetalContext::new()?;
    let batch = gpu.pack(&tables)?;

    let folded = gpu.fold_ext(&batch, r)?.unwrap();
    assert_eq!(folded.shape(), (2, 2));
    assert_eq!(gpu.read(&folded)?[0], tables[0].fold_ext(r).unwrap());
    gpu.release(folded)?;

    let expected = tables.map(|t| t.evaluate_ext(&point).unwrap());
    assert_eq!(expected, [r + Quadratic128::ONE, Quadratic128::ZERO]);
    assert_eq!(gpu.evaluate_ext(&batch, &point)?, expected);
    assert_eq!(gpu.evaluate_ext_owned(batch, &point)?, expected);
    Ok(())
}
```

A fold on singletons returns `Ok(None)`. An empty evaluation point embeds each singleton as a constant. Otherwise the point must have exactly one coordinate per variable. Full evaluation returns one scalar per table in input order. For repeated calls starting from Rust tables, use `gpu.evaluate_tables(&tables, &point)`. It packs once per call and returns the input buffer to the pool. Reuse an explicit packed batch when the tables stay fixed.

## Evaluate packed bits at several known points

If every entry is zero or one, store 32 consecutive entries per word, least significant bit first. For points known together, upload the input once and submit all the dot products with one wait. The result is indexed by point, then table. Preparing a factor at split ten requires 10–26 variables for this operation. When a point depends on the previous answer, use `evaluate_bits_resident` for one point at a time.

```rust
use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};

fn main() -> Result<(), Error> {
    let mut gpu = MetalContext::new()?;
    // Two tables of 1,024 bits. The first is x_0 and the second is one.
    let mut words = [u32::MAX; 64];
    words[..32].fill(0xaaaa_aaaa);
    let batch = gpu.pack_bits(&words, 10)?;
    let one = Quadratic128::ONE;
    let r = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    let coordinates = [Quadratic128::ZERO, one, r, r + one];
    let mut factors = Vec::new();
    for x in coordinates {
        let mut point = [r; 10];
        point[0] = x;
        factors.push(gpu.prepare_factor(&point, 10)?);
    }
    let answers = gpu.evaluate_bits_many(&batch, &factors)?;
    gpu.release_bits(batch)?;
    assert_eq!(answers, coordinates.map(|x| vec![x, one]));
    Ok(())
}
```

With four points the partial buffers occupy half the packed input size in total. The context can cache four buffers. Returning the input to a full pool evicts one partial buffer. Keep the handle alive if the next call uses the same tables.

## Storage and ownership

`pack` copies into contiguous table-major storage. A producer can instead use `populate(count, len, fill)` to write the zeroed coefficient words of each table directly. Bit `i` represents the coefficient of `X^i`. Each quadratic result stores the constant coordinate first, then the linear coordinate. Each 64-bit coordinate uses its low 32-bit limb first. These native words have no wire-format contract.

`MetalBatch<F>` owns an allocation tied to its creating context. `read` makes a separate Rust copy. Pass a batch by reference to preserve it or by value to permit overwriting. A consuming call takes ownership even on error.

For `B` tables of length `N`, let `S = 8BN` bytes. Each mixed fold replaces two 8-byte values with one 16-byte result. The following bounds count active Metal table storage, including the packed input, for nonconstant tables.

| Call | Input use | Metal table bytes |
| --- | --- | ---: |
| `fold_ext` | Preserve input, separate output | 2S |
| `fold_ext_owned` | Replace each pair in its own slot | S |
| `evaluate_ext` or `evaluate_tables` on 1–4 tables of 16 variables, 32-lane pipeline | One GPU dot-product pass and a CPU finish | S + 8 KiB + 2 KiB per table |
| Other `evaluate_ext` or `evaluate_tables` calls | Preserve input, alternate two dense outputs | ≤ 2.5S |
| `evaluate_ext_owned` | Replace first pairs, then alternate with half-size scratch | ≤ 1.5S |
| `trial_owned` with `Layout::Separate` | Write a separate first output, then alternate with input | ≤ 2S |
| `trial_owned` with `Layout::Strided` | Keep only the left slot of each pair, doubling the stride | S |

The one-pass path also uses 2 KiB of CPU weights. Add any retained Rust source (`S`), materialized fold (`S`), returned scalars (`16B`), points, prepared maps and unused cached allocations. A borrowed fold can therefore reach `4S` before metadata and allocator overhead. The strided layout saves storage but leaves gaps between useful reads.

Use `release` to return a batch to the pool. The context retains up to four buffers, matched by exact byte size and storage mode. `retained_bytes()` counts those buffers and the cached conversion map. `clear()` drops them while preserving live batches, separately owned prepared challenges and compiled pipelines.

## Experiments and input visibility

The matrix example and integration tests use the experimental controls below. Ordinary folds and evaluations choose their own launch settings.

**Use input-indexed tables only for public values.** A public challenge does not make the pair differences public. The ordinary fold and evaluation paths use fixed-access spaced-bit Karatsuba. No path promises constant-time execution.

- `prepare` and `fold_prepared_public` compare masked shifts using 32-bit or 64-bit limbs, spaced-bit Karatsuba, a fixed scan, SIMD shuffles and four-bit windows. A window has 1, 2, 4, 8 or 16 positional rows of 256 bytes each. A prepared map belongs to its context and can be reused for the same challenge. Query `limits` before choosing SIMD widths per group. Use 1, 2 or 4 outputs per thread and one repetition for an ordinary fold. Higher repetitions form a dependency chain for measurement. Keep window lookups and the SIMD shuffle experiment restricted to public data.
- `trial` and `trial_owned` take an [`Evaluation`](src/evaluate.rs) configuration. A CPU finish gathers one residual table at a time, adding `16 · 2^remaining` bytes. Borrowed GPU-only trials can compare shared and private scratch with a separate shared result. Fusion requires known coordinates and borrowed storage. Early fusion binds the first two variables together. A tail of up to nine variables reduces one table per threadgroup, subject to pipeline limits. The regions must be disjoint. `stages` consumes a shared batch and reads each intermediate back separately for testing.
- `equality` returns the Boolean weights in table order. Each parent `w` produces `w + wr` and `wr` using one product, as in the CPU control `one_product`. For a nonempty point of length `n`, both the shared table and returned vector occupy `16 · 2^n` bytes.
- `convert` maps `Binary64 ↔ Tower64` or `Quadratic128 ↔ Binary128` using [`Direction`](src/conversions.rs). Pass `false` for fixed scans. Pass `true` only for public input words. `prepare_conversion` caches one direction and access mode. Fixed maps occupy 512 bytes or 2 KiB, and public byte tables occupy 16 KiB or 64 KiB. Conversion uses separate shared input and output buffers plus a returned vector. For at least 262,144 degree-128 elements the fixed scan reuses both buffers and applies eight columns per step to four outputs. Use `convert_fresh` for fresh allocations.

## Limits and checks

Use `device_info()` to inspect the maximum single allocation and recommended working set. Shared and private allocations draw from the same physical memory. Leave room for host vectors and other workloads. Large batches require caller-side partitioning. Device, compilation, context, shape, size, Metal allocation and execution errors are explicit. Some Rust vector allocations still use the standard infallible allocator. There is no automatic CPU retry.

Run the portable checks from the workspace root with `cargo test -p kyet-metal`. On a supported Mac, run the ignored hardware tests separately.

```sh
MTL_DEBUG_LAYER=1 cargo test -p kyet-metal -- --ignored --test-threads=1
```

Compare CPU and GPU calls on identical inputs. Separate cold context and pipeline creation from warm calls. `gpu_seconds()` reports the latest submitted command's interval when available. Calls without a dispatch can leave the prior interval in place. Measure elapsed time around packing, preparation, submission, completion and readback to compare complete workloads.

## Alternative algorithms

The following operations preserve the CPU field definitions. Only explicit calls to this crate use Metal. For the original ordered evaluation use `trial` with `Evaluation::default()`.

- `evaluate_factor` splits a point into low and high equality weights. It takes one GPU dot-product pass and finishes the smaller high vector on the CPU. Use `prepare_factor` and `evaluate_factor_prepared` to amortize the two small weight tables across batches at a fixed point.
- `evaluate_tiles` binds one to six coordinates with in-register shuffles and finishes the shared residual buffer in place on CPU. The control uses the original multiplication masks. Both require 32-lane SIMD groups.
- `evaluate_packed` reads ordinary Boolean tables packed low bit first in 32-bit words. `evaluate_sliced` instead reads panels of 32 tables with one bit from each table in every word. Both borrow their inputs. They require 10 to 26 variables. Their prepared variants use a split of ten. Packed batches of at least 2 MiB share weights across 16 rows per SIMD group. Smaller batches use a whole group per row. A general Binary64 input cannot use this shortcut.
- `pack_bits` copies packed Boolean words into a `PackedTables` handle. Evaluate with `evaluate_bits_resident` for one factor or `evaluate_bits_many` for several already known points. Use `prepare_factor(point, 10)` for each point. Both paths use two lanes per row and preserve the input. The latter submits one dispatch per factor, waits once and returns a vector of scalar vectors in point order, then table order. For P input bytes and m points, it needs mP/8 bytes of simultaneous shared scratch. Use the single-point method in a loop to keep scratch at P/8 bytes. Call `release_bits` when the shared input can return to the pool.
- `scan128` specializes the fixed-access degree-128 conversion to a constant-address map and recycles both shared buffers. `scan128_control` retains the general shader with the same allocation policy.
- `product_messages` computes the degree-two coefficients for the first sumcheck round over each consecutive pair of Binary64 tables. Receive the challenge **after** producing those messages. The preserved GPU batch can then be folded at that challenge. The transcript and later rounds belong to the caller.
- `additive::AdditivePlan` evaluates coefficients in the normalized subspace basis on the span of the low polynomial-basis bits. Use `transform` for the CPU path, or `prepare_additive` and `additive_fft` for repeated GPU calls. Zero-pad in this basis to evaluate a lower-degree polynomial over a larger subspace. Monomial coefficients require a separate basis conversion.

All these APIs report invalid shapes and propagate execution errors. The context retains its four-buffer cache after operations that recycle storage. Use `clear` between unrelated shapes when peak memory matters.
