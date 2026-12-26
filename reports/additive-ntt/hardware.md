# Apple M1 field kernels for additive transforms

This is a standalone [field experiment](../../crates/field/examples/ntt_pmull.rs). Its results describe complete single-thread forward transforms with a prepared twiddle plan. The same executable includes a direct scalar control, field-specific alternatives and short instruction probes.

## Results

A paired ordinary PMULL loop at eight butterflies per iteration reached 264.90 µs at 65,536 points. The faster precomputed quotient variant reached 262.08 µs but doubled the twiddle footprint. These two kernels were within about 1% at that size. The register lookup did little for this loop, and the scalar version of that lookup made the fused approach slower. **A reduction trick that saves one PMULL need not speed up the transform.**

The [raw results](hardware/) cover 65 Binary64 schedules and 12 wider treatments at four sizes, with three independent shuffled orders and 21 samples each. Every run passed its full-output comparisons. Entries below are medians of the three run medians in µs. Speedups are medians of the three within-run control-to-treatment ratios. The control is the scalar loop for Binary64 and the corresponding native loop for Binary128, Quadratic128 and mixed products. All medians include every sample. Differences in the third decimal place do not establish an ordering.

| Binary64 kernel | 256 | 4,096 | 65,536 | 524,288 | Speedup at 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scalar control | 0.759 | 16.517 | 382.10 | 3,874.71 | 1.00× |
| Serial, 8 | 0.569 | 12.680 | 264.90 | 2,678.33 | 1.44× |
| Packed, 8 | 0.598 | 13.498 | 283.46 | 2,887.79 | 1.35× |
| Table, 8 | 0.569 | 12.613 | 264.71 | 2,684.04 | 1.44× |
| Shoup, 8 | 0.576 | 12.418 | 262.08 | 2,644.88 | 1.46× |
| Shoup, 16 | 0.584 | 12.610 | 262.50 | 2,595.58 | 1.46× |
| Shifts, 16 | 0.638 | 14.161 | 295.77 | 2,941.96 | 1.29× |
| Montgomery, 8 | 0.651 | 14.298 | 298.56 | 2,992.71 | 1.28× |
| Montgomery with table, 8 | 0.594 | 13.087 | 273.81 | 2,755.88 | 1.40× |
| Montgomery with shifts, 8 | 0.678 | 15.061 | 312.69 | 3,128.50 | 1.22× |
| Fused scalar, 4 | 0.637 | 14.525 | 308.48 | 2,949.79 | 1.24× |
| Fused scalar with table, 4 | 0.698 | 15.907 | 337.85 | 3,214.54 | 1.13× |
| Fused pair, 4 | 0.600 | 13.618 | 288.90 | 2,759.25 | 1.32× |
| Fused pair with table, 4 | 0.571 | 13.093 | 279.90 | 2,699.46 | 1.37× |
| Fused pair with byte PMULL, 4 | 0.683 | 15.690 | 334.15 | 3,199.46 | 1.14× |

| Wide kernel | 256 | 4,096 | 65,536 | 524,288 | Speedup at 65,536 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Binary128 native | 1.417 | 32.289 | 755.67 | 7,994.25 | 1.00× |
| Binary128 schoolbook | 1.263 | 28.970 | 667.23 | 6,981.62 | 1.14× |
| Binary128 prepared | 1.072 | 23.921 | 538.21 | 5,596.46 | 1.42× |
| Binary128 runtime | 1.204 | 26.723 | 599.04 | 6,281.46 | 1.26× |
| Quadratic128 native | 4.192 | 96.624 | 2,071.92 | 20,175.58 | 1.00× |
| Quadratic128 lazy | 1.730 | 40.475 | 909.40 | 9,434.42 | 2.29× |
| Quadratic128 table | 1.645 | 38.318 | 867.31 | 9,123.67 | 2.38× |
| Quadratic128 prepared | 1.418 | 32.580 | 702.21 | 7,330.00 | 2.96× |
| Mixed native | 1.312 | 29.551 | 669.50 | 6,943.46 | 1.00× |
| Mixed full | 4.196 | 96.814 | 2,068.65 | 20,177.92 | 0.32× |
| Mixed pair | 1.145 | 25.966 | 577.06 | 6,119.88 | 1.16× |
| Mixed table | 1.053 | 23.906 | 536.08 | 5,713.54 | 1.25× |

The native Quadratic128 product emits a call to its out-of-line multiplication implementation in this build. The alternatives inline their arithmetic. This comparison combines the effects of inlining and arithmetic changes. The third campaign showed substantial drift on wide cases. Mixed native at 65,536 took 667, 670 and 1,244 µs across campaigns. Its paired table variant took 536, 535 and 994 µs. Using the within-run ratio limits the effect of this variation. The prepared results also exclude building their extra columns. None of these ratios compares against another library.

### Retest after improving Quadratic128

[Revision 3813da7](https://github.com/vladfdp/kyet/commit/3813da7) adds inline expansion to the quadratic product and uses a shift and reduction for multiplication by the generator. We reran the identical wide driver with all three order seeds. The [first](hardware/inline-1.tsv), [second](hardware/inline-2.tsv) and [third](hardware/inline-3.tsv) runs also include the same Binary128 and mixed controls. At 65,536 points the new ratios against each family's native treatment were as follows.

| Treatment | Native µs | Alternative µs | Within-run speedup |
| --- | ---: | ---: | ---: |
| Binary128 runtime | 1,070.15 | 821.48 | 1.31× |
| Binary128 prepared | 1,070.15 | 772.54 | 1.39× |
| Quadratic128 lazy | 1,804.04 | 1,191.44 | 1.51× |
| Quadratic128 table | 1,804.04 | 1,147.60 | 1.58× |
| Quadratic128 prepared | 1,804.04 | 924.79 | 1.95× |
| Mixed full | 899.00 | 1,910.94 | 0.48× |
| Mixed pair | 899.00 | 766.38 | 1.17× |
| Mixed table | 899.00 | 711.56 | 1.25× |

The gain of the prepared quadratic approach drops to 1.95× against this stronger control. The ordinary Binary128 multiply is unchanged but its absolute time moved by 42%. The campaigns were sequential. No paired historical speedup follows. The driver calls ordinary multiplication for its Binary128 control and tests its own runtime column kernel independently of the library's new repeated-factor method.

## Throughput model

Inspection of the emitted scalar loop found PMULL, two PMULL2 instructions and EOR3 per product, with moves to and from the integer register file for the surrounding butterfly. The vector kernels expose independent pairs. The [instruction probes](../../crates/field/examples/ntt_pmull/issue.rs) repeat a register sequence 64 times per branch. In the three campaigns the median elapsed time per independent PMULL was 0.08366, 0.07955 and 0.07953 ns. PMULL2 and alternating PMULL/PMULL2 agreed to 0.0001 ns. A stream of three dependent multiplies per product with independence between products measured 0.25102, 0.23862 and 0.23856 ns per product.

The 65,536-point schedule has 524,288 butterflies. Issuing only two PMULLs per butterfly at 0.07955 ns each would already use 83.4 µs. Three would cost 125.1 µs. A 5× gain over 262.08 µs would require 52.4 µs in total. This estimate ignores all other work and assumes the measured issue rate holds. It explains the difficulty of that target with the same single-core decomposition. It does not bound other algorithms, layouts, parallel schedules or devices.

## Why these instructions

The host has an Apple M1, 8 GiB of unified memory, macOS 26.6.2 and Rust 1.92.0 for `aarch64-apple-darwin` with LLVM 21.1.3. Four performance and four efficiency cores can yield different timings under the OS scheduler. This run used one thread with no affinity or frequency lock. [Apple M1 architecture](https://www.apple.com/newsroom/2020/11/apple-unleashes-m1/) and [MacBook Air specifications](https://support.apple.com/en-us/111883).

`rustc --print cfg` lists AES, NEON and SHA3 on this target. The low and high polynomial multiply intrinsics each compute **one** 64 × 64 → 128-bit carryless product. Using both on a pair of words keeps both operands in the vector register file. EOR3 can combine three vectors directly. The example uses two ordinary XORs on an Apple AES+NEON target lacking SHA3, and skips execution on other targets. [Arm ACLE polynomial operations](https://arm-software.github.io/acle/neon_intrinsics/advsimd.html#polynomial-multiply), [Rust low-lane](https://doc.rust-lang.org/core/arch/aarch64/fn.vmull_p64.html) and [high-lane intrinsics](https://doc.rust-lang.org/core/arch/aarch64/fn.vmull_high_p64.html).

The public [Apple Silicon CPU Optimization Guide page](https://developer.apple.com/documentation/apple-silicon/cpu-optimization-guide) links to a guide requiring a developer account and an additional agreement. We used the public page and our own measurements. No unpublished instruction latency figures enter these estimates.

## Binary64 choices

Let `D = X^64`, `C = X^4 + X^3 + X + 1` and `P = D + C`. For any two-word polynomial, `lo` and `hi` extract the coefficients below and above the D boundary. All sums below are XOR. A forward butterfly sets `a ← a + bt`, then `b ← b + a` with the updated a. The twiddle t is constant across the halves of a given block.

| [Staged kernel](../../crates/field/examples/ntt_pmull/matrix.rs) | Per-product PMULL instructions | Plan bytes per twiddle read | Last reduction |
| --- | ---: | ---: | --- |
| scalar | 3 | 8 | Ordinary kyet `Binary64` multiplication |
| serial | 3 | 8 | Complete each reduction before packing the two low halves |
| packed | 3 | 8 | Pack each pair of corresponding low halves before XOR |
| table | 2 | 8 | Register TBL on the remaining four-bit carry |
| shoup | 3 | 16 | Exact quotient from the high half, final PMULL |
| shifts | 2 | 16 | Quotient times `(1 + X)(1 + X³)` by shifts and XOR |
| mont | 3 | 16 | Montgomery correction by PMULL |
| mont-table | 2 | 16 | Montgomery correction by register TBL |
| mont-shifts | 2 | 16 | Montgomery correction by shifts and XOR |

For a product p the first fold is `m = hi(p) C`. The output is `lo(p) + lo(m) + hi(m) C`. Since `hi(m)` fits in a nibble, a 16-byte vector register holds all possible corrections. TBL selects a byte per lane and zeros the other bytes because table entry zero is zero. This is the reduction in [Lemire and Kaser, §4.4](https://arxiv.org/pdf/1503.03465#page=7) applied to a pair of products. No operand-indexed memory access is needed for TBL. We make no constant-time claim.

Two other families precompute the division `Dt = Pq + r`. Here `q = t + hi(Ct)`, since multiplying the four-bit carry by C cannot overflow a word. We compute `r = Ct mod P`.

* **Shoup-style quotient.** The quotient of bt by P is exactly `hi(bq)`. In `bt/P = bq/D + br/(DP)` the second term has negative degree, so it contributes no polynomial part. The result is `lo(bt) + lo(hi(bq) C)`. The first two products can issue independently. [Harvey §2](https://arxiv.org/pdf/1205.2926#page=4) describes the analogous precomputation for prime fields. The degree argument here explains why the binary version needs no extra correction step.
* **Montgomery form.** Put `z = lo(bq)`. Then `br + zP` is divisible by D, and division gives exactly `hi(br) + z + hi(zC)`, congruent to bt modulo P. The last carry uses only the top four bits of z. All transform inputs and outputs stay in the native representation. The precomputed q and r account for the additional twiddle traffic.

Each staged vector variant tries 2, 4, 8, 16 and 32 words per half per inner loop iteration, falling back to pairs on shorter rows. The last stage uses LD2 and ST2 for adjacent butterflies. The [by-value kernels](../../crates/field/examples/ntt_pmull/pairs.rs) fuse two stages, process 2, 4, 8 or 16 words per quarter and finish in eight-point blocks. They compare scalar arithmetic, scalar TBL, paired arithmetic, paired TBL, a different XOR order and packed byte multiplication for the last carry. A by-value input is an array of two native words. No load or store through a field pointer is needed.

## Degree 128 and mixed products

Each [wide comparison](../../crates/field/examples/ntt_pmull/wide.rs) uses the same radix-two traversal for its four treatments. The arithmetic depends on the coefficient field.

* **Binary128.** The native implementation combines three Karatsuba products and two reductions. Schoolbook forms both cross products separately. A third route uses the two columns `t` and `X^64 t mod (X^128 + 0x87)`. For input `a + b X^64`, four independent limb products give two coefficient sums, followed by just one multiply by `X^64` modulo the field polynomial. This last operation swaps the limbs and adds `0x86` times the old high limb. The prepared route stores both columns transposed. The runtime route generates the second column from t inside each block.
* **Quadratic128.** For input `a + bY` and twiddle `c + dY`, the result is `(ac + bd) + (ad + bc + Xbd)Y`. The lazy and table routes form both polynomials before reducing. In particular `bd` has degree at most 126, so `Xbd` fits in 128 bits. The two routes differ in the last carry instruction. The prepared route uses two dot products with columns `[c, d]` and `[d, c + Xd]`, then reduces both with TBL.
* **Binary64 domain with Quadratic128 coefficients.** Every twiddle has d equal to zero. The native control calls `mul_base`. The full-product control uses ordinary quadratic multiplication with an embedded twiddle. Pair and table multiply both coordinates by the same scalar in vector registers. This experiment stores the embedded twiddle in two words even for this case.

## Device boundary

Apple's [Metal Shading Language specification, 2026-06-04](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf#page=25) exposes 64-bit integer types. We found no MSL equivalent for the CPU's PMULL polynomial operation in that specification. The [Metal arithmetic experiment at 0924a65](https://github.com/vladfdp/kyet/blob/0924a65/reports/metal-acceleration/002-arithmetic.md) instead used spaced 32-bit subproducts, shifts and fixed-challenge tables for folds. An NTT varies the challenge by block and has dependent stages. A 4 KiB per-twiddle table at every node of a 65,536-point tree would occupy almost 256 MiB. A separate GPU implementation would need to count table generation, dispatch, synchronization, intermediate residency and any basis conversion. [Apple's command buffer guidance](https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/MTLBestPracticesGuide/CommandBuffers.html) describes submission and synchronization costs. The separate [Metal NTT experiment](metal.md) covers device dispatch and timing.

## Reproduction and safeguards

Each campaign measures its alternatives and controls in a single executable built from the same lockfile. The first three campaigns used [8856d01](https://github.com/vladfdp/kyet/commit/8856d01), with the field and polynomial source from [ef8b916](https://github.com/vladfdp/kyet/commit/ef8b916). The scalar arithmetic in those runs is unchanged from `ae42fa258b8f3d77919b238bc7ee72fe58d6cdba`. For the retest rebuild at `3813da7` and repeat only the WIDE commands, saving as `inline-$i.tsv`. These internal comparisons do not supply a historical additive NTT timing for main. See the [workspace comparison guide](../../benches/README.md#stable-comparisons-across-revisions) for the separate Criterion procedure. No extra Rust flags were set.

```sh
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS PROBE WIDE FILTER
cargo rustc --locked --release -p kyet-field --example ntt_pmull -- --emit=asm
cargo test --locked -p kyet-field --example ntt_pmull
cargo clippy --locked -p kyet-field --example ntt_pmull --no-deps -- -D warnings
bin=target/release/examples/ntt_pmull
d=target/ntt-pmull-rerun
mkdir -p "$d"
export ROUNDS=21 WORK=2097152
for i in 1 2 3
do
  export NTT_SEED=$i
  PROBE=1 "$bin" > "$d/issue-$i.tsv"
  "$bin" 8 12 16 19 > "$d/binary64-$i.tsv"
  WIDE=1 "$bin" 8 12 16 19 > "$d/wide-$i.tsv"
done
```

The following command aggregates the archived observations without an M1. It prints the input exponent, kernel, median µs and within-run speedup for each case.

```sh
python3 - <<'PY'
import csv
from pathlib import Path
from statistics import median

for group in ("binary64", "wide", "inline"):
    rows = {}
    for path in sorted(Path("reports/additive-ntt/hardware").glob(f"{group}-[123].tsv")):
        with path.open() as handle:
            for row in csv.DictReader(handle, delimiter="\t"):
                rows.setdefault((row["log_n"], row["kernel"]), []).append(row)
    for (log, kernel), runs in rows.items():
        assert len(runs) == 3
        us = median(float(r["median_ns"]) for r in runs) / 1000
        speedup = median(float(r["control_ratio"]) for r in runs)
        digits = 3 if int(log) <= 12 else 2
        print(group, log, kernel, f"{us:,.{digits}f}", f"{speedup:.2f}")
PY
```

The seeded shuffle changes order between rounds and campaigns. Each campaign uses the same deterministic input sequence. The Binary64 directions are polynomial words `1 << i` and the offset is `0xc243a68a971fe80e`. Wide domains use the same low-coordinate directions in their own representation and seeded offsets, with the upper coordinate forced to zero for mixed products. This gives per-field comparisons only.

Each treatment must match its scalar control on every element before timing. Additional Binary64 checks use shifts zero, all ones and seeded values at log lengths 2 through 10, with independent evaluation by the defining products through log length 5. The staged reduction families check all single-bit operand pairs plus zero and all ones, with complementary words in lane two. Wide products check 130 × 130 operands against native arithmetic. The mixed products check embedded inputs in that grid. The wide transforms also check log lengths 2 through 10.

Each recorded round starts with a fresh copy, then times `ceil(WORK / (N log₂ N))` in-place transforms, feeding each output into the next and dividing by the iteration count. Allocation, copying, setup, conversion between field representations, comparisons and destruction stay outside the measured interval. The results include native word extraction and assembly of field elements where used. No transform allocates heap scratch. The experiment retains the input, reference output and working copy, plus all alternative twiddles. This is 24N + 24(N−1) payload bytes for Binary64, and 48N + 48(N−1) bytes for the wide comparisons. Counts exclude spare capacity, allocator overhead, row descriptors and timing records. A deployed single variant would retain just one table of values and the twiddle data it reads.
