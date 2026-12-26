# 016 · Consumer workloads and Boolean layouts

These experiments extend the original phase boundary at the user's request. They keep the Metal crate independent of the other branches. [Protocol, hardware, revision 2fb101b and commands](015-alternatives.md#reproduction) · [All 133 matched cases](runs/alt-compare.tsv).

## Phase 3 · Product messages and additive evaluation

For adjacent tables A and B the first round message is the sum of the products of the two linear restrictions over all Boolean suffixes. Each term contributes its value at zero, value at one and leading coefficient. In characteristic two their XOR gives the linear coefficient. This avoids evaluating at an integer two that maps back to zero. The [Arkworks prover at d241e9b](https://github.com/arkworks-rs/sumcheck/blob/d241e9b17f48989831534975eb8e43adc8ec71d3/src/ml_sumcheck/protocol/prover.rs#L69-L151) also forms products over suffixes. The coefficient scheme here fits Binary64.

Every SIMD group accumulates up to 256 suffixes. Lane sums use unreduced products and reduce once, then the CPU combines the 24-byte partials. The caller receives the message before using the challenge. The complete comparison includes packing, two waits, the consuming fold and returned Rust tables. The GPU interval sums the command intervals. The challenge is a seeded input to the harness. The implementation covers the first two-factor round only. It does not construct a transcript, general circuit or a complete proof.

The additive transform uses the [Lin–Chung–Han basis](https://arxiv.org/pdf/1404.3458v2), sections II and III. Normalize each low-subspace vanishing polynomial to one at its next basis generator. Each index selects the product of the normalized factors at its set bits. The two cosets differ by one in the current normalized factor. Thus a pair of coefficients contributes `a + tb` and `a + tb + b`. Iterate from larger to smaller blocks using one dispatch per level and a single wait. All points are distinct Binary64 bit patterns in increasing order. Direct root products check each basis vector through five variables.

| Workload | CPU µs | GPU µs | CPU / GPU | Boundary |
| --- | ---: | ---: | ---: | --- |
| Product message, 2 × 2¹⁶ | 80.69 | 404.29 | 0.20× | Resident inputs |
| Product round, 2 × 2¹⁶ | 171.67 | 909.00 | 0.19× | Rust to Rust |
| Product message, 2 × 2²⁰ | 1462.69 | 1481.17 | 0.99× | Resident inputs |
| Product round, 2 × 2²⁰ | 3203.33 | 11869.38 | 0.27× | Rust to Rust |
| Binary64 FFT, 2¹⁶ | 748.56 | 964.96 | 0.78× | Cached twiddles |
| Binary64 FFT, 2¹⁶ | 771.25 | 1406.12 | 0.55× | Fresh plans |
| Binary64 FFT, 2²⁰ | 16063.71 | 7534.23 | 2.13× | Cached twiddles |
| Binary64 FFT, 2²⁰ | 17912.61 | 9882.06 | 1.81× | Fresh plans |

The larger FFT won in all four processes with and without setup. With N points the CPU uses one N-element output, the GPU one reusable shared N-element buffer and a Rust output. Each plan holds N−1 elements. New plans briefly coexist during upload. Additive evaluation has nN/2 butterflies and nN/2 − (N−1) nonzero products. Logical GPU table traffic is 16nN bytes plus 8(nN/2 − N + 1) bytes of factor reads. At 2²⁰ the median plan-only cost was 429 µs and the upload-only cost 1260 µs. Both include destruction. This experiment evaluates a polynomial already supplied in the stated basis. It omits conversion from arbitrary monomial input.

## Phase 4 · Packed and bit-sliced Boolean MLEs

Test an input format common to binary computations. These tables contain only zero and one. They do not replace the arbitrary Binary64 test. In the packed format bit i of a table resides at word i/32, bit i modulo 32. The sliced format stores one word per evaluation index across a panel of 32 tables. Fewer than 32 tables can use the packed format.

Split each point at ten coordinates. One SIMD group handles 1,024 packed bits with fixed-address masks against the low weights. The sliced kernel transposes 32 positions by 32 tables in five shuffle stages before applying the weights. Eight SIMD groups combine results through 4 KiB of threadgroup storage. The CPU applies the high factors. [Irreducible's binary tower study](https://www.irreducible.com/posts/slicing-up-binary-towers) and [Binius transpose at 47675e1](https://github.com/IrreducibleOSS/binius/blob/47675e19c86c0fb676f75437073a77af8e337938/crates/field/src/transpose.rs#L18-L69) motivated testing bit planes. Their performance does not predict M1 performance.

| Boolean MLE workload | Input | Matched CPU µs | Metal µs | CPU / Metal |
| --- | --- | ---: | ---: | ---: |
| 2 × 2¹⁶ | Native packed, prepared | 82.3 | 222.5 | 0.37× |
| 32 × 2¹⁶ | Native packed, prepared | 1315.8 | 619.2 | 2.13× |
| 64 × 2¹⁶ | Native packed, prepared | 2985.3 | 1036.3 | 2.88× |
| 32 × 2¹⁸ | Native packed, prepared | 5987.4 | 1501.8 | 3.99× |
| 64 × 2¹⁸ | Native packed, prepared | 11361.0 | 1803.4 | 6.30× |
| 64 × 2¹⁸ | Native sliced, prepared | 10326.5 | 2085.7 | 4.95× |
| 64 × 2¹⁸ | Dense, pack on call | 48604.2 | 8009.5 | 6.07× |

Native CPU controls use the same prepared weights, traverse the same compact input format and avoid GPU dispatch. Native GPU times include input staging and scalar materialization. The dense row compares CPU folding with packing every dense bit, building weights and returning results from Metal. It assumes the zero/one precondition. Separately, the raw ledger's fresh native GPU rows build weights during the call, so comparisons against prepared CPU controls favor CPU. For P packed bytes, the shared copy costs P, the partial array P/8 and the two factors `16(1024 + 2^(n−10))` bytes. A dense Binary64 source occupies 64P. The producer's format is decisive. Dividing the dense CPU time by native packed GPU time would mix two different boundaries.

## Related designs and scope

[Apple's Metal compute guidance](https://developer.apple.com/videos/play/tech-talks/10580/) motivates checking execution width, register pressure and threadgroup resources. [Mopro Metal MSM](https://github.com/zkmopro/gpu-acceleration) explores changing data layout and the CPU/GPU split. [ICICLE sumcheck tests](https://github.com/ingonyama-zk/icicle/blob/main/wrappers/rust/icicle-core/src/sumcheck/tests.rs) distinguish resident execution. [MetalFFT](https://github.com/ralph-e-boy/MetalFFT) compares radix groupings on Apple Silicon for a complex FFT. Those are different mathematical operations or devices. No speedup is transferred from any external implementation. These projects are selected primary references, not an exhaustive performance ranking.
