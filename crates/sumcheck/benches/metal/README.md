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

The build produces standalone executables under `target/sc16`. Rebuild after source changes. The check compares a Swift host implementation against every Rust output, including a high-bit reduction vector and the 8, 12, 16 and 18 variable fixtures. Each available GPU path also checks all outputs after every dispatch, including warm-ups. A machine without a Metal device reports GPU unavailability and can still validate the host and record the CPU. When a device is present both widths must build and pass. Cargo reports the actual library paths, including when a native build target is explicit. Missing GPU rows carry no performance or correctness claim.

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

## Whole proofs with a Metal first fold

The separate hybrid driver measures full interactive proofs of a two-column product and a three-column cubic. All inputs are dense Binary64 tables. Challenges and messages are in Quadratic128. Only the first binding can run on Metal. All later rounds and the original verifier run on the CPU.

Use a 64-bit little-endian Mac with a Metal device supporting both kernel widths. Run from the workspace root with stable Rust, Python 3.10+ and the Apple command line tools. Reserve the workspace timing lock and avoid concurrent builds or benchmarks while recording. A run requires a clean commit and a fresh name.

```sh
tool=crates/sumcheck/benches/metal/hybrid.py
python3 -B "$tool" --build
python3 -B "$tool" --check
python3 -B "$tool" --run sc31
```

The build links the three release workspace libraries with a standalone Rust driver and an optimized Swift dynamic library under `target/sc31`. The Rust executable searches for its dynamic library alongside itself via `@loader_path`. Rebuild after changing the sources, flags or toolchain. The ordinary crates do not link Swift or Metal. Device setup or either shader compilation failing stops this comparison.

Each fixture resets SplitMix64 to `0xffc7451a8e63019b`. Generate the original columns in order, then the challenge point. Fixtures have 8, 12, 16 or 18 variables. The check runs all four methods on each fixture, compares each polynomial with full CPU convolution, and checks each original opening against an independent dot product with equality weights. For both GPU methods and the CPU restart, it also compares every first-fold output with extension-field arithmetic. A recording repeats this validation before measuring each case.

| Method | First binding and continuation |
| --- | --- |
| `cpu` | Bind on the original prepared CPU prover and reuse its working tables. |
| `restart` | Apply the same CPU extension folds externally, then construct a prover over the restricted tables. |
| `metal32` | Pack the inputs, dispatch the 32-bit kernel, read back and decode the restricted tables, then restart. |
| `metal64` | Use the same restart path with the 64-bit kernel. |

Every proof starts with `Prover::prepare_direct` and `Direct::Simd`. The first accepted polynomial determines the running claim after the first challenge. Re-entry uses that claim with the same circuit on one fewer variable. The verifier retains the original statement, input order and complete point throughout. Compare the GPU arms against `cpu` for the whole-proof effect and against `restart` for the cost of the device path under the same re-entry schedule.

### Hybrid measurements

Timed blocks include preparation and sum checking, prover and verifier setup, full messages, challenges, folds, ordered opening comparison, terminal checks and teardown. Each GPU proof also includes Rust packing and decoding, the Swift call, two fresh shared Metal buffers, both host copies, command encoding, dispatch and synchronous completion. Only the device, queue and pipelines persist across GPU calls. Fixture creation, the independent openings, validation and calibration are outside the samples. The manifest reports device and queue setup and each pipeline build separately. These times exclude shader file I/O. Pipeline builds include source compilation, function lookup and pipeline creation.

For each fixture and method, double the iteration count from one until a calibration block reaches 2 ms. Use that count for all 20 recorded blocks of that method on the fixture. The calibration threshold is not a filter on recorded durations. In each of ten repetitions run the four methods in the listed order and in reverse order. Odd repetitions start forward and even repetitions start in reverse. Positions within each order are 1 through 4.

The two files in `target/bench-runs/sc31` are `metadata.json` and `raw.tsv`. The manifest identifies the clean revision, source and binary hashes, commands, build settings, hardware, runtime setup and raw checksum. The TSV contains all 640 blocks. Divide each block's nanoseconds by its own iteration count before comparing methods within the same fixture, order and repetition. Each iteration covers a complete proof. No measurements are excluded.

### Hybrid storage and safety

Let `N = 2^n`, let `k` be the column count and set `S = 8kN` bytes. Each original table set or decoded first-fold set occupies `S`. The ordinary prover retains the originals and one first-fold set, for `2S` bytes. A restart can retain the restricted inputs and another half-size fold alongside the originals, for `2.5S`. At GPU dispatch the original tables, two Rust word arrays and two shared Metal buffers have a combined payload of `5S`. At 18 variables this is 20 MiB for the product and 30 MiB for the cubic. Each host copy moves `S` bytes. The kernel reads `S` and writes `S`. These logical payloads exclude spare capacity, descriptors, allocator and driver storage, pipeline state and small protocol buffers. The untimed equality table uses another `16N` bytes during fixture construction.

The C ABI is private to the benchmark. Rust passes a terminated shader path to initialization. For the fold it supplies two disjoint, aligned arrays of `kN` initialized unsigned 64-bit words. Inputs contain contiguous even-length columns, and outputs have two words per adjacent input pair in constant-coordinate-first order. No Rust field object crosses the ABI. Swift copies the input before dispatch and writes the caller's output only after successful completion. It retains neither pointer. The synchronous bridge uses one autorelease pool per call. Any nonzero status aborts the comparison. The raw pointer contract, Swift runtime and device implementation remain trusted.

The separate `--check` invocation also exercises three one-variable cubics with zero, one and a non-Boolean challenge. These cover the short device grid and a zero-variable continuation. The printed fixture count refers to the eight scaling fixtures. Each measurement keeps the unvalidated stdout and stderr in a unique ignored attempt directory before validating the published record.
