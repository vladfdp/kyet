# Additive NTTs on Apple M1

**Kyet won 141 of 168 comparable serial workloads in each of two builds. The 5× target against the fastest tested peer was not reached.** With thin link-time optimization (LTO), the median lead for a single polynomial on the common Cantor domain was **1.31× in Binary64** and **1.44× in Binary128**. Each median covers 16 cases, combining forward and inverse, two shifts and four input sizes. The best common-domain serial ratio was **2.42×**, for a small systematic encoding. Eight-column Binary64 and Tower128 remain weaker.

This report covers [the final library at 779dabd](https://github.com/vladfdp/kyet/commit/779dabd50327ef70799ec7609721cdda2b16debd). The original [main at ae42fa2](https://github.com/vladfdp/kyet/commit/ae42fa258b8f3d77919b238bc7ee72fe58d6cdba) provided Horner evaluation and Newton interpolation on arbitrary points. It had no additive NTT. The internal comparisons use a staged transform, and the external comparisons execute pinned versions of Plonky3 and Binius64. Each measures a different question.

## What to use

| Input | Recommended starting point | Tradeoff |
| --- | --- | --- |
| Monomial coefficients | `AdditiveNtt::<Binary64>::cantor(m, shift)` then `evaluate` | One allocated output. The Cantor chain allows an XOR-only basis conversion. |
| Normalized novel coefficients or evaluations | `forward` or `inverse` | In place, O(1) field scratch, no bit reversal. An m-dimensional Cantor plan stores (m+1)(m+2)/2 field elements. |
| Consumer-defined affine domain | `AdditiveNtt::new(&basis, shift)` | Checks linear independence. A general basis can make monomial conversion more expensive. |
| Short message | `extend` for evaluations or `forward_padded` for coefficients | Writes n caller-owned elements and skips redundant work. The two input conventions differ. |
| Extension coefficients on a base domain | `forward_ext`, `inverse_ext` | Mixed products. No table of embedded twiddles. |
| Interleaved columns | `forward_batch`, `inverse_batch` | Entry j of column c is at j × width + c. All columns share the plan. |
| Public Tower8 or Tower16 domain | `prepare_batch` then the batch methods | 8 KiB table on little-endian NEON. Multiples of 16 columns avoid partially filled vectors. |
| Tower64 or Tower128 data | `forward_tower` or `inverse_tower` on a binary plan | Includes two coordinate changes and n binary scratch entries. Map the original directions and shift as well. |
| Large single polynomial | Optional `parallel` feature and `forward_parallel` or `inverse_parallel` | Requires Rayon and std. Scheduling can dominate small transforms. |

The full [algorithm, proof sketches and storage guide](algorithm.md) defines the normalization, indexing, division and edge cases. The [runnable example](../../crates/polynomial/src/lib.rs) evaluates a monomial polynomial, extends a prefix and interpolates back. These arithmetic implementations are variable-time. `_public` coordinate changes index memory by input bytes. Use them only when all inputs and outputs are public.

## Strongest serial baselines

These rows use the **same thin-LTO build for every library**, one thread, the unshifted Plonky3 Cantor domain and the fastest measured peer for the exact operation. Times in µs include all columns. The ratio is the median of 20 within-pair speedups. The [full comparison](final/README.md) includes default builds, both shifts, other bases, all peer choices, outliers, memory boundaries and parallel results.

| Workload | Field and points | External µs | kyet µs | Speedup |
| --- | --- | ---: | ---: | ---: |
| Forward | Binary64, 65,536 | Plonky3 399.96 | 334.40 | 1.196× |
| Inverse | Binary64, 65,536 | Plonky3 404.77 | 327.92 | 1.229× |
| Forward | Binary128, 65,536 | Binius64 1,005.31 | 830.02 | 1.195× |
| Inverse | Binary128, 65,536 | Plonky3 1,183.08 | 840.79 | 1.403× |
| Forward | Binary64, 1,048,576 | Plonky3 9,130.42 | 7,064.13 | 1.253× |
| Forward | Binary128, 1,048,576 | Binius64 18,131.81 | 15,751.33 | 1.145× |
| Eight-column forward | Binary64, 65,536 | Plonky3 2,689.48 | 2,665.25 | 1.009× |
| Eight-column inverse | Binary64, 65,536 | Plonky3 2,588.08 | 2,680.35 | 0.967× |
| Eight-column forward | Binary128, 65,536 | Plonky3 7,525.29 | 5,446.54 | 1.422× |
| Systematic extension | Binary64, 16,384 → 65,536 | Plonky3 569.00 | 357.83 | 1.584× |
| Systematic extension | Binary128, 16,384 → 65,536 | Plonky3 1,396.56 | 828.92 | 1.692× |

The transform rows use a prepared plan and warm input. Setup, resets and data allocation are outside those timers. Both extension rows include allocation. The peer consumes the message, so a copy from the borrowed input counts. The 168 common workloads exclude four cases on Binius64's own chain with different directions. Selecting the lowest speedup against any matched peer instead of selecting the lowest external time gives 140 wins in both serial builds. Neither selection proves a universal ranking.

## What changed the implementation

| Experiment | Observation and decision |
| --- | --- |
| [2,106 CPU schedules](search.md) | 31,277 paired observations including controls, 17 finalists. Fusing two layers and finishing with eight-point leaves reached 1.35× at 2²⁰ points against the full-table control. Unrolling by two lost on all 324 screened configurations using it. |
| [77 field-kernel variants](hardware.md) | Paired PMULL products and register correction were competitive without doubling the twiddle footprint. The integrated kernel pairs forward columns and retains the inverse schedule. |
| [Matched library revisions](revisions/README.md) | Three pairs of 56 cases and three further pairs of 23. Pairing improved 65,536-point Binary64 forward by 1.16× and the eight-column version by 1.22× over the preceding optimized revision. |
| [Monomial alternatives](monomial.md) | None of 70 sparse or recursive cases beat separate iterative conversion and evaluation. Setup and output allocation were held outside these timers. |
| [Conversions and scaling](costs.md) | Register shuffles made a 65,536-word tower round trip 5.91× faster at degree 64. The gain including the NTT was 2.74×. At 2²² points eight workers yielded 3.91× against serial Binary64. |
| [Small fields](small.md) | For 256 × 256 Tower8 and 4,096 × 64 Tower16, the vector experiment beat an internal public scalar lookup by 9.71× and 5.55× forward. That scalar lookup won at width one. The public prepared API, setup times and generic recursive baseline are tabulated separately. |
| [Metal](metal.md) | 14,490 GPU executions passed exact checks. At 2²⁰ points the best resident path reached 1.20× against the paired C control, falling to 0.93× with fresh buffers. Metal remains a standalone experiment. |
| [External baselines and source review](comparison.md) | 10,880 initial timing pairs, including tower-coordinate and Binius64 build controls. Thin LTO removed a misleading double-digit gap against Binius64. |
| [Final external retest](final/README.md) | 15,360 additional timing pairs. With thin LTO, kyet won 32/32 common Cantor cases with four workers and 28/32 with eight. All four losses were Binary64 at 65,536 points. |

## Correctness, scope and reproduction

All timings were on one Apple M1 MacBook Air with four performance and four efficiency cores, 8 GiB and macOS 26.6.2. CPU frequency, core placement and external load were uncontrolled. Use the matched ratios within each experiment. Neither the absolute times nor the relative gains transfer automatically to other machines. The CPU reference uses stable Rust 1.92.0. The independent upstream comparison uses Rust 1.100.1 for all participants. Each chapter lists its revisions, commands, timing boundary and raw output. Use Python 3.10 or later and jq. Unset custom Cargo target directories for commands that use `target/` directly.

[Polynomial tests](../../crates/polynomial/tests/additive.rs) compare with direct products, Horner and Newton, exhaust all 6,144 combinations of inputs, ordered bases and shifts at full dimension over the four-element field, and check mixed fields, padding, cosets, failures before mutation and parallel execution. [Tower tests](../../crates/polynomial/tests/small_ntt.rs) check known polynomials at all 256 and 65,536 points. [Field tests](../../crates/field/tests/reference.rs) compare reduced products against independent bitwise arithmetic. The [basis checks](../../crates/field/tests/conversions.rs) exercise every column and scalar tail. The Lean references inform the algebraic contracts. No Rust, intrinsic or GPU implementation was formally verified.

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo test --locked --workspace --all-features
cargo test --locked --release --workspace --all-features --examples
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --workspace --no-deps
RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --workspace --all-features --no-deps
cargo check --locked --workspace --target wasm32-unknown-unknown
cargo check --locked --workspace --target x86_64-apple-darwin
python3 -B -m unittest discover -s benches
```

All checks above passed. The field and transform integration suites also passed in optimized builds on the host with PMULL enabled and disabled. Cross-target checks are compile-only. The [research notes](comparison.md#mathematical-and-implementation-references) distinguish measured implementations from papers, code and documentation inspected only. The finite sweep does not exhaust every algorithm, field, layout, machine or compiler option.

The next experiments with concrete regressions are an inverse-specific packed Binary64 kernel, fusing the Tower128 coordinate maps into the first and last passes, and matching a small-field peer with identical native coordinates. For the GPU, a downstream workload that keeps several operations resident would give a more useful test of amortization.
