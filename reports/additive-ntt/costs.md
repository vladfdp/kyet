# Conversion, allocation and thread scaling

The [paired driver](../../crates/polynomial/examples/ntt_costs.rs) measures how a caller starts and ends a transform. The same polynomial can cost very different amounts depending on its coordinates, how long scratch lives and whether a worker pool is already running. All results below are for a **shifted** Cantor domain and a single forward transform. The shift in binary coordinates is `0x1234fedc`. Both sides of every pair have identical native input and output types.

## Tower input and output

The ordinary tower path recursively multiplies in the native tower. The alternative uses a field isomorphism to map coefficients to polynomial coordinates, runs the fast transform there, then maps the results back. The maps preserve subspace products, their nonzero divisors and the shift. Both directions, the shift and the twiddles therefore describe exactly the same ordered domain. The driver also maps the directions and shift into tower coordinates for its independent native check.

At [3813da7](https://github.com/vladfdp/kyet/commit/3813da7) each coordinate change scanned scalar columns. The [first campaign](costs/summary.tsv) compares this path with ordinary tower multiplication and measures scratch allocation separately. These large ratios quantify the cost of the recursive implementation in kyet. The [external comparisons](comparison.md) use much stronger tower baselines.

| Workload | Field and points | Baseline µs | Alternative µs | Paired speedup |
| --- | --- | ---: | ---: | ---: |
| Native → binary with both scalar maps | Tower64, 4,096 | 12,453.94 | 111.65 | 111.690× |
| Native → binary with both scalar maps | Tower128, 4,096 | 39,226.40 | 339.54 | 120.103× |
| Reused → freshly zeroed and dropped scratch | Tower64, 4,096 | 111.38 | 112.15 | 0.993× |
| Reused → freshly zeroed and dropped scratch | Tower128, 4,096 | 324.96 | 328.56 | 0.998× |

The [second campaign](costs/maps-summary.tsv) uses the [341e640 bulk maps](https://github.com/vladfdp/kyet/commit/341e640) and the additional `--maps` cases. In a block of 16 words, each byte plane splits into two nibbles. A NEON register shuffle chooses each nibble's contribution to each output byte. The resulting byte planes are XORed and transposed back to words. Each direction has 2 KiB of read-only constants at 64 bits or 8 KiB at 128 bits. The memory addresses used by these maps are independent of coefficient bytes. Partial blocks retain scalar scans.

| Workload | Field and points | Baseline µs | Alternative µs | Paired speedup |
| --- | --- | ---: | ---: | ---: |
| Round trip only, scalar → bulk | Tower64, 65,536 | 1,440.00 | 244.38 | 5.913× |
| Round trip only, scalar → bulk | Tower128, 65,536 | 4,901.63 | 1,129.04 | 4.502× |
| Both maps and forward, scalar → bulk | Tower64, 65,536 | 1,891.21 | 693.19 | 2.738× |
| Both maps and forward, scalar → bulk | Tower128, 65,536 | 5,871.69 | 2,046.73 | 2.869× |
| Both maps and forward, bulk → public tables | Tower64, 65,536 | 708.94 | 666.75 | 1.033× |
| Both maps and forward, bulk → public tables | Tower128, 65,536 | 2,028.25 | 2,013.69 | 1.058× |
| Both maps and forward, bulk → public tables | Tower128, 256 | 6.21 | 6.36 | 0.997× |

The alternative `_public` maps index memory by operand bytes. Use them only when the coefficients **and** evaluations are public. The ordinary methods remain variable-time. A tower transform uses one tower input/output and one binary scratch buffer, each n elements. At 2²⁰ points this is 16 MiB total at degree 64, 32 MiB at degree 128, plus plan and fixed temporaries. The harness keeps extra copies for checking. A caller able to keep data in polynomial coordinates can avoid intermediate conversions across multiple operations.

## Parallel scaling

Each cell is serial time divided by time with a warmed Rayon pool. The timer includes `pool.install`, all task scheduling and joins. Input cloning and pool construction are excluded. At 4,096 points the public parallel method selects its serial fallback, so these rows also measure overhead of entering the pool from the driver. The host has four performance and four efficiency cores. Placement and clock frequencies were uncontrolled.

| Input | 2 workers | 4 workers | 6 workers | 8 workers |
| --- | ---: | ---: | ---: | ---: |
| Binary64, 4,096 | 0.766× | 0.776× | 0.723× | 0.721× |
| Binary64, 16,384 | 1.622× | 0.898× | 0.859× | 0.806× |
| Binary64, 65,536 | 1.902× | 2.271× | 1.992× | 1.817× |
| Binary64, 1,048,576 | 1.997× | 2.926× | 3.368× | 3.288× |
| Binary64, 4,194,304 | 1.923× | 2.749× | 3.454× | 3.909× |
| Binary128, 4,096 | 0.872× | 0.838× | 0.847× | 0.836× |
| Binary128, 16,384 | 1.750× | 1.521× | 1.609× | 1.452× |
| Binary128, 65,536 | 1.905× | 2.454× | 2.327× | 2.066× |
| Binary128, 1,048,576 | 1.995× | 3.205× | 3.633× | 3.255× |
| Binary128, 4,194,304 | 1.934× | 3.125× | 3.620× | 3.849× |

At 4,194,304 Binary64 values, serial and eight-worker medians were 51.51 and 13.58 ms. Their paired speedups had quartiles of 2.87× and 4.02×. The largest job had 64 MiB of Binary128 values in place, with no second field buffer in the kernel. Worker stacks and Rayon bookkeeping are extra. The driver keeps three copies of that table, about 192 MiB, to give each side the same initial conditions.

## Reproduction

The first campaign used Rust 1.92.0, default release options, Apple M1 and the `parallel` feature at `3813da7`. The second used the same target with the bulk maps and the updated driver, before the final paired Binary64 kernel. The script below reconstructs the respective algorithms. The current checkout can also run all modes. Build and setup are excluded. Each case warms and verifies one transform, then times 15 alternating pairs per size order. A timed group uses max(1, 2048/n) consecutive transforms on each side. All outputs are checked after each group. Results are medians over 30 pairs with no filtering. Ratios are computed per pair and can differ from ratios of medians. Small effects can change with machine load.

```sh
set -eu
d=reports/additive-ntt/costs
out=$(mktemp -d)
git worktree add --detach "$out/first" 3813da76f7cea0848fdf27710bd39748f5db42fd
git worktree add --detach "$out/maps" 64d6d0a
cp crates/polynomial/examples/ntt_costs.rs "$out/maps/crates/polynomial/examples/"
for build in first maps
do
    cargo build --manifest-path "$out/$build/Cargo.toml" --locked --release \
        -p kyet-polynomial --example ntt_costs --features parallel
done
"$out/first/target/release/examples/ntt_costs" > "$out/forward.tsv"
"$out/first/target/release/examples/ntt_costs" --reverse > "$out/reverse.tsv"
"$out/maps/target/release/examples/ntt_costs" --maps > "$out/maps-a.tsv"
"$out/maps/target/release/examples/ntt_costs" --maps --reverse > "$out/maps-b.tsv"
jq -nRr -f "$d/summary.jq" "$out/forward.tsv" "$out/reverse.tsv"
jq -nRr -f "$d/summary.jq" "$out/maps-a.tsv" "$out/maps-b.tsv"
```
