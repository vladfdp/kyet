# 004 · Measurement protocol and product results

[Individual cases](008-cases.md) · [Fold benchmarks](005-fold.md) · [Evaluation](006-evaluation.md) · [Maps](007-maps.md)

Both the CPU and GPU paths were measured at [f388ba02a54095d8d9f9c54ac50939a62b755096](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096) with a clean worktree. The matrix and Criterion are separate experiments. No comparison divides timings from two harnesses or unpaired revisions.

## Environment and protocol

Apple M1, seven GPU cores, 8 GiB, macOS 26.6.2 (25G83), Cargo and Rust 1.92.0, default release and bench profiles, no build overrides. The aarch64-apple-darwin target reported aes and neon, selecting PMULL. The [metadata](runs/metadata.json) includes tool versions, source digests and UTC boundaries. No CPU reference source changed relative to ae42fa2. Historical timings and portable builds use different settings and are excluded from ratios.

The exclusive cross-branch flock covered each matrix process and the Criterion recorder, including its case verification. Builds and development GPU tests used the corresponding shared lock. Absolute GPU timestamps come from [Apple command buffer timing](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime) after the wait. The elapsed clock includes submission and synchronization. The interval is for the command as a whole and can include GPU scheduling gaps. Device counters, spills, register occupancy and shader disassembly were unavailable with Command Line Tools alone. All ten mixed pipelines reported SIMD width 32 and 1,024 maximum threads per group.

The two [forward](runs/m1-forward.tsv) and [reverse](runs/m1-reverse.tsv) runs contain one untimed-for-summary warm-up per non-setup case and five single calls per case in each direction. Sample zero is preserved. The shapes, main candidate sweeps and CPU/GPU order for folds and evaluations reversed. Some local controls, including transfers and the two mixed chain depths, stayed in the same order. Validation compares every output after timing. Resident readback is outside its timer. CPU input generation uses SplitMix64 seed 42. Inputs are contiguous in table order, with consecutive point coordinates sampled after each batch.

The [summary](runs/summary.tsv) records unfiltered ranges and medians, retained counts, pooled filtered wall medians and available GPU medians. Wall filtering uses inclusive quartiles with outer fences at three interquartile ranges. Zero gpu_ns denotes an unavailable or inapplicable interval. Size columns count payloads, excluding benchmark oracles, driver metadata, allocator rounding and command descriptors. Add 16n bytes to evaluation for the point. Hardware throughput columns count logical input and output traffic, not observed DRAM transfers. Times near parity are uncertain on this shared machine.

The pre-run 16 KiB VM page counts were 9,798 free and 88,352 file-backed, about 1.50 GiB together, an optimistic estimate of reclaimable space. The next grid size after 128 MiB input needs 2.5 GiB at five live copies. A one-size cap avoids changing which variants fit within a comparison. No swap-outs were observed between snapshots. System swap-ins did increase, so the results do not imply an otherwise idle OS. [Shape exclusions](008-cases.md) include all six omitted configurations. There are no tiled timings.

## Reproduction

Use an exclusive lock on the shared machine. Keep this wrapper active across the measurements and commit each code change before timing.

```sh
cargo build --locked --release -p kyet-metal --example matrix
cargo bench --locked --workspace --bench metal -- --list
cargo bench --locked --workspace --bench metal -- --test
target/release/examples/matrix --test
python3 - <<'PY'
import fcntl, os, subprocess
with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock","a") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    for name,args in [("forward",[]), ("reverse",["--reverse"])]:
        with open(f"target/m1-{name}.tsv","x") as out:
            subprocess.run(["target/release/examples/matrix",*args],stdout=out,check=True)
    subprocess.run("python3 benches/record.py --run m1-criterion --bench metal --warm-up-time 0.2 --measurement-time 0.6 --sample-size 30 --nresamples 10000".split(),check=True)
PY
python3 benches/metal_summary.py target/m1-forward.tsv target/m1-reverse.tsv
python3 benches/report.py --run m1-criterion
```

## Context and pipelines

Values are microseconds in fresh processes. System compiler cache state was uncontrolled. The context includes device discovery, queue and source compilation. The probe includes its pipeline, allocation, dispatch, wait and check. Other rows build the indicated pipeline on first use.

| Setup | Forward µs | Reverse µs |
| --- | ---: | ---: |
| context | 44667.208 | 45734.709 |
| kara | 217.916 | 34.875 |
| probe | 3029.500 | 2805.834 |
| ref32 | 237.167 | 54.834 |
| ref64 | 80.958 | 32.500 |
| scan | 1033.084 | 24.041 |
| shuffle | 422.917 | 27.167 |
| win1 | 29.750 | 28.375 |
| win16 | 27.250 | 27.583 |
| win2 | 32.750 | 29.167 |
| win4 | 310.000 | 24.125 |
| win8 | 60.208 | 24.125 |

## Independent and dependent arithmetic

Independent calls use 65,536 pairs. Chains use one column and 4,096 serial products. All results return in native Rust fields. CPU includes output allocation. GPU additionally packs inputs, uses warm shared buffers, submits once, waits and decodes the result. Single-lane chains underutilize the device. Their per-product intervals include loop, loads and dispatch. All speedups divide matched CPU wall time by GPU path wall time.

| Field | Work | Variant | CPU µs | Wall µs | Speedup | GPU µs | GPU ns/product |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| base | independent | ref32 | 26.875 | 545.417 | 0.0493× | 303.438 | 4.630 |
| base | independent | ref64 | 26.875 | 477.812 | 0.0562× | 246.125 | 3.756 |
| base | independent | kara | 26.875 | 321.625 | 0.0836× | 90.813 | 1.386 |
| base | chain | ref32 | 29.459 | 12553.916 | 0.0023× | 12212.000 | 2981.445 |
| base | chain | ref64 | 29.459 | 12847.416 | 0.0023× | 12605.854 | 3077.601 |
| base | chain | kara | 29.459 | 2675.333 | 0.0110× | 2432.646 | 593.908 |
| extension | independent | ref32 | 181.604 | 639.458 | 0.2840× | 255.375 | 3.897 |
| extension | independent | ref64 | 181.604 | 647.667 | 0.2804× | 336.041 | 5.128 |
| extension | independent | kara | 181.604 | 450.854 | 0.4028× | 129.980 | 1.983 |
| extension | chain | ref32 | 63.750 | 34864.625 | 0.0018× | 34540.166 | 8432.658 |
| extension | chain | ref64 | 63.750 | 37756.958 | 0.0017× | 37298.688 | 9106.125 |
| extension | chain | kara | 63.750 | 6353.583 | 0.0100× | 6011.500 | 1467.651 |

## Criterion control

The [six-case snapshot](runs/m1-criterion.json) retains all 30 flat samples per case and the [report](runs/criterion.tsv) records the filter. Criterion uses two 16-variable tables and 0.2 s warm-up, 0.6 s measurement target and 10,000 resamples. It batches invocations and times destruction. The default borrowed fold here uses the paired-uint reference. Evaluation uses the fixed-access Karatsuba schedule. Both include output allocation. Resident omits packing and, for the fold, Rust materialization.

| Operation | CPU µs | End to end µs | CPU / end to end | Resident µs | CPU / resident |
| --- | ---: | ---: | ---: | ---: | ---: |
| fold | 50.214 | 1417.599 | 0.035× | 1126.692 | 0.045× |
| evaluate | 208.297 | 1404.103 | 0.148× | 1153.880 | 0.181× |

The CPU fold median was 50.214 µs here versus 154.792 µs in the single-call matrix. Cache state, CPU scheduling and batching may matter. The two sets of samples are deliberately separate. Even the faster CPU workload makes a GPU advantage harder to establish. Use repeated trials before treating isolated wins as a dispatch policy.
