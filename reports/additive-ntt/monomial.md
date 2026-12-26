# Transforms from ascending monomial coefficients

**Keep the separate iterative converter.** All 70 candidate medians were slower here. The fastest alternatives came close when the local transform used at least eight dimensions. Going all the way to single-bit recursion added substantial overhead. Several cutoffs execute the same code on small inputs, giving some indication of timing noise. This experiment compares complete implementations. Twiddle storage and butterfly scheduling also differ, so it cannot isolate recursion overhead.

| Operation | Binary64 points | Library µs | Alternative µs | Paired speedup |
| --- | ---: | ---: | ---: | ---: |
| Forward, sparse | 65,536 | 1,132.38 | 1,737.96 | 0.649× |
| Forward, recursive to one bit | 65,536 | 1,140.13 | 1,930.40 | 0.587× |
| Forward, cutoff 8 | 65,536 | 1,134.27 | 1,226.58 | 0.919× |
| Forward, cutoff 32 | 65,536 | 1,127.56 | 1,230.85 | 0.922× |
| Inverse, cutoff 8 | 65,536 | 1,050.58 | 1,157.56 | 0.898× |
| Forward, cutoff 8 | 1,048,576 | 20,467.94 | 22,047.90 | 0.932× |
| Inverse, cutoff 8 | 1,048,576 | 19,089.52 | 22,893.19 | 0.901× |

The [driver](../../crates/polynomial/examples/ntt_monomial.rs) uses a shifted Cantor domain with shift bits `0x7003_e32a_706e_5bc4`. Its deterministic full-field coefficients have degree below the domain size. See the [derivation and literature](algorithm.md#monomial-conversion).

- **Library** converts the entire vector with iterative Taylor expansion and runs the fused compact-plan transform. The reverse operation interpolates and converts the whole vector back.
- **Cut 0** interleaves division and evaluation one dimension at a time. In characteristic two, the nonzero terms of the ith iterate of X²+X have exponents 2ʲ indexed by submasks j of i. The leading term is implicit. This gives a sparse division with XOR updates only.
- **Cuts 1, 2, 4, 8, 16, 32** split the dimension at the largest power of two strictly below it. A binary Taylor expansion separates the high and low variables. Evaluate the high columns, then recurse on the resulting independent rows. The inverse reverses the order. At or below the cutoff the converter and staged transform execute separately on a local tile.

All candidates use a reusable n−1 word twiddle table, constant field temporaries and up to O(log m) recursive stack frames for m dimensions. At 2²⁰ points this adds almost 8 MiB beyond the 8 MiB data buffer. The control stores 231 field elements in its plan plus vector metadata. No timed call allocates. The harness also retains inputs, the polynomial, evaluations and the working vector.

## Verification and reproduction

Each direction checks exact agreement over the full table before sampling and after every timed call. Three evaluation indices per size are independently checked by Horner. The example test also exercises dimensions 0 through 13. Sizes 2⁸, 2¹², 2¹⁶, 2¹⁸ and 2²⁰ use 11 alternating pairs in each of two orders. The [summary](monomial/summary.tsv) contains all 1,540 pairs as medians and quartiles, with separate [ascending](monomial/forward.tsv) and [descending](monomial/reverse.tsv) captures. Both files include both transform directions. Each ratio divides library time by candidate time within a pair. Resets, allocation and verification are outside the timer.

Measured on the M1 with Rust 1.92.0. The driver was compiled with `rustc --edition 2024 -O` against the release libraries from `3813da7` with the parallel feature available, on one thread. Use a clean checkout of that revision to reconstruct the measured control. The current library also accepts the example.

```sh
set -eu
d=reports/additive-ntt/monomial
out=$(mktemp -d)
git worktree add --detach "$out/ref" 3813da76f7cea0848fdf27710bd39748f5db42fd
cargo build --manifest-path "$out/ref/Cargo.toml" --locked --release -p kyet-polynomial --features parallel
libs="$out/ref/target/release"
rustc --edition 2024 -O crates/polynomial/examples/ntt_monomial.rs \
    --extern kyet_field="$(find "$libs/deps" -name 'libkyet_field-*.rlib' | head -1)" \
    --extern kyet_polynomial="$libs/libkyet_polynomial.rlib" -L "$libs/deps" -o "$out/mono"
"$out/mono" > "$out/forward.tsv"
"$out/mono" --reverse > "$out/reverse.tsv"
jq -nRr -f "$d/summary.jq" "$out/forward.tsv" "$out/reverse.tsv"
```
