# kyet

kyet is a Rust library for binary-field arithmetic and polynomial operations used in zero-knowledge proof systems. `kyet-field` provides portable CPU arithmetic for binary fields through degree 128. `kyet-polynomial` provides dense univariate and multilinear polynomials in coefficient and evaluation form, with operations such as multilinear folding and evaluation over extension fields.

[`kyet-sumcheck`](crates/sumcheck/README.md) provides interactive sumcheck for arithmetic circuits over borrowed Boolean, Binary64 and Quadratic128 tables. Run `cargo run -p kyet-sumcheck --example interactive` for a deterministic public-witness example. Use the [prover selection guide](crates/sumcheck/README.md#choosing-a-prover) for prepared claims, structured inputs and explicit execution strategies. For repeated subexpressions, [compile a reusable circuit plan](crates/sumcheck/README.md#reusing-a-circuit-plan). The [selector example](crates/sumcheck/examples/selectors.rs) shows how to combine Boolean columns while checking their individual openings. See the [sumcheck memory guide](crates/sumcheck/memory.md) for peak storage and the [crate guide](crates/sumcheck/README.md) for the optional `parallel` feature.

All three crates support `no_std`. Dense polynomials and sumcheck require `alloc`. Field arithmetic is variable-time.

## API guide

From the workspace root, build the local API reference and run its examples with stable Rust.

```sh
cargo doc --workspace --no-deps
cargo test --workspace --doc
```

Open `target/doc/kyet_field/index.html`, `target/doc/kyet_polynomial/index.html` or `target/doc/kyet_sumcheck/index.html`. The crate introductions show how to [choose a field representation](crates/field/src/lib.rs) and [fold a multilinear polynomial at an extension-field point](crates/polynomial/src/lib.rs).

| To work with | Start with |
| --- | --- |
| Scalar arithmetic, inversion, and mixed products | [`Field` and `ExtensionField`](crates/field/src/traits.rs) |
| Coefficients and values at distinct points | [`UnivariatePoly` and its dense implementations](crates/polynomial/src/univariate.rs) |
| Polynomial products, long division, and division by `X - r` | [`UnivariateCoefficientPolynomial`](crates/polynomial/src/univariate.rs) |
| Boolean tables, variable order, and folding | [`MultilinearPoly` and its dense implementations](crates/polynomial/src/multilinear.rs) |
| Weighted sums in either multilinear basis and pointwise products on the cube | [Dense multilinear arithmetic](crates/polynomial/src/multilinear.rs) |
| Reusing weights across tables at the same point | [`equality_hypercube`](crates/polynomial/src/equality.rs) |
| Interactive proofs and terminal obligations | [Sumcheck](crates/sumcheck/src/lib.rs) and [example](crates/sumcheck/examples/interactive.rs) |

## Field conversions

The [field conversions](crates/field/src/conversions.rs) connect `Binary64` and `Tower64` in both directions and all pairs of `Binary128`, `Quadratic128`, and `Tower128`. The ordinary methods scan fixed columns. The `_public` variants use input-indexed byte tables for public data only.

## Performance

The goal is to give proof-system builders reusable primitives with clear mathematical contracts and predictable memory costs. Near-term work focuses on measuring the runtime and scratch space of multilinear folding and evaluation on the CPU. Those measurements and downstream workloads will guide encoding and possible Metal acceleration.

See the [CPU benchmark guide](benches/README.md) for per-operation and end-to-end workloads, cross-library comparisons, and saved baselines.
