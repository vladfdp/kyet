# First sumcheck binding on Metal

This macOS experiment evaluates the Binary64 branch of the prover's first binding for two or ten input columns. Each source column is a low-bit-first multilinear table of length N = 2ⁿ. Both implementations return N/2 Quadratic128 values per column. Later rounds, bit and extension inputs, proof messages and verifier work are outside the experiment. The portable Rust prover remains independent of Swift and Metal.

From the workspace root on Apple silicon, use stable Rust, Python 3.10+ and the Apple command line tools. The Swift host compiles the Metal source at runtime. Use a fresh name per recording. Run the two measurements without overlapping builds or other benchmarks.

```sh
tool=crates/sumcheck/benches/metal/run.py
python3 -B "$tool" --build
python3 -B "$tool" --check
python3 -B "$tool" --run sc16-forward
python3 -B "$tool" --run sc16-reverse --reverse
```

The build produces standalone executables under `target/sc16`. Rebuild after source changes. The check compares a Swift host implementation against every Rust output, including a high-bit reduction vector and the 8, 12, 16 and 18 variable fixtures. Each available GPU path also checks all outputs after every dispatch, including warm-ups. A machine without a Metal device reports GPU unavailability and can still validate the host and record the CPU. An unavailable 64-bit pipeline is recorded separately. Missing GPU rows carry no performance or correctness claim.

## Mapping

Rust generates columns in ID order using the benchmark SplitMix64 seed `0xffc7451a8e63019b`, then two challenge words. The temporary fixture is little-endian. It contains two Binary64 challenge coordinates, the contiguous Binary64 columns, then the expected folded columns in constant-coordinate-first order. This private benchmark layout does not define a wire format.

For each adjacent pair a, b and challenge (r₀, r₁), the output is (a + r₀(a+b), r₁(a+b)). Rust calls `Mle::fold_ext` on each source, as in [the prover's base-column fold](../../src/inputs.rs). A GPU thread reads one 16-byte pair and writes one 16-byte output. Column lengths are even, so flattening cannot cross a column boundary. Padded threads check the total pair count. The kernels implement carryless multiplication by shifting and XORing, reducing a high carry by `0x1b` in the same step. A 32-bit implementation uses low/high limbs for each coordinate. A second implementation uses unsigned 64-bit words. Metal specifies unsigned 64-bit integers from language version 2.2. Comparing both layouts measures the cost on the selected device. Neither path assumes a hardware polynomial-multiply instruction. [Metal Shading Language Specification, June 2026, Table 2.1](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf#page=26)

## Timing boundaries

Each recording saves `run.json` and raw `samples.tsv` under `target/bench-runs/<name>`. These are standalone wall-clock samples. Use the per-case median of `elapsed_ns` across the ten recorded invocations after three warm-ups. The recorder keeps every sample. Reversal changes the order of sizes, CPU versus GPU, kernel layouts and full versus resident runs. Compare corresponding rows under identical source hashes, toolchains and sampling settings. The small cases can be dominated by timer overhead.

- `cpu` includes constructing the outer result vector and all output column allocations. Its inputs are ready native vectors.
- `u32_full` and `u64_full` include fresh shared input and output buffers, the copy of the input words into the Metal buffer, setting the challenge and count, encoding and submitting one command buffer, waiting for completion and copying the output to owned host bytes. The initial storage already uses native little-endian words. There is no transpose. This measures a host-to-host operation from a flat source. A production caller with separate columns would need to gather them into the input buffer and handle the returned bytes.
- `u32_resident` and `u64_resident` reuse both buffers. These timings start with resident data and include command creation, encoding, submission and synchronization. They omit initial staging and output copies.
- All timing windows end with a live result. Destruction, fixture file I/O, validation and process startup are outside the clocks. Validation reads the results between iterations, including the resident cases. Device and queue initialization and source-to-pipeline setup are separate per-case fields in `run.json`. Driver caches may persist across processes.

A shared buffer is accessed by the CPU only before submission or after command completion. [Apple shared storage](https://developer.apple.com/documentation/metal/mtlresourceoptions/storagemodeshared) [Apple synchronization](https://developer.apple.com/documentation/metal/mtlcommandbuffer/waituntilcompleted%28%29)

The full path records allocation, packing, submission, wait and readback time separately. The optional `gpu_ns` field uses the command buffer's GPU time interval after completion. It overlaps the CPU interval and should never be added to it. [Apple command buffer timestamps](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime)

## Derived storage and traffic

For k columns the source and output each occupy I = 8Nk bytes. The CPU operation needs 2I in live tables. The reference retained for validation adds I. The full Metal process holds the original source, both shared buffers and the owned result copy, plus the reference, for a 5I payload. The resident process retains 4I including validation. At n = 18 and k = 10, I is 20 MiB. These estimates omit metadata, the challenge, any unused capacity and driver-managed memory.

The kernel reads I and writes I. The input and output copies each move an additional I in the full path. Divide 2I by elapsed nanoseconds for logical fold throughput in decimal GB/s. This measure does not estimate physical memory-bus traffic.
