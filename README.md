# kyet

kyet is a Rust library for binary-field arithmetic and polynomial operations used in zero-knowledge proof systems. `kyet-field` provides portable CPU arithmetic for binary fields through degree 128. `kyet-polynomial` provides dense univariate and multilinear polynomials in coefficient and evaluation form, with operations such as multilinear folding and evaluation over extension fields.

Both CPU crates support `no_std`. Dense polynomial storage requires `alloc`. Field arithmetic is variable-time. The optional [`kyet-metal`](crates/metal/README.md) crate provides synchronous batch operations on Apple Silicon Macs.

## API guide

From the workspace root, build the local API reference and run its examples with stable Rust.

```sh
cargo doc --workspace --no-deps
cargo test --workspace --doc
```

Open `target/doc/kyet_field/index.html` or `target/doc/kyet_polynomial/index.html`. The crate introductions show how to [choose a field representation](crates/field/src/lib.rs) and [fold a multilinear polynomial at an extension-field point](crates/polynomial/src/lib.rs).

| To work with | Start with |
| --- | --- |
| Scalar arithmetic, inversion, and mixed products | [`Field` and `ExtensionField`](crates/field/src/traits.rs) |
| Coefficients and values at distinct points | [`UnivariatePoly` and its dense implementations](crates/polynomial/src/univariate.rs) |
| Polynomial products, long division, and division by `X - r` | [`UnivariateCoefficientPolynomial`](crates/polynomial/src/univariate.rs) |
| Boolean tables, variable order, and folding | [`MultilinearPoly` and its dense implementations](crates/polynomial/src/multilinear.rs) |
| Weighted sums in either multilinear basis and pointwise products on the cube | [Dense multilinear arithmetic](crates/polynomial/src/multilinear.rs) |
| Reusing weights across tables at the same point | [`equality_hypercube`](crates/polynomial/src/equality.rs) |

## Field conversions

The [field conversions](crates/field/src/conversions.rs) connect `Binary64` and `Tower64` in both directions and all pairs of `Binary128`, `Quadratic128`, and `Tower128`. The ordinary methods scan fixed columns. The `_public` variants use input-indexed byte tables for public data only.

## Performance

The goal is to give proof-system builders reusable primitives with clear mathematical contracts and predictable memory costs. Compare the CPU reference with explicit Metal calls on the intended input layout and batch size. Include packing, weight preparation, synchronization and result storage when the caller pays for them.

See the [CPU benchmark guide](benches/README.md) for per-operation and end-to-end workloads, cross-library comparisons, and saved baselines. The [Metal benchmark guide](benches/metal-guide.md) covers device checks, GPU intervals, memory and end-to-end comparisons.
