# Metal Criterion benchmarks

Use native Apple Silicon macOS with a working Metal device. Run from the workspace root with stable Rust and Python 3.10 or later. Run the listing and dry run before collecting measurements. Both check every output against the CPU implementation and fail on device errors.

```sh
cargo bench --locked --workspace --bench metal -- --list
cargo bench --locked --workspace --bench metal -- --test
python3 benches/record.py --run metal-warm --bench metal
python3 benches/report.py --run metal-warm
```

Omit `--bench` to record the CPU targets alone without opening a Metal device. Repeat `--bench` to select multiple targets. Follow the [comparison guide](README.md#stable-comparisons-across-revisions) when changing revisions. In particular, keep the benchmark sources, manifests, flags, target selection and sampling settings fixed.

Two consecutive tables of 65,536 `Binary64` elements each come from SplitMix64 seeded with 42. The next 32 words give 16 `Quadratic128` coordinates, constant word first. The fold uses the first coordinate and the evaluation uses the full shared point. With default Apple AArch64 `aes` and `neon` features the CPU uses PMULL. Check `rustc --print cfg` and any build flag overrides before labeling a result.

| Case suffix | Inputs and timed work | Output |
| --- | --- | --- |
| `cpu` | Borrowed Rust tables, including output and scratch allocations | Rust tables or scalars |
| `end_to_end` | Pack both Rust tables on each call, dispatch, wait and materialize results | Rust tables or scalars |
| `resident` | Reuse a packed input, dispatch and wait | Resident folded batch or Rust scalars |

Criterion includes result destruction. The context stays warm throughout. These are elapsed times, including synchronous host work. Device initialization, initial shader compilation, fixture generation and correctness checks occur before timing. Use the end-to-end case to compare against the CPU when callers need ordinary Rust tables.

`metal/fold/b2-n16` reports throughput per output element (65,536 per pair of tables), and `metal/evaluate/b2-n16` per input element (131,072). The fixture alone occupies 1 MiB. A packed input and a folded batch occupy 1 MiB each, as does a separately materialized fold. Evaluation returns two 16-byte values. Account for retained context scratch separately when estimating peak storage.

## Device interval and schedule matrix

The release example runs all variants on the same fixtures, including kernel tuning, short chains, CPU completion, memory layouts and the two fusion regions. Run on an idle Apple Silicon Mac. Start each recording in a fresh process. To compare revisions, also hold the example sources fixed. Use a separate output directory for each revision.

```sh
cargo build --locked --release -p kyet-metal --example matrix
target/release/examples/matrix --test
target/release/examples/matrix > forward.tsv
target/release/examples/matrix --reverse > reverse.tsv
python3 benches/metal_summary.py forward.tsv reverse.tsv > summary.tsv
```

The test mode checks a representative subset without reporting times. Regular mode records process setup once, then one warm-up (sample 0) and five single calls per case. The reverse pass swaps CPU and GPU order and reverses the shape and candidate sweeps. The summary pools both directions, excludes warm-up and filters wall times outside the outer Tukey fences. A zero GPU interval means unavailable or CPU-only. Device intervals cover the submitted command, including all its GPU passes. They exclude host setup and completion work. The initial compilation may benefit from system caches. Result checks and destruction of returned Rust vectors occur outside each timed interval.

Each shape starts a fresh SplitMix64 sequence at seed 42. The first point coordinate is the fold challenge. Products and maps have their own seed-42 streams. Fresh folds retire cached buffers and build their challenge maps. Rebuild holds buffers warm and prepares a fresh map. Reuse retains buffers and the prepared map. All three include ordinary Rust inputs and output. Resident trials omit those conversions. The owned fold uses the in-place Karatsuba shader. A dependency-chain sample feeds both coordinates into the next pair. The CPU finish gathers residual tables in order. Separate controls isolate packing and readback.

The peak column models live table and map payloads inside the operation, including the Rust input fixture. Equality includes its input point. Add 16 bytes per coordinate for a shared evaluation point. Also budget for test oracles, allocator overhead, pipeline and command storage, and OS activity. The example caps S at 128 MiB so even five simultaneous payloads stay within 640 MiB before these extras. Larger shapes are reported as exclusions on standard error. The cap is a benchmark budget, independent of the library's per-buffer device check.

Use only public inputs for the indexed window, digit-selected shuffle and public conversion cases. A public challenge alone does not make the input public. Private scratch describes GPU-only storage. Fixed-access scans make no constant-time guarantee.

The matrix and crossover controls keep the specified ordered evaluation schedules and `convert_fresh` baseline. Use `--confirm` in the alternatives example to measure the selected specialized paths.

## Crossover checks

Pass `--follow-up` to the release example to focus on single-pair latency, conversion size, resident evaluation and packing. Combine it with `--reverse` to alternate order or `--test` for correctness. Summarize only files with the same case set and revision. The latency CPU control repeats a chain 256 times per sample for timer resolution. Divide that wall time by 256 to compare with a single GPU chain. The shuffle requires 32 active lanes on the M1 even with one useful pair. The two packing controls use warm buffers and include one extra clearing pass only in the callback path. Both verify the packed data outside the timer.

## Evaluation cost diagnostic

Run `cargo run --locked --release -p kyet-metal --example evaluation_cost` on an idle Apple Silicon Mac. Add `-- --test` for correctness or `-- --reverse` for the opposite order. The example uses the two-table Criterion fixture and calls `trial` with the original ordered schedule. Criterion calls `evaluate_ext`, which uses the nine-variable split on this shape with a compatible 32-lane pipeline. The diagnostic checks every answer, the pool's post-call size and a tiny one-pair dispatch with its own CPU result.

The diagnostic rotates eight cases across sixteen blocks. Each case starts with an empty buffer pool and runs twenty calls. Separate the first five calls in each block from the fifteen steady-state observations. Resident and one-pair cases pack before timing. The other GPU cases include packing and dropping, consuming or recycling the input. All cases exclude correctness checks and scalar output destruction. The GPU clock covers the submitted command. Evaluation includes encoding, waiting and scratch management. Never add device time to the elapsed time. The zeroed callback also differs from typed packing in validation and code generation. The comparison measures the combined effect of those differences.

## Alternative algorithms

Build with `cargo build --locked --release -p kyet-metal --example alternatives`. Run `target/release/examples/alternatives --test` first. Use the same binary without flags and with `--reverse` in alternating processes, and summarize the resulting TSVs with `benches/metal_summary.py`. Each path gets one preliminary call, one recorded warm-up at index zero and nine measured calls. All returned elements are checked after each call. The device interval covers only submitted GPU work. The product-round row adds two command intervals, with the CPU receiving the message before the challenge is used.

The dense comparison runs the original PMULL evaluator, an equivalent split CPU dot product, the preserved and consuming schedules, factorized equality weights and direct SIMD folds. Dense resident rows reuse the indicated input. Preparing weights and packing input are separate costs. Other GPU rows start from the input format named in their group. `drop` includes the packed batch destructor, `release` returns the packed buffer to the pool. Boolean inputs are native packed or bit-sliced words except for `dense` and `pack-call`, which start from the same dense zero/one entries. The original `packed`, `packed-fresh` and `pack-call` rows use the explicit 32-lane `evaluate_packed_wide` path at every size. Use `--confirm` or `--steady` for the automatic packed schedule. Conversion rows are fixed scans with a cached map. `fresh` there allocates the two shared buffers on every call. FFT fresh rows rebuild the plan. Setup-only rows time plan creation or upload and destruction. Peak bytes count logical payloads and shared copies, excluding benchmark validation fixtures, small dispatch parameters, threadgroup-local storage and allocator metadata.

Add `--tune` to the alternatives example to measure three dot-product schedules, eighteen fixed-map scans and eight packed Boolean variants. Keep these records separate from the default case set. Dense dot rows rebuild the factors and include packing except for the resident baseline. The mapping rows share a cached 2 KiB map. Packed rows start with native words and prepared factors on both CPU and GPU. Any transposed weight buffer is rebuilt inside the sample.

The `--confirm` mode uses seed 309 and checks the selected defaults against the prior schedules. Dense calls include named drop, release and resident lifetimes. The `tables` row uses `evaluate_tables` with automatic return of the staging buffer. For the packed tests both sides receive the same bit words. The prepared group reuses one point. The fresh group builds both factors inside every call, using ordinary host memory for the CPU paths. The panel control shares a weight across four consecutive rows. The fixed-map group holds preparation constant and measures ordinary Rust input and output.

Use `--rounds` for the first product message with one, four or eight SIMD groups per workgroup. These are resident calls. Packing and the subsequent challenge fold are outside the timer. Every treatment receives one extra check before the usual warm-up so the GPU rows can measure the retained partial buffer.

For a local comparison on the original seed 42, run the alternatives example with `--interleave`. The two dense tables have 16 variables. Seven treatments rotate through every position in forward and reverse order across 14 blocks. Each treatment has one preflight, one logged warm-up and eight measured calls per block. Six separate Metal contexts keep the input lifetimes and pools independent. Peak payloads refer to one active call. Independent contexts retain their caches throughout the experiment.

For sustained packed evaluation, use `--steady`. Seed 309 matches the short confirmation runs. Allow at least 200 ms of accumulated warm-up per treatment before 15 measured calls. Sample zero is the first warm-up after preflight. The log shows the warm-up count and duration. Fresh CPU rows include single-thread scans, four-row panels and four scoped workers with separate factors. The last row includes thread creation, four subresults, joining and concatenation. Its payload bound excludes thread stacks. Prepared calls share weights.

Use `--blocked` for sustained packed evaluation of 128 tables with 20 variables on the same seed. The two-lane default and parity control run alongside five row-sharing variants and matched CPU paths. Each treatment has the warm-up and sampling rules of `--steady`. Repeat with `--rotation=0` through `--rotation=10`, each with and without `--reverse`. Across those 22 orders, every treatment occupies each position twice and every distinct ordered pair occurs adjacently twice. Preparation is outside the timer except for `fresh-` cases. Parity variants rebuild the bit transpose inside the timer.

Use `--resident` with `--rotation=0` through `--rotation=7` to compare four known points on the same 128 packed Boolean tables. Seed 309 generates the words before the points. Eight balanced orders keep each treatment in each position once and every distinct ordered pair adjacent once. The sampling rules match `--steady`. CPU controls use panels or four workers with one point per worker. The GPU uses two lanes per row throughout. The copy-once arm returns the input to the four-buffer pool and evicts one partial buffer. Separate commands use one partial at a time. One-command arms hold all four. Resident timings exclude initial packing. Only the two prepared arms exclude factor preparation.
