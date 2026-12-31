# 015 · One-dispatch evaluation and basis conversion

All 133 cases in this report and [016](016-consumers.md) ran at [2fb101bf3a0e0a695f103ed0855688934208bd68](https://github.com/vladfdp/kyet/commit/2fb101bf3a0e0a695f103ed0855688934208bd68) in a clean worktree. The [full comparison](runs/alt-compare.tsv) gives every CPU control, elapsed and device median, live payload estimate and per-process ratio. The [summary](runs/alt-summary.tsv) includes unfiltered medians, ranges and retained counts. [Forward 1](runs/alt-1.tsv) · [Reverse 2](runs/alt-2.tsv) · [Forward 3](runs/alt-3.tsv) · [Reverse 4](runs/alt-4.tsv).

## Revisit the dense evaluation

For an index `i + 2^k j`, split the Boolean equality weight into `L[i] H[j]`. Build the two vectors in the original coordinate order, using one product per parent. A SIMD group computes each contiguous row's dot product with L. Every lane accumulates two unreduced polynomial products under XOR. Remainder is linear so each coordinate can be reduced once per lane. The CPU waits for the partial sums, then contracts with H. [Spartan's factored equality polynomial at d62b961](https://github.com/microsoft/Spartan/blob/d62b961f9497e3c07a921b6da1457cad467598d9/src/dense_mlpoly.rs#L86-L97) is a precedent for the algebra. The bit order, field and GPU schedule here are specific to kyet.

The two factors occupy `16(2^k + 2^(n−k))` bytes. A batch with B tables needs `16 B 2^(n−k)` shared bytes for partial sums. The GPU reads the inputs once and writes the small array, instead of reading and writing every fold. Each input multiplies both low weight coordinates. Factorization also benefits the PMULL control. The original CPU and split CPU columns both include allocation.

| Binary64 → Quadratic128 | CPU fold µs | CPU split k8 µs | GPU drop µs | GPU release µs | GPU split µs | k | CPU fold / GPU split | CPU split / GPU split |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 × 2¹⁶ | 357.27 | 187.94 | 1078.31 | 950.17 | 704.63 | 6 | 0.507× | 0.267× |
| 32 × 2¹⁶ | 6108.58 | 2632.58 | 7177.67 | 4146.46 | 3379.00 | 10 | 1.808× | 0.779× |
| 4 × 2²⁰ | 10616.04 | 5549.08 | 11809.23 | 7457.73 | 6363.67 | 10 | 1.668× | 0.872× |

All GPU split rows include packing, both fresh factors, a single wait, CPU finish, returning the packed input to the pool and usable Rust scalars. The split was selected from the tested candidates for each shape. Both larger shapes beat repeated CPU folding in 4/4 runs. The k8 CPU split beat the fresh GPU split on pooled time at every shape. The prepared resident k10 GPU path won against that CPU at the two larger sizes with a different input boundary. At 2 × 2¹⁶ the best resident prepared factor ran in 707.92 µs. A minimum over independently timed candidates may differ from a corresponding packed call. Do not mix the CPU medians here with the longer Criterion samples from [014](014-regression.md).

A second experiment binds up to six coordinates in registers. After the first mixed fold, lanes exchange adjacent results. Aligned subgroups share the Karatsuba products. Only leaders write the residual table, which the CPU finishes in place. The grouped mask variant delays the parity mask until all products in a residue class have been XORed. Masking distributes over XOR. Partial groups pad with zeros and participate in every shuffle. The design follows [Apple's advice on SIMD widths and barriers](https://developer.apple.com/videos/play/wwdc2020/10631/?time=863). At 2 × 2¹⁶ the six-coordinate tile took 1188.67 µs. Despite earlier elimination of intermediate traffic it lost to ordinary evaluation with recycled buffers. At 4 × 2²⁰ the same choice took 13785.88 µs. The [case ledger](runs/alt-compare.tsv) includes both parity implementations.

## Fixed-access degree-128 conversion

The existing conversion allocates both shared buffers on every call. Reuse those buffers while keeping the same general shader, then change only the shader. Full unrolling splits work into four XOR chains with a constant-address 2 KiB map. This performed poorly. A register or compiler explanation remains unverified. No input-indexed table was used.

| Direction and elements | CPU µs | GPU fresh µs | GPU pooled µs | Fully unrolled µs | CPU / pooled |
| --- | ---: | ---: | ---: | ---: | ---: |
| Quadratic → Binary, 65,536 | 2984.6 | 786.6 | 514.9 | 2916.3 | 5.80× |
| Binary → Quadratic, 65,536 | 2996.3 | 799.2 | 529.5 | 2894.3 | 5.66× |
| Quadratic → Binary, 1,048,576 | 55233.7 | 10615.7 | 5956.1 | 41902.1 | 9.27× |
| Binary → Quadratic, 1,048,576 | 48612.2 | 10400.5 | 6071.0 | 41707.8 | 8.01× |

The map persists across samples. All rows include the Rust input and allocated output. The GPU also copies into shared storage and copies the result out after completion. For input payload S, the GPU holds four payloads plus the map. The two shared buffers can remain cached. Modest unroll factors and sharing a column across outputs warrant a separate sweep.

## Reproduction

The same seven-core Apple M1, 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0 and default release flags as [014](014-regression.md). AC power, 05:23:01–05:23:38 UTC on 26 December 2026. VM counters increased by 45 swap-ins and zero swap-outs. Each process runs seed 42, one preliminary call, one recorded warm-up and nine measured calls per case. Validate every returned element outside the wall timer. The pooled summaries filter severe wall outliers with the existing inclusive quartile rule. Individual process ratios use raw medians. GPU intervals span submitted commands. Zero indicates a host case. Active payloads exclude benchmark oracles, other fixture representations and driver metadata. The first call and initialization costs remain outside these warm workload timings.

Use a fresh destination below target. The runner verifies a clean tree and uses the same working directory as the original benchmarks.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --locked --release -p kyet-metal --example alternatives
python3 "$d/lock.py" dev target/release/examples/alternatives --test
python3 "$d/lock.py" time sh "$d/alternatives.sh" target/bench-runs/m1-alt
r=target/bench-runs/m1-alt
cp "$r/summary.tsv" "$r/alt-summary.tsv"
python3 "$d/compare.py" "$r" alt 4
```

Set `d` to an external copy of the study scripts from the report revision and run from the clean implementation revision. The scripts were added after timing. Formatting, strict docs, workspace and all-target checks, a wasm32 library check, 66 normal tests, 34 explicit Metal tests with validation and the Criterion listing and dry run passed. The agent reviews covered accumulator parity, ordering, barriers, the bit transpose and the separate working sets.
