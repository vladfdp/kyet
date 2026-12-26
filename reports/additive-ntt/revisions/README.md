# Matched revision measurements

The [recorder](../../../benches/record.py) and [reporter](../../../benches/report.py) enforce the workspace's [comparison rules](../../../benches/README.md#stable-comparisons-across-revisions). These are the exact revisions.

| Revision | Transform and field arithmetic |
| --- | --- |
| [ef8b916](https://github.com/vladfdp/kyet/commit/ef8b9167b0b1278fcb60a0ec3ed7eb5c8233a080) | Scalar radix two, incremental twiddles, sparse normalized division, original multiplication |
| [3813da7](https://github.com/vladfdp/kyet/commit/3813da76f7cea0848fdf27710bd39748f5db42fd) | Fused quarters and eight-point finish, Cantor Taylor expansion, repeated-factor specialization and direct generator products |

Both trees have the same Cargo manifests, lockfile, Criterion definitions and input seeds. The original main revision `ae42fa2` had no additive NTT. The reference retains its field arithmetic and adds a scalar NTT and the timing harness. All NTT cases use a nonzero presampled shift. Binary64 and Binary128 use Cantor directions. The single-column Quadratic128 plan uses embedded polynomial bit directions and a full quadratic shift.

## Results

**At 1,048,576 points the Binary64 forward and inverse improved in every pair**, with median speedups of 1.20× and 1.41×. At 65,536 points plan construction improved 3.28×, while complete monomial evaluation with a reused plan improved 1.30×. No workload in this revision comparison reached 5×.

The [56-case summary](summary.tsv) includes 48 transform and workflow cases, two Horner controls and six field or MLE controls. Of the 48, the candidate won all three pairs in 22, lost all three in one and had mixed results in 25. The table includes every 65,536-point case in this group and all consistent regressions. Points count the output domain per polynomial. Times measure one entire invocation, including all columns.

Each time is the median of three filtered run medians. Speedup is the median of the three **within-pair** reference-to-candidate ratios, so dividing the two displayed times can give a different result. The range shows the smallest and largest paired ratios. A range crossing 1× leaves the direction uncertain.

| Workload | Field | Points | Reference µs | Candidate µs | Speedup | Paired range |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Forward | Binary64 | 65,536 | 426.51 | 446.50 | 0.955× | 0.876–1.647× |
| Inverse | Binary64 | 65,536 | 461.67 | 351.69 | 1.293× | 1.159–1.831× |
| Forward | Binary64 | 1,048,576 | 10,189.04 | 7,718.83 | 1.197× | 1.136–1.520× |
| Inverse | Binary64 | 1,048,576 | 10,472.62 | 8,039.44 | 1.414× | 1.281–1.449× |
| Forward | Binary128 | 65,536 | 845.82 | 820.76 | 0.995× | 0.178–1.245× |
| Inverse | Binary128 | 65,536 | 832.18 | 717.10 | 1.134× | 0.247–1.338× |
| Forward | Quadratic128 | 65,536 | 1,394.42 | 1,136.06 | 1.187× | 1.015–1.544× |
| Inverse | Quadratic128 | 65,536 | 1,466.32 | 949.69 | 1.419× | 1.226–1.586× |
| Mixed forward | Quadratic128 over Binary64 | 65,536 | 690.22 | 703.88 | 1.039× | 0.886–1.119× |
| Eight columns | Binary64 | 256 | 5.389 | 7.099 | 0.784× | 0.759–0.948× |
| Eight columns | Binary64 | 65,536 | 3,526.71 | 3,176.21 | 1.110× | 0.867–1.547× |
| Build plan | Binary64 | 65,536 | 2.063 | 0.628 | 3.283× | 2.825–3.419× |
| Basis conversion | Binary64 | 65,536 | 688.82 | 400.19 | 1.721× | 1.618–1.967× |
| Evaluate | Binary64 | 65,536 | 1,125.18 | 853.29 | 1.298× | 1.122–1.319× |
| Interpolate | Binary64 | 65,536 | 1,123.49 | 783.15 | 1.413× | 1.301–1.657× |
| Systematic 4× | Binary64 | 65,536 | 486.62 | 348.47 | 1.396× | 1.220–1.721× |
| Padded 4× | Binary64 | 65,536 | 403.42 | 347.04 | 1.162× | 0.942–1.617× |
| Horner control | Binary64 | 256 | 396.81 | 517.62 | 0.755× | 0.593–0.836× |
| Horner control | Binary64 | 4,096 | 111,740.62 | 113,948.92 | 0.982× | 0.951–0.999× |

**The clearest regression was the eight-column, 256-point forward transform.** The candidate took 28% longer by the median paired ratio. Both unchanged Horner controls also slowed in every pair. That variation limits attribution to the algorithm alone. All eight Binary128 transform ranges crossed 1×. At 65,536 points its candidate forward time rose from 821 and 687 µs in the first two runs to 4,745 µs in the third. We retained that run. Three pairs cannot establish a stable speedup there.

All six field and MLE controls improved in every pair. Independent batches of 512 products improved 1.38× for Quadratic128 and 2.14× for Tower128. In-place folds of 65,536 entries improved 1.29× and 2.90× respectively. These measurements cover the two pinned revisions, before the later NEON bulk conversions and prepared byte-field kernels.

## Reproduce

From the repository root, with two clean checkouts and a fresh results directory, run the following. Build times are outside the timed sections. The two commits are in the history of the experiment branch.

```sh
runs=$(mktemp -d)
git worktree add --detach "$runs/ref" ef8b9167b0b1278fcb60a0ec3ed7eb5c8233a080
git worktree add --detach "$runs/opt" 3813da76f7cea0848fdf27710bd39748f5db42fd
python3 reports/additive-ntt/revisions/compare.py "$runs/ref" "$runs/opt" "$runs/out"
```

The [driver](compare.py) records three pairs in reference-first, candidate-first and reference-first order. Each run uses 15 flat samples, 80 ms warm-up, a 250 ms target and 5,000 resamples per benchmark. Criterion may extend the target to fit complete iterations. The recorded build used default optimized bench flags with Rust 1.92.0, LLVM 21.1.3, Apple M1, macOS 26.6.2 and 8 GiB. Frequency, core selection and background processes were uncontrolled. Absolute times in the hardware and external experiments are from separate builds or runs.

The six compact JSON files retain the manifests and raw samples. We verified compatible settings and regenerated [pair 1](pair-1.tsv), [pair 2](pair-2.tsv) and [pair 3](pair-3.tsv) from them. The reporter filters only severe outliers outside [Q1 − 3 IQR, Q3 + 3 IQR] before taking the median ns per iteration. It retained 2,430 of 2,520 reference samples and 2,425 of 2,520 candidate samples.

## Timer scope

The [polynomial benchmark](../../../crates/polynomial/benches/polynomial.rs) registers the [additive cases](../../../crates/polynomial/benches/additive/mod.rs). All except `construct` reuse the plan or precomputed points.

- `forward`, `inverse`, `convert`, `mixed` and `batch8` operate on fresh warm clones. Reset, allocation of the working copy and its destruction are excluded. `convert` changes Binary64 monomials to the normalized basis. `mixed` is a forward transform of Quadratic128 values with Binary64 twiddles. `batch8` times eight interleaved Binary64 forward transforms together.
- `construct` includes creating and dropping the Cantor plan. The throughput unit here is one direction. Other NTT cases count scalar elements, including every column.
- `evaluate` includes zero-initializing an allocated result, copying coefficients, basis conversion, the transform and destruction. `horner` evaluates the same polynomial at the precomputed points, including output allocation and destruction. `interpolate` reuses an owned evaluation vector for the inverse, conversion to monomials and trimming trailing zeros. The input clone and output destruction are outside its timer.
- `extend4` and `padded4` produce n entries from n/4 borrowed entries in a caller-supplied result. They include copying and all arithmetic. The first is systematic and the second uses normalized coefficients.
- [Field controls](../../../crates/field/benches/field.rs) use 512 products per iteration, writing independent results to a preallocated buffer or folding a dependent chain. The in-place MLE fold halves a freshly cloned table, excluding cloning and destruction.

## Final Binary64 retest

The [23-case follow-up](paired/summary.tsv) compares `3813da7` with [779dabd](https://github.com/vladfdp/kyet/commit/779dabd50327ef70799ec7609721cdda2b16debd) under the same recorder settings. The new forward path pairs products and shares the final register correction, with a stricter preflight check for the slice's byte size. Neither transform adds a heap buffer. The inverse path retains the previous scalar products. This second experiment was prompted by the early batch regression. Ratios in the two experiments should not be multiplied together.

| Workload | Binary64 points | Earlier µs | Final µs | Speedup | Paired range |
| --- | ---: | ---: | ---: | ---: | ---: |
| Forward | 4,096 | 20.81 | 17.50 | 1.189× | 1.022–1.291× |
| Forward | 65,536 | 441.19 | 380.49 | 1.162× | 1.043–1.235× |
| Forward | 1,048,576 | 8,848.60 | 7,654.78 | 1.152× | 1.064–1.251× |
| Inverse | 65,536 | 351.44 | 341.70 | 0.998× | 0.988–1.061× |
| Eight-column forward | 256 | 6.49 | 4.72 | 1.238× | 1.185–1.374× |
| Eight-column forward | 65,536 | 3,439.78 | 2,703.89 | 1.221× | 1.176–1.272× |
| Monomial evaluation | 65,536 | 829.56 | 750.67 | 1.047× | 1.044–1.105× |
| Interpolation | 4,096 | 29.62 | 29.53 | 0.979× | 0.967–1.003× |
| Systematic extension | 65,536 | 348.21 | 320.02 | 1.095× | 1.045–1.095× |
| Padded forward | 65,536 | 398.34 | 340.10 | 1.164× | 1.124–1.171× |

All three pairs favored the new forward implementation from 4,096 points up and at every eight-column size. Every inverse and interpolation range crosses one. The [six raw runs and three pair reports](paired/) keep all the results. Reproduce this second comparison from the report checkout.

```sh
runs=$(mktemp -d)
git worktree add --detach "$runs/ref" 3813da76f7cea0848fdf27710bd39748f5db42fd
git worktree add --detach "$runs/opt" 779dabd50327ef70799ec7609721cdda2b16debd
python3 reports/additive-ntt/revisions/compare.py --paired-kernel "$runs/ref" "$runs/opt" "$runs/out"
```
