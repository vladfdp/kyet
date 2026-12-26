# 017 · Dense products, packed rows and fixed scans

[65076e1344fd2d28fffff46a6e039468017742fd](https://github.com/vladfdp/kyet/commit/65076e1344fd2d28fffff46a6e039468017742fd) ran 167 treatments six times. The packed Boolean path cleared 10× against the prepared single-thread CPU scan in **all six** processes at both 20-variable sizes. This result applies to tables stored as bits. Ordinary Binary64 tables have 64 coefficients per field element and need a different kernel.

[Every case and per-process ratio](runs/tune-compare.tsv) · [Raw, filtered, GPU and payload summaries](runs/tune-summary.tsv) · Samples [1](runs/tune-1.tsv), [2](runs/tune-2.tsv), [3](runs/tune-3.tsv), [4](runs/tune-4.tsv), [5](runs/tune-5.tsv), [6](runs/tune-6.tsv).

## Packed Boolean inputs

Each row holds 1,024 bits. A bit masks its whole low weight. The GPU XORs the contributions, then the CPU applies one high weight per completed row. All addresses are independent of input values. The previous shader assigns a group of 32 lanes to a row. Variants 0–3 use 1, 2, 4 and 8 lanes per row to share weight loads across rows. Variant 4 computes four rows together. Variant 5 loads four words at a time, eight times per lane. Variant 6 transposes the weights for contiguous loads. Variant 7 transposes the weight bits, XORs masked input words and takes the parity of each result. The latter two include the 16 KiB transpose on every call.

| Tables × entries | Packed CPU µs | Prior GPU µs | Two lanes µs | GPU interval µs | CPU / two lanes | Raw process ratios |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 × 2¹⁶ | 100.479 | 275.334 | 353.416 | 86.417 | 0.28× | 0.17–0.49× |
| 64 × 2¹⁸ | 9427.292 | 2119.417 | 899.667 | 583.729 | 10.48× | 7.16–14.63× |
| 64 × 2²⁰ | 37856.709 | 4624.667 | 2060.708 | 1303.146 | 18.37× | 12.63–39.49× |
| 128 × 2²⁰ | 61894.688 | 8988.666 | 3658.667 | 2583.750 | 16.92× | 12.76–48.27× |

Both sides reuse the point factors and return the same Rust scalars. GPU wall includes the input copy, pooled allocation, dispatch, synchronization, CPU finish and readback. With P input bytes the GPU path holds P source bytes, a P-byte copy and P/8 partials plus weights, point and result. The scalar CPU keeps only the source and the same weights, point and result. The two-lane path loses badly on small inputs. At 2¹⁸ × 64 the pooled ratio clears 10× but two processes miss. Using the fastest CPU process and slowest two-lane process as a conservative sensitivity check gives 12.47× at 64 tables and 12.58× at 128 tables of 2²⁰ entries. This uses the prepared single-thread scalar control. The large spread in CPU times warrants a new seed, stronger CPU control and fresh preparation inside the timer before drawing a deployment conclusion. See [the confirmation](018-confirmation.md).

## Arbitrary Binary64 inputs

Grouped partial products collect the terms with the same residue modulo four before masking. Deferred masking also combines successive products by XOR before selecting the residue bits. XOR distributes over a fixed mask. Integer carries remain local to each spaced multiplication. Split computes one coordinate per group, reading the input twice. Every variant preserves low-bit order, reduces before storing each row and applies the high weights on the CPU. The 47 cases include fresh weights, both packing policies and the [original single-dispatch schedule](015-alternatives.md).

| Tables × entries | PMULL µs | Split CPU k8 µs | Prior GPU drop µs | Prior GPU release µs | New released GPU µs | PMULL / new |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 × 2¹⁶ | 258.771 | 133.250 | 1118.917 | 974.688 | 778.583 split k9 | 0.33× |
| 32 × 2¹⁶ | 4033.313 | 1993.833 | 7462.292 | 4718.895 | 4221.520 original k8 | 0.96× |
| 4 × 2²⁰ | 6828.334 | 3636.375 | 12163.729 | 8086.896 | 7591.250 grouped k8 | 0.90× |

On the regression shape, split k9 beat both release and original k9 in 6/6 processes. Its 496.147 µs median GPU interval alone exceeds the 20.8 µs budget implied by [the longer CPU baseline](014-regression.md). The new path uses 8,192 B shared low weights, 2,048 B host high weights and 4,096 B partials. The old borrowed path needed 1.5 MiB scratch. The larger cases were sensitive to order. Keep explicit controls and avoid extrapolating these rankings.

## Fixed degree-128 maps

The 80 cases cover both directions with 2¹⁸ and 2²⁰ inputs. The 18 variants combine device or constant pointers, 1, 4 or 8 columns per step and 1, 2 or 4 outputs per thread. The index is nine times the pointer choice plus three times the step choice plus the output choice, all zero-based. Threads share columns across outputs and advance by the grid size so adjacent lanes read adjacent elements. The final group guards each partial output. Every scan visits all 128 columns. The benchmark includes copies, warm shared buffers and returned Rust words. Active storage remains four payloads plus the cached 2 KiB map.

| Direction and entries | CPU µs | Pooled general µs | Variant 17 µs | GPU interval µs | CPU / v17 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Quadratic → Binary 2¹⁸ | 9801.354 | 3469.812 | 1976.312 | 1298.125 | 4.96× |
| Binary → Quadratic 2¹⁸ | 8645.750 | 3456.666 | 1828.875 | 1298.375 | 4.73× |
| Quadratic → Binary 2²⁰ | 30503.021 | 7519.938 | 6439.500 | 5105.312 | 4.74× |
| Binary → Quadratic 2²⁰ | 32301.438 | 7784.958 | 6757.375 | 5106.313 | 4.78× |

Variant 17 has the shortest pooled device interval in all four cases. Other variants sometimes finish slightly earlier on the host. The earlier CPU times in [015](015-alternatives.md) differed materially, so all ratios here use the same campaign.

## Reproduction

Use the clean implementation revision above with the scripts from this report available outside it. Run from the workspace root with a fresh destination below target/bench-runs. The same [sampling and filtering](015-alternatives.md#reproduction) applies. Seed 42, seven-core M1, 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0, default release flags, AC power. The exclusive lock covered 05:31:29–05:32:41 UTC on 26 December 2026. VM counters increased by four swap-ins and zero swap-outs. Each case had one preliminary check, one recorded warm-up and nine checked measurements per process. Odd processes ran forward. Even processes reversed the shapes and treatments within each workload family. No timed Metal validation. All 9,018 measured calls passed their value checks.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --locked --release -p kyet-metal --example alternatives
python3 "$d/lock.py" dev target/release/examples/alternatives --tune --test
python3 "$d/lock.py" time sh "$d/tune.sh" target/bench-runs/m1-tune
cd_target=target/bench-runs/m1-tune
cp "$cd_target/summary.tsv" "$cd_target/tune-summary.tsv"
python3 "$d/compare.py" "$cd_target" tune 6
```

Set `d` to the saved study script directory. Formatting, workspace checks, all targets, wasm library check, strict documentation, 67 ordinary tests, 40 explicit device tests with validation, both tuning smoke orders, the allocation diagnostic and six Criterion dry runs passed. Independent reviews checked the masking algebra, thread ownership, tails, pooled buffers and matched timing boundaries.
