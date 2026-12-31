# CPU benchmarks

Run from the workspace root with stable Rust and Python 3.10 or later. Cargo uses the optimized bench profile. The benchmark dependencies are crate-local development dependencies.

```sh
# List cases, then do a correctness and execution dry run without collecting samples.
cargo bench --locked --workspace --bench field --bench polynomial --bench sumcheck -- --list
cargo bench --locked --workspace --bench field --bench polynomial --bench sumcheck -- --test

# Measure everything. Allow at least an hour, plus build time and slow cases.
python3 benches/record.py --run cpu-full
python3 benches/report.py --run cpu-full

# Filter by Criterion benchmark ID.
python3 benches/record.py --run binary64-mul --filter 'field/(kyet-binary64|gf256-gf2p64)/mul$'
python3 benches/record.py --run workloads --filter '^workload/'
```

## What is timed

| Cases | Timed work | Throughput unit |
| --- | --- | --- |
| `field/{implementation}` | Add, multiply with reduction, square, and nonzero inverse on independent operands. `mul_chain` feeds each result into the next multiply. Covers Binary64, all three degree-128 representations, and gf256's degree-64 field. | Field operations |
| `field/mixed` | Embedding, mixed multiplication, and embedding followed by ordinary multiplication for both degree-64 to degree-128 quadratic extensions. | Field operations |
| `field/convert/{source}-{destination}` | All eight directions. Compare the default `scan` and input-indexed `public` methods on the same 65,536 values. | Converted elements |
| `mle/{field}` | Borrowed and in-place folds, table cloning, and full MLE evaluation for Binary64, Binary128, Quadratic128, and Tower128. Sizes are 8, 12, and 16 variables. | Output entries for folds, input entries for clone and evaluation |
| `mle/{base}-{extension}` | Borrowed folds and full evaluations for Binary64 to Quadratic128, Tower64 to Tower128, and F2 to Tower2. The first fold produces a table in the challenge field. Sizes are 8, 12, and 16 variables. | Output entries for folds, input entries for evaluation |
| `mle/equality-quadratic128`, `mle/basis-binary64` | Equality at a point, equality over the cube, and both directions of the multilinear basis transform. | Coordinates for point equality, table entries for the rest |
| `univariate/horner` | Horner evaluation with 16, 256, or 4,096 Binary64 coefficients at a base or extension point. | Input coefficients |
| `arithmetic/univariate-binary64` | Schoolbook product of two length-`N` polynomials, long division of `N` coefficients by `N/2` coefficients, or synthetic division of `N` coefficients by `X - r`. Sizes are 16 and 256. | Coefficients in the first input |
| `arithmetic/mle-binary64` | Pointwise product of two Boolean tables or a weighted sum of four tables, with 12 or 16 variables. | Output entries |
| `workload/mle_shared_point_binary64-quadratic128` | Evaluate four MLEs at one extension point by folding each table or building equality weights once and taking four mixed dot products. The equality-table construction is timed. | Total original entries across the four tables |
| `workload/product_sumcheck_round_binary64-quadratic128` | Build the degree-two round polynomial for a product of two MLEs, evaluate it at an extension challenge, and bind both tables for the next round. The two passes read both base tables once each. The challenge is presampled. | Total original entries across the two tables |
| `workload/mle_evaluate` | Public dense-MLE evaluation API on a ready-to-use table and point in kyet Binary64 and arkworks Goldilocks. Both APIs time their own scratch management. | Input entries |
| `workload/ghash` | One complete GHASH over 1, 16, 256 or 4,096 full blocks, including key setup, field encoding, updates and finalization. Both sides start with identical GHASH bytes and produce the same tag. | Message bytes |

### Interactive sumcheck

Run `python3 benches/record.py --run circuits --filter '^sumcheck/'`. The shorter `workload/product_sumcheck_round_binary64-quadratic128` remains a separate one-round workload. The new groups use the same seeded generator and low-bit-first order. Ordinary single-field cases use Binary64. The extra `holdout` graph computes `(A+B)²(C+D)` on base columns. The `extension` graph uses three extension columns for a cubic. Both use the bitwise complement of the usual seed as an independent control. The `degree0` graph returns the extension generator and has one unused base input. The `mixed`, `constant` and `permuted` groups use a bit, a base value and a Quadratic128 value, with the last group rotating that order. The constant adds the extension generator. `mixed10` forms the parity of eight bit columns, then multiplies by a base and extension column. It adds 18 variables to the usual 8, 12 and 16. The three equivalent six-column expressions factor, share or expand `(A+B)(C+D)(E+F)`. The `unused` graph has three unreachable squares after its product.

- `total` computes the initial sum and executes the interactive loop including the verifier, working allocations, on-demand conversion, destruction and terminal circuit check. `supplied` starts with the sum. Both take independent opening values and challenges prepared outside timing. The fixture checks prover outputs against separate dense MLE evaluations before sampling.
- `adjacent` and `pressure` on `mixed10` time the first binding plus construction and receipt of the second message. Both use separate clocks for the same two calls. In between, `pressure` reads one byte per 128 bytes from a separate 32 MiB allocation. Both retain the same 32 MiB buffer across samples. `adjacent` passes its empty prefix to the sweep. This probes sensitivity to intervening memory traffic without assuming complete eviction. The sweep, setup, first message and final state destruction are outside the timed intervals. Neither mode measures hardware cache misses.
- `claim` measures just the initial scan. `first` includes starting both states, producing and receiving the message, and dropping them. `bind` uses a ready pending message. `later` starts immediately after the first bind and ends after the last bind. The latter two exclude setup and state destruction. Component timings need not sum to a proof time.
- `convert` reads and embeds all columns with an output barrier per scalar, without materializing a widened table. `terminal` checks the final circuit against ready openings. Throughput counts original vertices except for one message per delivery, one check per terminal iteration and 512 elements per fixed scaling batch. `scaling` compares mixed and ordinary products by the embedded degree-64 basis word 2.
- For `N` vertices and `k` tables, borrowed payload is `N` bytes per bit column, `8N` per base and `16N` per extension. First binding adds `8Nk` retained bytes. The reference round adds two scalars per input, one per gate coefficient and the output width, plus verifier point and pending message storage. Independently preparing openings outside timing widens and evaluates one column at a time.

For the ordinary dense groups set `KYET_SUMCHECK` to `reference` (benchmark default), `default` (library constructor without a sum), `prepared` (sum from the cached first polynomial, only `total` among proof stages), `with_claim` (selected kernels given the sum), `compressed`, `fused`, `native`, `schedule`, `squares`, `prune`, `q3` (three products), `q2` (two with a claim), `c7` (seven-product cubic), `alpha` (fixed-point cubic) or `interpolate` (degrees 4 through 16) before recording. The `reference`, `default`, `prepared` and `with_claim` modes are standalone. The prepared path checks the sum it computes during timing against the pre-agreed value. Both `supplied` and `total` give the sum to the verifier. Only `with_claim` and explicit options pass that sum to the prover. Join compatible explicit choices with `+`, for example `KYET_SUMCHECK=native+fused` or `KYET_SUMCHECK=q2+compressed`. Supply at most one product kernel. This runtime choice is stored in the run source metadata. Use distinct run names for each option, the same filter and settings and `benches/report.py --against`. Each selected fixture checks the candidate's full sequence of messages against the reference before timing. The reference check temporarily keeps a second set of working tables outside the timed interval.

The `delivery` stage times local delivery and verifier acceptance of a ready first polynomial, including compression and reconstruction when enabled. It excludes wire encoding and transport. Setup clones the message and starts the verifier. Both setup and verifier destruction are outside timing. The `compressed` mode sends padded coefficients except the linear one after computing the full reference message. To inspect element counts separately from timing, run `KYET_SUMCHECK_WIDTHS=1 cargo bench --locked -p kyet-sumcheck --bench sumcheck -- --list` and select the tab-separated `widths` lines.

With `fused` the first binding includes construction of the second message. The later stage starts with that message cached. Use whole-proof comparisons for savings across this boundary.

### Allocation and scratch

Allocating APIs include their allocation and the output's destruction. The in-place fold and both basis transforms use one fresh clone per invocation with setup and teardown outside the timed interval. The clone case measures the cost of making the working copy. These in-place timings begin immediately after copying and represent warm input. The table accounts for peak live table buffers in the measured workload. It uses field elements as units and excludes allocator metadata, points, and Criterion's bookkeeping.

| Operation | Live heap payload for a table of length `N` |
| --- | --- |
| Borrowed fold or full evaluate | `N` base elements plus `N/2` elements in the output or scratch field |
| In-place fold or basis transform | One owned `N`-element buffer, retained at its original capacity. The benchmark also holds the `N`-element source used to reset it. |
| Build equality weights | `N` challenge-field elements |
| Shared point, folding | `4N` base elements plus `N/2` extension elements at a time |
| Shared point, weights | `4N` base elements plus `N` extension elements |
| Product sumcheck round | `2N` base elements plus `N` extension elements across the two outputs |
| Schoolbook product | `2N` inputs plus `2N - 1` output coefficients |
| Long division | `N + N/2` inputs plus `N` coefficients across quotient and remainder before trimming |
| Synthetic division | `N` inputs plus `N - 1` quotient coefficients and a scalar remainder |
| Pointwise product or weighted sum | Two or four `N`-entry input tables plus one `N`-entry output table. The benchmark holds all four inputs for both cases. |

The arithmetic benchmarks start with seeded native `Binary64` inputs. They include output allocation and destruction. Input generation, correctness checks and basis conversions are outside the timed operations.

### Field conversions

Each case reads a typed input slice in order and writes a preallocated output slice. The two slices together occupy 1 MiB at degree 64 and 2 MiB at degree 128. Setup checks both methods against each other on every input. Timing includes coordinate reads and reconstruction. The conversion methods themselves allocate nothing.

The default 64-bit scan reads 512 bytes of columns. A 128-bit scan uses four 512-byte blocks, or three between the quadratic and tower bases. On Apple AArch64 with `aes` and `neon`, the tower-to-quadratic scan instead reuses the 64-bit inverse map twice and multiplies by two fixed constants with PMULL. Each public method uses a byte table of 16 KiB or 64 KiB, plus one row pointer per input byte. Use these methods only on public inputs.

One short run on Apple M1 with Rust 1.100.1 and PMULL gave the following filtered medians in ns per element. These measure single-thread throughput with warm buffers.

| Direction | Default | Public lookup |
| --- | ---: | ---: |
| Binary64 → Tower64 | 8.30 | 1.63 |
| Tower64 → Binary64 | 8.71 | 1.74 |
| Binary128 → Tower128 | 26.59 | 4.93 |
| Tower128 → Binary128 | 28.36 | 5.04 |
| Binary128 → Quadratic128 | 27.35 | 5.01 |
| Quadratic128 → Binary128 | 27.24 | 5.17 |
| Quadratic128 → Tower128 | 21.95 | 5.30 |
| Tower128 → Quadratic128 | 20.49 | 5.16 |

```sh
python3 benches/record.py --run conversions --filter '^field/convert/' \
  --warm-up-time 0.25 --measurement-time 0.6 --sample-size 20 --nresamples 10000
python3 benches/report.py --run conversions
```

### Cross-library comparisons

- **gf256 0.3.1** uses the same polynomial and word basis as Binary64. Both consume identical operands. The benchmark checks addition, multiplication, squaring and inversion before timing. Each uses its native inverse API and gf256 squares via multiplication. [gf256 modulus and type](https://docs.rs/gf256/0.3.1/src/gf256/gf.rs.html)
- **RustCrypto GHASH 0.6.0** uses the same field polynomial as Binary128. The kyet side accounts for GHASH's bit order at the byte boundary. The comparison includes RustCrypto's CPU dispatch and parallel block processing where available. [RustCrypto GHASH](https://docs.rs/ghash/0.6.0/ghash/) · [POLYVAL backend documentation](https://docs.rs/polyval/0.7.3/polyval/)
- **arkworks 0.5.0** uses the same cube order and 64-bit scalar storage. Its Goldilocks prime field has different arithmetic from Binary64. Read this as a comparison of public dense-MLE evaluation workflows. A nontrivial Boolean vertex checks that the table order agrees. In this version arkworks starts the fold with a full-length copy of the input. [arkworks dense MLE source, 7ad88c4](https://github.com/arkworks-rs/algebra/blob/7ad88c46e859a94ab8e0b19fd8a217c3dc472f1c/poly/src/evaluations/multivariate/multilinear/dense.rs)

## Stable comparisons across revisions

The recorder uses a fresh Criterion directory for each run and checks the measured cases against the case list. It publishes the verified samples and run metadata together in `target/bench-runs/<name>/run.json`. The adjacent `criterion/` directory holds Criterion's raw output and estimates. Each run name can be published once. To share runs across checkouts, pass the same absolute `--root` to both recordings and to the report.

```sh
# At the baseline revision.
python3 benches/record.py --root /tmp/kyet-runs --run before

# At the candidate revision.
python3 benches/record.py --root /tmp/kyet-runs --run after
python3 benches/report.py --root /tmp/kyet-runs --run after --against before
```

The report compares runs only when their benchmark definitions, dependency lock, Cargo manifests and configuration, recorded build environment, toolchain, platform, and measurement options agree. The selected case IDs, throughput units and counts, sampling modes, and sample counts must also agree. Use the same `--filter` for both recordings or use the report's `--filter` to select the same subset from each. A different Git revision is expected in a revision comparison. For hardware and software backend builds, produce a standalone report for each run.

The [recorder](record.py) hashes the full Rust source of all benchmark targets and their [shared helpers](common/mod.rs). Even edits to comments in those files affect compatibility. Keep those files identical across the revisions you compare.

The [report](report.py) reads only completed run snapshots. Older data collected directly with Cargo remains available in Criterion's original directories. Re-record those cases through the recorder to produce comparable reports.

The TSV includes the median per iteration, the median after removing severe outliers outside `[Q1 − 3×IQR, Q3 + 3×IQR]`, retained counts, and time per throughput unit. A positive change percentage means the candidate took longer. Criterion's raw estimates and confidence intervals describe variation within a run. To estimate run-to-run variation, repeat the same build on the same machine before judging small changes, then alternate baseline and candidate runs with consistent power policy and background load.

### Portable shift-and-XOR reduction

`Binary64` and `Binary128` form the carryless product in portable Rust and reduce it using shifts and XORs for their respective moduli. The high half folds into the low half, and any overflow folds once more. This uses the reduction identity discussed in Plonky3 for both moduli. [Plonky3 degree 64, merged at `4035852`](https://github.com/Plonky3/Plonky3/pull/2322) · [Plonky3 degree 128, issue #2327](https://github.com/Plonky3/Plonky3/issues/2327)

On an Apple M1 with Rust 1.92.0 and the default bench profile, the existing batches of 512 field multiplications gave these filtered medians in ns per product. The baseline was `f3b5de3` with reduction at each multiplier bit. Both runs used the default measurement settings. The current filter for those cases is `^field/kyet-(binary64|binary128)/(mul|mul_chain)$`.

| Field | Workload | Before | After | Speedup |
| --- | --- | ---: | ---: | ---: |
| `Binary64` | Independent products | 73.64 | 21.66 | 3.40× |
| `Binary64` | Dependent chain | 73.95 | 23.15 | 3.19× |
| `Binary128` | Independent products | 163.55 | 64.38 | 2.54× |
| `Binary128` | Dependent chain | 162.71 | 64.44 | 2.53× |

### Apple Silicon PMULL

On Apple AArch64 targets with `aes` and `neon` enabled, `Binary64` and `Binary128` use PMULL for both carryless products and reduction. Disable `aes` to select the portable implementation. The Rust 1.92.0 measurements below used the earlier shift-and-XOR reducers for both builds. [Rust `vmull_p64` documentation](https://doc.rust-lang.org/stable/core/arch/aarch64/fn.vmull_p64.html)

On Apple M1 with Rust 1.100.1, three paired runs against `56f94cd` measured 512-element batches in native field layouts. Median speedups for Binary64, Binary128 and Quadratic128 respectively were 2.85×, 2.19× and 1.77× for independent products and 2.81×, 4.03× and 3.73× for squares. Folding the Karatsuba cross term directly into the Binary128 reduction also improved dependent multiplication by 1.08×.

```sh
python3 benches/record.py --run binary-mul-pmull --filter '^field/kyet-(binary64|binary128)/(mul|mul_chain)$'
RUSTFLAGS='-C target-feature=-aes' python3 benches/record.py --run binary-mul-portable-apple --filter '^field/kyet-(binary64|binary128)/(mul|mul_chain)$'
python3 benches/report.py --run binary-mul-pmull
python3 benches/report.py --run binary-mul-portable-apple
```

Filtered medians on an Apple M1 with Rust 1.92.0, in ns per product. Both builds used the same seeded batches of 512 products and the default measurement settings.

| Field | Workload | Portable | PMULL | Speedup |
| --- | --- | ---: | ---: | ---: |
| `Binary64` | Independent products | 22.08 | 1.26 | 17.49× |
| `Binary64` | Dependent chain | 23.59 | 7.67 | 3.08× |
| `Binary128` | Independent products | 65.49 | 2.39 | 27.42× |
| `Binary128` | Dependent chain | 65.47 | 8.40 | 7.79× |

### MLE speedups over `56f94cd` with PMULL

Both revisions used PMULL on an Apple M1 with Rust 1.100.1 and the same seeded 65,536-entry tables. Each speedup is the median of five paired ratios of filtered medians, alternating revision order. Each run used 30 flat samples per case, a 0.2 s warm-up and a 0.6 s measurement target. Borrowed folds and full evaluations include allocation. In-place folds exclude cloning.

| Table → challenge field | Borrowed fold | In-place fold | Full evaluation |
| --- | ---: | ---: | ---: |
| `Binary64` | 2.38× | 2.38× | 2.32× |
| `Binary128` | 2.21× | 2.36× | 2.19× |
| `Quadratic128` | 1.70× | 1.63× | 1.69× |
| `Binary64` → `Quadratic128` | 1.07× | — | 1.43× |

Only the first mixed fold uses `mul_base`. The remaining 15 folds multiply in `Quadratic128`. Evaluating four such tables at one point improved by 1.43× when folding each table and 1.30× when building shared equality weights and taking dot products.

### Inlining `mul_base` for mixed MLEs

Adding `#[inline]` to `mul_base` removed one call per input pair and moved the reduction constant outside the `Binary64` → `Quadratic128` fold loop on Apple M1. We compared against `e32ec38` using the same Rust 1.100.1 PMULL build and sampling settings as above. Times are medians for each build. Speedups are medians of six paired ratios, alternating build order.

| Entries | Fold (µs), before → after | Speedup | Full evaluation (µs), before → after | Speedup |
| ---: | ---: | ---: | ---: | ---: |
| 256 | 0.192 → 0.142 | 1.36× | 0.595 → 0.525 | 1.13× |
| 4,096 | 2.78 → 1.86 | 1.50× | 7.11 → 6.07 | 1.17× |
| 65,536 | 42.0 → 28.9 | 1.45× | 113.9 → 99.2 | 1.16× |

At 65,536 entries, evaluating four tables at one point sped up by 1.18× with separate folds and 1.20× with shared equality weights. The shared macro also applies to towers. In two paired runs at this size, folding and evaluation for `Tower64` → `Tower128` and `F2` → `Tower2` stayed within 0.2% of baseline.

### MLE folds and full evaluation with PMULL versus portable arithmetic

These are filtered medians on an Apple M1 with Rust 1.92.0. Both builds used the same seeded inputs and evaluation points for 16-variable MLEs with 65,536 entries. Each case used a 1-second warm-up, a 2-second measurement target, and 100 flat samples.

A single fold produces 32,768 entries. The borrowed and mixed-field fold timings include allocating and dropping the output table. The in-place benchmark times the fold after cloning the input table.

| Fold | Portable (µs) | PMULL (µs) | Speedup |
| --- | ---: | ---: | ---: |
| `Binary64`, borrowed | 715.0 | 47.4 | 15.08× |
| `Binary64`, in place | 726.0 | 52.4 | 13.86× |
| `Binary128`, borrowed | 2,132.4 | 94.5 | 22.58× |
| `Binary128`, in place | 2,122.5 | 91.2 | 23.28× |
| `Binary64` → `Quadratic128` | 1,387.8 | 51.2 | 27.09× |

Full evaluation includes scratch allocation and all 16 folds. The mixed evaluation folds the `Binary64` table at the first challenge, then performs the remaining 15 folds in `Quadratic128`.

| Full evaluation | Portable (ms) | PMULL (ms) | Speedup |
| --- | ---: | ---: | ---: |
| `Binary64` | 1.4387 | 0.0998 | 14.42× |
| `Binary128` | 4.2513 | 0.1972 | 21.55× |
| `Binary64` → `Quadratic128` | 4.2053 | 0.2102 | 20.00× |

Run these commands from the workspace root on Apple Silicon. They use a fresh directory for each set of recordings. Divide the portable report's `filtered_ns` by the PMULL report's `filtered_ns` for the same case to get the speedup.

```sh
mle_run_root=$(mktemp -d "${TMPDIR:-/tmp}/kyet-mle-runs.XXXXXX")
mle_fold_filter='^mle/((binary64|binary128)/fold_(borrowed|in_place)|binary64-quadratic128/fold_ext)/16$'
mle_eval_filter='^mle/((binary64|binary128)/evaluate|binary64-quadratic128/evaluate_ext)/16$'

(
  unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
  python3 benches/record.py --root "$mle_run_root" --run mle-fold-pmull \
    --filter "$mle_fold_filter" --warm-up-time 1 --measurement-time 2
  RUSTFLAGS='-C target-feature=-aes' python3 benches/record.py \
    --root "$mle_run_root" --run mle-fold-portable \
    --filter "$mle_fold_filter" --warm-up-time 1 --measurement-time 2
  python3 benches/record.py --root "$mle_run_root" --run mle-eval-pmull \
    --filter "$mle_eval_filter" --warm-up-time 1 --measurement-time 2
  RUSTFLAGS='-C target-feature=-aes' python3 benches/record.py \
    --root "$mle_run_root" --run mle-eval-portable \
    --filter "$mle_eval_filter" --warm-up-time 1 --measurement-time 2
)

for mle_run in mle-fold-pmull mle-fold-portable mle-eval-pmull mle-eval-portable; do
  python3 benches/report.py --root "$mle_run_root" --run "$mle_run"
done
```

### Tower storage and multiplication

The original tower at `943d323` used one byte per `F2` leaf and had alignment 1 throughout. The overhead came from the seven unused bits per leaf. Packing through `Tower8` already gives the minimum array stride at all larger levels. A 65,536-element `Tower64` table now takes 512 KiB instead of 4 MiB. A mixed fold to `Tower128` holds another 512 KiB for 32,768 outputs.

The layout experiment compared one unsigned word per level with recursive pairs above a packed byte or a packed 16-bit word. All three compact layouts used the same Karatsuba multiplication. The table gives ns per output on Apple M1, Rust 1.100.1, `rustc -O`. Addition and exchanging the two components used 65,536 elements. Products and one adjacent-pair fold used 512 outputs. Each number is the median of three run medians with 11 samples per run, fixed seeded inputs and preallocated outputs.

| Operation | Pairs above 8 bits | Pairs above 16 bits | One word per level |
| --- | ---: | ---: | ---: |
| Tower32 swap halves | 0.063 | 0.063 | 0.064 |
| Tower32 multiply | 107.65 | 110.50 | 110.44 |
| Tower32 fold | 107.90 | 110.82 | 110.58 |
| Tower64 multiply | 436.65 | 441.83 | 442.43 |
| Tower128 add | 1.179 | 0.481 | 0.489 |
| Tower128 multiply | 1,741.09 | 1,787.62 | 1,766.30 |

Both a `u32` and two `Tower16` words occupy four bytes, with respective alignments of four and two on this host. Their measured component and product costs were close. We chose one word per level for direct coordinate access, single-word XOR and uniform splitting. Stronger alignment can introduce padding in mixed-type structs. These throughput measurements include loop and memory operations and do not measure cache misses.

Packing alone made the existing recursive product slower. With the original schoolbook formula, `Tower64` multiplication took 942.01 ns in the old layout and 1,212.10 ns in the single-word layout. Reusing the constant term in the Karatsuba cross product removes one recursive multiplication per layer and brought the single-word time to 442.43 ns. The shared formula also applies to `Quadratic128`, whose storage is unchanged.

## Measurement design

- Operand tables and challenge points are generated by seeded SplitMix64 before timing. Every independent scalar iteration processes 512 elements, or 32 for inversion. The field batches use input and output barriers. The sumcheck scaling control adds an output barrier per scalar. The timings include loop, loads and stores, and expose compiler vectorization. The dependency chain reads factors from an array and reports the time per multiply along that chain.
- The default is a 2-second warm-up and a 4-second measurement target with 100 flat samples. Criterion uses warm-up timings to estimate iterations per sample. Long cases can exceed the target time. CLI overrides are useful for profiling, and the same settings are required for revision comparisons.
- The suite follows Binius's presampled field batches and Binius64's dense multiplication loops with throughput normalized to scalar elements. Criterion supplies sample collection and outlier classification. [Binius packed benchmark helper, 47675e1](https://github.com/IrreducibleOSS/binius/blob/47675e19c86c0fb676f75437073a77af8e337938/crates/field/benches/packed_field_utils.rs) · [Binius64 field benchmarks, 487127b](https://github.com/binius-zk/binius64/blob/487127b4af96f5d0c0bf2c960fcd0c706ef13b11/crates/arith-bench/benches/field_mul.rs) · [Criterion analysis](https://bheisler.github.io/criterion.rs/book/analysis.html)
- CompPoly specifies the two dense MLE bases. The single-round `workload/product_sumcheck_round_binary64-quadratic128` benchmark uses ArkLib's round pattern of summing over the remaining Boolean variables and then evaluating the resulting univariate at a challenge. The benchmark checks the new claim against the dot product of the two bound tables. [Interactive sumcheck](#interactive-sumcheck) extends this check to complete circuit proofs with independent input evaluations. [CompPoly, 5f57cef](https://github.com/Verified-zkEVM/CompPoly/blob/5f57cef68c7b46332f66be491109c697ab51aa0d/README.md) · [ArkLib single-round specification, 02b0208](https://github.com/Verified-zkEVM/ArkLib/blob/02b020850d59e6ea6db9f4d52bd1b04d45c9cc8f/ArkLib/ProofSystem/Sumcheck/Spec/SingleRound.lean)

## Additional sumcheck workloads

Use the recorded implementation revision to reproduce older controls. The modes `default`, `with_claim`, `prepared` and the grid controls call that revision's constructors. When automatic typed products apply, an explicit SIMD candidate can use the same arithmetic as its control. This includes some selector and equality groups. Worker requests can change the scan schedule as well as the thread count. Use `previous` and `selected` for the held-out comparison of selection policies. Specialized groups below describe their own setup, checks and timing boundaries.

### Structured equality products

Filter by `^sumcheck/equality/(total|supplied)/(8|12|16|18)$`. Select `KYET_SUMCHECK=reference` for the dense three-input reference, `default` for the selected dense prover, `eq_split` for split weights or `eq_stream` for streamed weights. Both stages include equality construction, prover and verifier state, all messages, folding, destruction and a terminal check against ready independent openings. Only `total` includes the initial Boolean sum. Use `with_claim` for a dense control that also passes the sum as a prover hint. The seeded generator produces the two input columns, equality point and challenge vector in order. Setup computes the initial sum independently and compares the selected messages and openings to the dense reference before timing.

### Packed Boolean inputs and deferred folding

The `sumcheck/stream10` group uses exactly the seeded `mixed10` expression, input order, openings and challenges. Select `KYET_SUMCHECK=reference` or `default` for the ordinary dense implementations. Use `packed`, `delay2`, `delay4` or `stream` for packed Boolean columns with delays 0, 2, 4 or `n`. The `total` stage includes packing from byte-per-bit tables, constructing the source list and computing the initial sum when using packed inputs. The dense cases compute the sum from the original tables. The `supplied` stage starts with ready inputs and sum. Both stages include prover and verifier setup, all messages, challenges, working storage, terminal checking against independent openings and teardown. Full coefficients, initial claims and terminal input values are compared to dense results before timing.

### Batching sums on the same cube

The `batch_shared` and `batch_disjoint` groups each prove four Binary64 products at 8, 12 and 16 variables. The first uses five columns for `A Bᵢ` and the second uses eight for `Aᵢ Bᵢ`. Use the filter `^sumcheck/(batch_shared|batch_disjoint)/(total|supplied)/(8|12|16)$`. Here `KYET_SUMCHECK=reference` runs four separate proofs in sequence with the ordinary claim-aware constructor. `batch` uses one weighted proof. `factored_batch` factors the shared input and falls back to the weighted circuit for disjoint products. The throughput unit is one original vertex across the four statements.

Both stages include constructing the proof states, assembling the weighted circuit where applicable, converting inputs, folding, allocating and dropping working storage, verifier receipt and all terminal checks. `total` also computes the four public sums by the same four pair scans in each mode. `supplied` receives those four sums. The public source circuits, seeded tables, verifier weights, common point and independently evaluated openings are ready before timing. The common challenge sequence is for deterministic comparison only. Untimed validation compares every weighted message to the coefficientwise sum of separate messages and checks every prover opening against an independent dense evaluation.

### Scoped worker trials

Include `--features kyet-sumcheck/parallel` in every paired recorder call. Modes `workers2`, `workers4` and `workers8` use up to 2, 4 and 8 threads including the caller. These modes retain automatic typed scans on eligible inputs. Compare with `default`. Allow 2,048 pairs per worker by default. Compare `fine4` (256) and `coarse4` (8,192) with `workers4`. The total stage includes the scalar sum scan. Modes `prepared2`, `prepared4` and `prepared8` take the initial sum from the first message and compare with `prepared` on the total stage. These modes include thread startup and joins.

### Typed products

Select `scalar`, `deferred` or `simd` for a typed slice prover without an initial hint. Add `_hint` to use the sum or `_prepare` to derive it during first-message construction. Compare against `default`, `with_claim` or `prepared` respectively. Preparation runs only the total proof stage. Include all supported input permutations and a fallback control when evaluating the kernel.

### Metal binding experiment

The [standalone Metal benchmark](../crates/sumcheck/benches/metal/README.md) compares the first fold of two or ten Binary64 columns with the corresponding Rust extension fold. It includes full host-to-host and resident timings and compares all outputs. It requires macOS and Apple command line tools. The Rust crate has no Metal dependency.

### Full CPU configuration search

Select `KYET_SUMCHECK=sweep` or `sweep_rev` with `^sumcheck/search/[^/]+/mask[0-9]+/8$` for all small cases. Always filter the sweep. A complete unfiltered run includes the large cases too. The reverse order reverses workloads and masks. Each trial checks a candidate against the reference before timing a full proof including a separate initial sum scan. All masks give the verifier that sum. Only hinted masks give it to the prover. The first 128 IDs use schoolbook multiplication, followed by blocks of 128 for the three-product quadratic, claim-aware quadratic, claim-aware cubic, fixed-generator cubic and bounded interpolation. The lower seven bits request scheduling, pruning, squares, native first round, fused binding, an initial hint and compressed delivery, in increasing order. Every requested combination has its own ID even when it takes a fallback or two settings select the same path. Compare a mask against `mask000` on the same input. Remeasure promising candidates at larger sizes before drawing conclusions.

### Folding a sum of selectors

Filter `^sumcheck/selectors/total/(8|12|16|18)$` for the original ten-column fixture. Use `reference`, `default` and `prepared` for controls. All grouped modes include packing, construction of the three-factor circuit, one-pass statement creation, running the original verifier and recovery of all ten input values. Mode `sel` uses the ordinary three-input prover and split weights. Modes `sel_scalar`, `sel_split` and `sel_simd` use scalar, deferred and paired direct kernels with split weights. Modes `sel_dense` and `sel_stream` change the terminal weights with deferred products. Mode `sel_compact` adds compressed delivery to `sel_split`. The independent ten-column openings are ready before timing in every case.

### Direct product batches

In the `batch_shared` and `batch_disjoint` groups, `KYET_SUMCHECK=dots` uses direct sums of products and the same weighted statement as `batch`. Both timing stages include compiling the paired indices and weights, constructing the weighted circuit, all prover and verifier steps and terminal checks. `total` includes the same four initial scans as the other batch modes. `supplied` starts with all four sums. Compare against `reference` for four separate proofs and against `batch` and `factored_batch` for the general and common-factor reductions.

### Products of three input sums

Filter by `^sumcheck/forms_(factored|shared|expanded)/(total|supplied)/(8|12|16|18)$`. Select `KYET_SUMCHECK=reference`, `default`, `forms_materialize` or `forms_recompute`. Each mode uses the corresponding ordinary circuit's six seeded base tables, challenges and independent openings. `total` includes the ordinary initial claim scan of that circuit. `supplied` starts with the claim ready. Both structured schedules use the available sum. Both stages include formal identity checking in the structured constructors, table creation, prover and verifier work, original input openings and terminal checking. Each selected fixture compares full messages and openings against the dense reference before timing.

### Interleaved proof comparisons

Use the standalone paired runner for whole proofs on a clean revision. It uses the same fixtures, openings, arithmetic engines and total-stage boundaries as the sumcheck benchmarks. It bypasses Criterion. Hold the exclusive workspace timing lock while recording.

```sh
python3 -B benches/interleaved.py --list
python3 -B benches/interleaved.py --test --filter '^mixed10/8/'
python3 -B benches/interleaved.py --run paired-all
python3 -B benches/interleaved.py --run paired-products --filter '^product/16/prepared/'
```

IDs have the form `workload/variables/baseline/candidate`. The default enables `kyet-sumcheck/parallel` for both arms. Pass `--features ''` to omit the worker comparisons. Each case checks both engines against reference messages and independent openings. An extra untimed proof per arm checks the final value before measurement. Fixture generation, validation and output formatting stay outside the measured intervals.

For each of ten repeats, run four timed blocks in ABBA order and four in BAAB order. Alternate which order runs first. A denotes the baseline and B denotes the candidate. A block executes chunks of 1, 2, 4 and more complete proofs until at least 1 ms has elapsed. The raw counts include all chunks. Within each order, average the two elapsed times per proof for each arm. Divide A by B for that order's speedup. Take the geometric mean of the two ratios for each repeat, then the median of those ten values for the paired estimate. The two order medians and the paired median absolute deviation help expose variability. `default/default` repeats the same implementation to estimate sensitivity. No blocks are excluded.

The directory `target/bench-runs/<run>` receives `metadata.json`, `raw.tsv` and `summary.tsv`. A successful run marks the manifest complete after validating the sample order, counts, durations, build settings and clean revision. The raw file stores each block's iteration count and total nanoseconds. The summary includes the ratio of separate medians as well as the paired estimate. These data have a separate format from Criterion snapshots.

### Prepared structured proof timing

Use `KYET_SUMCHECK=prepared` for a dense baseline in either family. For `^sumcheck/equality/total/(8|12|16|18)$` select `eq_split_prepare` or `eq_stream_prepare`. For `^sumcheck/forms_(factored|shared|expanded)/total/(8|12|16|18)$` select `forms_materialize_prepare` or `forms_recompute_prepare`. Compare with the corresponding mode without the `_prepare` suffix to isolate claim preparation. Dense baselines still construct the full equality column where applicable. These modes only register `total` because the operation computes the initial sum.

The timer covers construction and allocation, initial sum and first message, subsequent prover and verifier work, prover openings and the terminal check against ready independent openings. Inputs, challenges and independent openings are prepared outside timing. Before sampling each selected fixture, compare the computed sum, all messages and original openings against the dense reference and independent evaluations. These are operation counts and reproduction settings. They do not predict elapsed speedups.

### Prepacked selector openings

Run `^sumcheck/packed_selectors/(total|ready)/(8|12|16|18)$` with
`KYET_SUMCHECK` set in turn to `reference`, `prepared`, `sel_split` and
`sel_packed`. All four modes prove the same `mixed10` instance and include
computing the claim, allocating prover state, emitting and checking the
rounds, producing all ten openings and checking the original terminal
relation on independent openings. The reference computes the claim
separately. Prepared combines the claim and first message. Both selector
variants use the same deferred direct product kernel for the sum, base
and extension inputs. The split variant builds row indices and uses split
equality weights. The packed variant uses the original packed columns.

`total` begins with identical dense inputs and charges `sel_packed` for
converting all eight selectors. `ready` begins with each mode's native
inputs, so only `sel_packed` moves that conversion outside timing. Both
include constructing the selector group. Fixture generation, independent
opening computation and full message-by-message differential checks
happen outside timing. Compare within a stage and keep the two dense
controls for each stage to gauge run-to-run variation.

### Higher-degree monomial timing

Use `^sumcheck/monomial(4|5|8|12|16)/(total|supplied)/(8|12|16)$`
and select `KYET_SUMCHECK` from `reference`, `default`, `with_claim`,
`prepared`, `monomial_interp`, `monomial_iter` and `monomial_balanced`.
Each degree uses that many independent seeded Binary64 columns in a
left-associated product. Degree eight matches the standard `degree8`
fixture. Interpolation uses the existing bounded interpolation kernel.
All paths include prover and verifier setup, allocation, every round and
fold, computing the original input openings and checking the terminal
relation on independent openings. Generating fixtures and independently
checking every candidate message and opening are outside timing.

For `total`, the prepared control and the two monomial scans acquire the
sum with the first message. Other controls use a separate initial claim
scan. For `supplied`, the verifier already has the sum. The two
monomial methods and `with_claim` can use it for proving. The prepared
control has only a total stage.

### Combining typed products, delivery and worker counts

Use `--features kyet-sumcheck/parallel` with `KYET_SUMCHECK=grid` or `grid_rev` and filter `^sumcheck/grid/`. The 300 cases cover four product shapes at 16 variables. Each shape includes three serial controls and 72 combinations of typed arithmetic, first-sum handling, delivery format and requested workers. Every proof checks its final claim against independent openings. Inputs and challenges are the same in both orders.

Modes `none` and `hint` time the ordinary initial scan, with only the latter passing the sum to the prover. Mode `prepare` derives the same initial sum from the first message. Delivery is normalized full or fixed-width compressed. Typed product scans remain serial. Separate folds can use up to the number of columns or requested workers, whichever is smaller, and require at least 2,048 pairs per worker.

### Held-out product dispatch

Use `--features kyet-sumcheck/parallel` with `KYET_SUMCHECK=previous` or `selected` and filter `^sumcheck/check_`. Both run one thread. Each fixture resets the same held-out SplitMix64 seed `0x71b4983a26d51ce7`. The `previous` control uses `Prover::generic` or `Prover::prepare_generic_parallel` with one worker for ordinary accumulators. The `selected` control uses automatic dispatch. A worker count of one alone preserves automatic typed scans. Both arms use the current revision’s kernels. The total stage includes a separate claim scan. The supplied stage passes the known sum to both parties. The prepare stage computes the sum while producing the first message. Seven variables is below the automatic SIMD threshold. Repeated quadratic factors can still use the endpoint-sum kernel at this size.

### Selector blocks and delayed parity

Use `^sumcheck/fast_selectors/total/(8|12|16|18)$` for the eight-selector cubic on the same dense inputs as `mixed10`. All modes include obtaining the initial sum, packing and conversion where applicable, prover and verifier work, terminal reconstruction, checking against ten ready independent openings and teardown. Every selected fixture compares full messages and openings to the dense circuit before sampling. Blockwise reconstruction now uses `SelectorWeights::Blocks`. The `sel_masks3` and `sel_masks4` prototypes restart on borrowed folds. For the public `MaskedProver`, use the [parallel-feature scaling filter](#delaying-the-boolean-column-of-a-mixed-cubic) with `scale_masks3` or `scale_masks4`. These modes reuse the folded buffers.

| Mode | Computation |
| --- | --- |
| `reference` | Separate original sum and full convolution |
| `prepared` | Original ten inputs, constructor-selected preparation |
| `sel_split`, `sel_simd` | Dense row patterns, split equality weights and deferred or paired direct products |
| `sel_packed` | Convert all eight inputs to packed bytes, use packed column openings and deferred products |
| `sel_blocks`, `sel_blocks_simd` | Dense row patterns, blockwise openings and deferred or paired direct products |
| `sel_masks3`, `sel_masks4` | Blockwise openings and paired products with explicit parity materialization after three or four challenges |

Compare `sel_split` to `sel_blocks` and `sel_simd` to `sel_blocks_simd` for the terminal change. Compare `sel_blocks_simd` to the two mask modes to assess delaying the parity column. The packed control pays the cost of packing inside the timer. The lookup indices depend on witness values and all modes are variable-time.

### Parallel typed product timing

Enable `kyet-sumcheck/parallel` for all comparisons. Filter
`^sumcheck/partscan_(product|cubic|mixed|extension)/(prepare|supplied)/(12|16|18)$`.
Set `KYET_SUMCHECK` to `partscan1` for explicit serial SIMD and
`partscan2`, `partscan4` or `partscan8` for the requested thread limits
with 2,048 pairs per worker. `partscan4_fine` and `partscan4_coarse`
request up to four threads with minima of 256 and 8,192 pairs. At 12 variables
only the fine setting can split a scan. The rest are serial controls.

`prepare` obtains the sum with the first message and checks it against
the known sum. `supplied` gives the correct sum to both parties before
the proof. Both include construction, any thread creation and joins,
all messages, folds, original openings and terminal verification.
The worker arms parallelize scans and eligible column folds together.
Before timing each selected fixture, the harness checks both stages
against reference polynomials and independently evaluated openings.

### Claim scan benchmarks
Filter `^sumcheck/claimscan_(product|square|cubic|mixed|permuted|extension|constant)/(claim|total)/(8|12|16|18)$`. Use `KYET_SUMCHECK=reference` for `initial_claim` and `direct_sum` for `direct_claim`. In this group `reference` identifies the claim scan. Both `total` arms then use `Prover::with_claim` on the same ordered tables, so the proof schedule is held fixed. The `claim` stage times only the sum including validation and any scratch allocation. The `constant` case adds the extension generator to the mixed cubic. At these positive dimensions the offset cancels in the sum and `direct_claim` uses the typed cubic scan. Each mode registers 56 cases.

Filter `^sumcheck/claimbatch_(shared|disjoint)/total/(8|12|16|18)$` for four independent sums, followed by either separate proofs or a batched proof. Each mode registers eight cases. The unit is one original vertex across the four statements. The following descriptions apply specifically to the `claimbatch_*` namespace. The original `batch_*` benchmarks keep their historical `reference` meaning of four claim-aware serial proofs.

| Mode | Work after computing all four sums |
| --- | --- |
| `reference` | Four sequential full-convolution proofs using `Prover::reference` |
| `serial`, `serial_direct_sum` | Four sequential proofs using `Prover::with_claim` |
| `batch`, `batch_direct_sum` | One general weighted proof |
| `factored_batch`, `factored_batch_direct_sum` | Factor a shared input, otherwise use the general weighted proof |
| `dots`, `dots_direct_sum` | One direct product-batch proof with the ordinary weighted verifier |

Modes ending in `_direct_sum` run four `direct_claim` scans. All other batch modes run four `initial_claim` scans. Match each suffixed case to its unsuffixed counterpart to isolate claim acquisition. The serial constructor follows the revision's automatic policy, including paired scans on eligible Apple builds. The general weighted and factored roots do not have the unscaled input-product shape. The dots path uses its explicit typed implementation.

Total timings include sum computation, proof and verifier setup, weighted-circuit construction where applicable, all full messages, binds, terminal openings and checks, and teardown. Input generation, verifier coins, challenges and independent openings are ready before timing. Preflight compares typed sums with ordinary sums and every serial message with dense convolution. It compares every weighted message with the same linear combination of the individual convolution messages and checks original openings in each mode. The shared point and deterministic weights serve only to reproduce the benchmark.

### Held-out large proofs

Enable `kyet-sumcheck/parallel` for every comparison and filter
`^sumcheck/scale_(product|cubic|mixed|extension|mixed10)/total/(16|18|20)$`.
Each fixture resets SplitMix64 to `0x6a09e667c39d52f1`. Reusing this
seed across cases means some inputs share prefixes. Each method uses
the same dense inputs, original circuit, low-bit-first challenge point
and independent openings for a given case.

| `KYET_SUMCHECK` | Claim and proof schedule |
| --- | --- |
| `reference` | Separate claim scan and full convolution |
| `default` | Separate claim scan and the current constructor policy |
| `prepared` | Current constructor policy with one-pass preparation |
| `scale_generic4` | Ordinary accumulators on the original circuit via `Prover::prepare_generic_parallel` with up to four workers |
| `scale_simd` | Prepared typed SIMD with one thread |
| `scale_threads4` | Prepared typed SIMD with up to four workers |
| `scale_threads8` | Prepared typed SIMD with up to eight workers |

The three explicit SIMD methods group the eight selectors on `mixed10`.
They include packing row indices, constructing the parity table and
reduced cubic, and using blockwise equality weights to recover all
eight selector openings. The four other controls listed above prove the original ten
columns directly. Explicit SIMD methods use the original two or three
inputs on the other four workloads. Worker cutoffs are 2,048 pairs.
Current automatic construction can select the same serial SIMD kernel
on eligible targets. The ordinary worker control uses its own scan
policy, so compare explicit SIMD methods with each other for the effect
of splitting typed scans and folds.

Every timed proof obtains and checks its sum, constructs the prover and
original verifier, allocates and folds the working columns, delivers
and checks every full round, compares the complete challenge point and
every returned opening, checks the original terminal relation and drops
the proof state. Worker creation, synchronization and joins are included.
The independent openings are ready before timing. Fixture generation,
their evaluation and a coefficient-by-coefficient comparison with the
dense oracle happen before sampling. The challenges are deterministic
benchmark data. Comparing times with historical groups requires care
because this study includes the ordered opening comparisons in the timer.

### Sumcheck allocation counts

Use the [standalone allocation diagnostic](../crates/sumcheck/benches/heap/README.md) to check requested payloads against live heap requests. This separate binary instruments allocation. Its output has no timing interpretation.

### Full proofs with a Metal first binding

The [standalone macOS experiment](../crates/sumcheck/benches/metal/README.md) runs full two- and three-factor proofs with the first binding on CPU or Metal. The Rust library does not link to this optional executable.

### Delaying the Boolean column of a mixed cubic

Enable `kyet-sumcheck/parallel` in every arm. Use the same filter
`^sumcheck/scale_(mixed|mixed10)/total/(8|12|16|18|20)$` for all eleven
`KYET_SUMCHECK` modes, giving ten cases per recording. Run the controls
and candidates on the same revision and reverse the mode order on the
repeat. The large-proof seed `0x6a09e667c39d52f1` is distinct from the
earlier selector screen. These cases reuse the scaling fixtures and some
random prefixes. They measure two circuit layouts on deterministic data.

`mixed` proves `S W Q` on a Boolean selector, a Binary64 table and a
Quadratic128 table. In `mixed10`, `S` is the sum of eight Boolean
selectors. The `reference` control uses full convolution after a separate
claim scan. The `prepared` control computes the sum with the first
message using the current constructor policy. Both use the original
circuit and all original columns. The other modes prepare a three-input
cubic. On `mixed10` they also build row indices and a parity table,
recover the eight original openings with `SelectorWeights::Blocks` and
check that their sum is the prover's parity opening.

| Worker limit | Immediate SIMD | Delay three binds | Delay four binds |
| ---: | --- | --- | --- |
| 1 | `scale_simd` | `scale_masks3` | `scale_masks4` |
| 4 | `scale_threads4` | `scale_masks3_threads4` | `scale_masks4_threads4` |
| 8 | `scale_threads8` | `scale_masks3_threads8` | `scale_masks4_threads8` |

Compare across a row for the effect of delaying the selector at a fixed
worker limit. Compare down a column for the effect of requesting workers.
The minimum is 2,048 suffix pairs per worker. At eight and twelve
variables even the first round has fewer than two workers' worth of
pairs. These sizes provide serial controls. Limits include the caller.
Immediate SIMD can distribute both scans and whole-column folds. Mask
methods distribute the first, mask and residual scans. Their packing,
selector materialization and folds stay serial. Even at equal worker
limits the ratios compare complete schedules.

Before timing, evaluate every original column independently, compute
the expected sum and compare every candidate round polynomial with
full convolution. Each timed proof reacquires and checks the sum,
delivers every full message to the original verifier, binds the same
challenges, checks the complete point and each original opening in order,
and checks the original terminal relation. Times include allocations,
conversion, packing, reconstruction, thread creation and joins where
applicable, and teardown. Fixture generation, independent evaluation and
preflight checks stay outside timing. The explicit mask modes use
`MaskedProver` and include its internal cubic construction.

### Worker limits and minimum pairs

Enable `kyet-sumcheck/parallel` and filter `^sumcheck/worker_grid/`.
Use `KYET_SUMCHECK=worker_grid` for forward order and
`KYET_SUMCHECK=worker_grid_rev` for the exact reverse order.
Each direction registers 954 complete-proof cases at 18 variables.
Every shape resets SplitMix64 to `0x9372068b4fd1a5ce`, distinct from
the scaling seed. Different shapes can share random prefixes.
For one shape the columns, circuit and low-bit-first challenge point
stay identical across all settings and both orders.

| Method | Shapes | Work assigned to workers |
| --- | --- | --- |
| `simd` | `product`, `cubic`, `mixed`, `extension`, `mixed10` | Typed SIMD scans and whole-column folds |
| `masks3`, `masks4` | `mixed`, `mixed10` | First SIMD scan, mask scans and residual SIMD scans |

Each shape and method has one serial control `w01_m2048` and 105
combinations of worker limits 2 through 16 and minima of 256, 512,
1,024, 2,048, 4,096, 8,192 or 16,384 suffix pairs per worker.
For example, `sumcheck/worker_grid/mixed/masks3_w04_m512/18`
requests up to four workers including the caller. The serial control
uses the serial constructor, so its minimum is only a label.
Forward order visits shapes in the table's first row, methods in
the order shown, then the serial control and increasing worker limits
with increasing minima inside each limit.

For `P` remaining suffix pairs and the even minima here, scans use
`max(1, min(limit, floor(P / minimum)))` ranges. With 131,072 pairs
in the first round and a minimum of 16,384, limits 8 through 16
therefore request the same schedule. Whole-column folds also cap
workers at the number of working columns. Both mask methods keep
packing, materialization and folds serial. Worker creation can fail
and leave fewer threads to process the ranges. Compare each worker
setting with its own serial control in the same recording.

Each selected shape computes one untimed full-convolution trace on
the original circuit and evaluates every original column independently.
Each selected combination checks every normalized polynomial against
that trace once before timing. The reference folds are released before
testing any candidate. The fixture and up to 18 polynomials remain
live for the group, with at most 1,152 bytes of coefficient payload.

Timed proofs include preparation and sum checking, full messages,
verifier checks, binding, thread creation and joins where applicable,
allocation and teardown. Every proof checks the full point, all ordered
openings and the original terminal relation. All `mixed10` candidates
build the row indices and parity column, prove the reduced cubic,
recover eight selector openings with blockwise weights and compare
their sum with the parity opening. They retain the original selectors.
The throughput unit is one original vertex.

To exercise six cases per direction without collecting samples, run

```sh
filter='^sumcheck/worker_grid/mixed10/(simd|masks3|masks4)_(w01_m2048|w03_m512)/18$'
for mode in worker_grid worker_grid_rev; do
    KYET_SUMCHECK="$mode" cargo bench --locked -p kyet-sumcheck \
        --features parallel --bench sumcheck -- --test "$filter"
done
```

### Confirming worker settings at 20 variables

With `kyet-sumcheck/parallel` enabled, use `KYET_SUMCHECK=confirm_grid`
and `KYET_SUMCHECK=confirm_grid_rev`. These modes repeat the worker grid
at 20 variables and reset SplitMix64 to `0x4a98213dfeb50ca7` per shape.
All methods and both orders share the same columns and challenge point
within a shape. Different shapes can share random prefixes.

The harness registers all 954 cases per order under
`^sumcheck/confirm_grid/`. For the confirmation run, freeze the selected
IDs before measuring the new fixtures. For each shape and method, include
the three leading worker settings from the 18-variable screen, the serial
control `w01_m2048` and the four-worker control `w04_m2048`. Include each
ID only once. Apply the same anchored filter in both orders. For example,
`sumcheck/confirm_grid/mixed/masks3_w04_m2048/20` selects four workers
with a minimum of 2,048 pairs. Compare each selected setting with the
controls for its own shape and method at 20 variables.

The same proof loop checks every selected configuration against one
full-convolution trace per shape before timing. Each timed proof checks
the sum, full challenge point, all ordered original openings and original
terminal relation. The `mixed10` proof includes grouping and restoring
the eight selector openings. Its untimed reference proof still needs
112 MiB of table payload. The reference folds are dropped before candidate
proofs. The retained trace has at most 1,280 bytes of coefficient payload.

The first scan has 524,288 pairs, so even a minimum of 16,384 allows
the full requested limit of 16. Settings with identical range counts
on the smaller screen can therefore do different work here. The larger
cube and the new witness both change between stages.

To check the two controls on a single shape in both orders without
recording timings, run

```sh
filter='^sumcheck/confirm_grid/product/simd_(w01|w04)_m2048/20$'
for mode in confirm_grid confirm_grid_rev; do
    KYET_SUMCHECK="$mode" cargo bench --locked -p kyet-sumcheck \
        --features parallel --bench sumcheck -- --test "$filter"
done
```

### Benchmark selection checks

Use an ignored or external output directory with `interleaved.py`. The runner checks this before listing cases so it can still verify a clean checkout after measurement. Unknown sumcheck configurations fail during listing, including names with recognized prefixes.

### Review comparisons

The standalone `review` bench requires the parallel feature. Run
`cargo bench --locked --bench review --features kyet-sumcheck/parallel` to validate and list the workloads. Pass `-- --measure` for raw tab-separated case, block, iteration count and elapsed nanoseconds. Set `KYET_CASES` to a comma-separated list of case prefixes. Exclude fixture generation and independent opening calculation. Include proof allocations, conversions, folding and checks. The dead-gate cases compare prover output against the compact graph. Packed opening cases time opening recovery alone. Take the median of ten per-invocation block means after one warm-up, without dropping samples. Repeat in the opposite executable order on the same host.

For the scoped versus persistent comparison, use
`KYET_CASES=pool/ cargo bench --locked --bench review --features kyet-sumcheck/parallel -- --measure`
and repeat with `--reverse` after `--measure`. This reverses only the two
schedules within each matching pool pair. The dense and storage groups keep their case order.
Each proof includes any worker startup and shutdown. At eight variables
the entire worker grid runs serially. The square uses endpoint sums
with either schedule. For a comparison across revisions reverse the order of
the saved executables separately.

For a second witness and challenge stream use `KYET_CASES=poolconfirm/`.
This group uses the same dimensions and proof checks with SplitMix64 seed
`0xa43d81bc27e9f065`. Here `--reverse` reverses the complete case list,
including sizes, shapes, counts, cutoffs, formats and schedules. Compare
like inputs within each group. The two streams are independent test fixtures.

## Large arithmetic circuits

Run `cargo bench --locked -p kyet-sumcheck --bench circuits -- --list` to see case IDs and replace `--list` with `--test` for full transcript checks. Use `--measure` under a caller-managed exclusive timing lock, then repeat with `--measure --reverse`. Keep both runs isolated from other benchmarks and heavy builds. Each TSV row contains the case ID, block index, repetitions and total nanoseconds. Divide by the repetition count before taking the median of seven blocks per traversal. Keep both orders.

IDs give family, width, variables, total gates, reachable gates, degree bound, depth in edges, busiest gate's read count and mode. The seed is `0x323d4cb1290009ae`. Restart the generator per fixture. Generate eight F2 tables, eight Binary64 tables, eight Quadratic128 tables, then the challenge point. Pass eight triples of Binary64, Quadratic128 and F2 to the circuit and bind the low bit first. For complete proofs the clock covers deriving the claim, allocating prover state, all messages, conversions, folds, original openings, verifier checks and teardown. It excludes generating tables, challenges, the public circuit, reference transcript and independent tensor weights. The reference derives the sum in a separate pass. Ordinary preparation obtains it from the first message. Both use the same public verifier. Each timed mode first passes a complete coefficient comparison and one warm-up. The benchmark uses deterministic challenges solely for reproducibility.

Set `KYET_CIRCUIT_SUITE=rewrite` for the structural compiler. A `cold` proof includes compilation and destruction of a new plan. Decimal mode suffixes encode sharing, operand ordering, common factors, characteristic-two simplification and the cost filter from least to most significant bit. The all-off case uses dense convolution on a cloned graph. Compare masks against this case to isolate compilation effects, and against ordinary preparation to measure end-to-end benefit.

The `demand` suite toggles bit 5, sparse coefficient demand, against dense convolution, specialized squares and the complete rewrite set. The first message computes all supported root coefficients. Later messages may use the running claim.

The `forms` suite toggles bit 6, materialization of affine boundaries. Preparation, folding new columns and returning every original opening are all charged to the proof. Only gates of structural degree one may become new columns.

The `full` suite crosses all 128 masks with three timing boundaries. Cold includes a new plan for each proof. Hot reuses the public graph plan across proofs but regenerates any witness-dependent columns. Compile measures only plan construction and disposal, with one full transcript preflight outside timing. Compare cold and hot directly with the ordinary control in each order. Compilation alone has no proof speedup.

The `policies` suite measures all 256 masks. The two cost filters can be selected independently. Bit 4 controls the regrouping cost filter. Bit 4 XOR bit 7 controls the affine cost filter. Bit 6 still requests materialization. This numbering preserves all earlier IDs. The public Rust options simply expose the two booleans `cost` and `materialize_cost`.

The `holdout` suite freezes one cold and one reusable strategy per family, then uses a different seed (`0x7a216435ccc1e98b`) on width 128 with 12 variables and width 32 with 16. The ordinary control runs in every cell. Each family uses the same two option sets at both scales. Compilation takes the number of variables into account, so the resulting cuts can change.
