# kyet

kyet is a Rust library for binary-field arithmetic and polynomial operations used in zero-knowledge proof systems. `kyet-field` provides portable CPU arithmetic for binary fields through degree 128. `kyet-polynomial` provides dense univariate and multilinear polynomials in coefficient and evaluation form, with operations such as multilinear folding and evaluation over extension fields.

Both crates support `no_std`. Dense polynomial storage requires `alloc`. Field arithmetic is variable-time.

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
| Evaluation, interpolation and systematic Reed–Solomon extension on binary subspaces | [`AdditiveNtt`](crates/polynomial/src/additive.rs) |
| Boolean tables, variable order, and folding | [`MultilinearPoly` and its dense implementations](crates/polynomial/src/multilinear.rs) |
| Weighted sums in either multilinear basis and pointwise products on the cube | [Dense multilinear arithmetic](crates/polynomial/src/multilinear.rs) |
| Reusing weights across tables at the same point | [`equality_hypercube`](crates/polynomial/src/equality.rs) |

## Additive NTTs

Build a reusable plan with `AdditiveNtt::<Binary64>::cantor(log_size, shift)` or supply independent directions with `AdditiveNtt::new(&basis, shift)`. Point zero is the shift. Each set bit of a point index adds the corresponding direction. The [crate guide](crates/polynomial/src/lib.rs) includes a runnable example.

- Use `evaluate` and `interpolate` for monomial polynomials. Use `forward` and `inverse` to transform a full table of normalized novel-basis coefficients in place without heap scratch.
- Use `forward_padded` for a shorter coefficient table and `extend` for a systematic encoding of a prefix of evaluations. Both write a caller-supplied buffer.
- Interleave columns at `row * width + column` for `forward_batch` and `inverse_batch`. For public Tower8 and Tower16 domains, `prepare_batch` can reuse byte-field multiplication tables. Use `forward_ext` and `inverse_ext` for extension coefficients on a base-field domain.
- For repeated Binary64 or Binary128 transforms on a public affine domain, `prepare_radix4` uses O(√n) cached factors. The prepared plan also provides `forward_parallel` and `inverse_parallel` with the optional `parallel` feature. `prepare_monomial` separately caches the power tables for repeated general-direction basis changes.
- For native Tower64 or Tower128 data, `prepare_tower_bytes` on a binary plan returns a direct, scratch-free plan for canonical unshifted Cantor prefixes of up to 512 points. Other domains can use `forward_tower` and `inverse_tower` with conversion scratch.
- The optional `parallel` feature enables Rayon for large, single-column transforms and requires `std`. The serial API works with `no_std` and `alloc`.

The [algorithm and storage guide](reports/additive-ntt/algorithm.md) gives the coefficient conventions, error cases and buffer sizes.

## Field conversions

The [field conversions](crates/field/src/conversions.rs) connect `Binary64` and `Tower64` in both directions and all pairs of `Binary128`, `Quadratic128`, and `Tower128`. Ordinary scalar methods scan fixed columns. Slice methods between binary and tower coordinates can use NEON register shuffles. The `_public` variants use input-indexed byte tables for public data only.

## Performance

The [million-point study](reports/additive-ntt/million.md) compares Binary64 and Binary128 with optimized upstreams and reports setup, scratch space and regressions. The [additive NTT report](reports/additive-ntt/README.md) covers the Apple M1 schedule search, comparison with Plonky3 and Binius64, coordinate changes, parallel scaling, and standalone Metal experiments.

See the [CPU benchmark guide](benches/README.md) for per-operation and end-to-end workloads, cross-library comparisons, and saved baselines.
