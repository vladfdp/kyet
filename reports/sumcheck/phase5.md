# Phase 5 · Circuit compilation

This is branch-only evidence. Exclude the entire report directory before landing. [Index](README.md) · [Tracker](experiments.md) · [Decisions](decisions.md)

## Coverage

SC49 establishes controls for ten families. SC50 covers structural sharing (bit 0), commutative operand order (1), common factors (2), characteristic-two identities (3) and cost filtering (4). SC51 introduces coefficient demand (5). SC52 introduces affine column materialization (6). The joint experiment crosses all seven switches, counts compilation separately and distinguishes per-proof compilation from reuse. A switch may have no effect on a given graph. Preserve those cells as controls. Inspect held-out inputs before recommending a configuration.

Widths 32 and 128 use 9 and 7 variables respectively to keep suffix work manageable while varying graph size. They are separate strata. Compare only within a stratum, build, seed and traversal. Each `times.tsv` is the explicit cell ledger. IDs encode family, width, n, gates, live gates, structural degree, maximum edge depth, maximum reads and mode. Numeric suffixes are decimal masks. Ratios divide ordinary time by candidate time. Values below one indicate a loss. Compile-only times have no proof ratio.

## Measurement protocol

Apple M1, macOS arm64, rustc 1.92.0, locked Cargo bench profile, default features and no custom build flags. See each run.json for versions, environment, manifest and benchmark hashes, seed, case order and executable hash. Eight interleaved triples of Binary64, Quadratic128 and F2 inputs (200N bytes total, N = 2ⁿ). The seed drives the workspace generator, including all extension challenges. Setup outside the proof includes public circuit construction, input generation, reference transcript, deterministic point and independent tensor weights. The proof includes sum, conversions, allocations, prover, all full messages, folds, original openings, verifier on the original circuit, validation against independent openings and teardown. Every mode first checks the entire coefficient trace. The verifier checks the claim and terminal relation inside timing. No transcript hashing, RNG, commitment scheme or transport.

One warm-up follows the transcript check. Each traversal has seven contiguous blocks of whole invocations per cell, at least 1 ms per block. Raw rows preserve repetitions and elapsed ns. Use the unfiltered median of ns/repetition separately in forward A and reverse B order. Nothing is trimmed. These are local short-run comparisons. Thermal drift, code layout and measurement noise can change small differences. The order reversal is a sensitivity check, not a confidence interval. Do not compare timings across harness revisions.

## Reproduction

Use a clean checkout of the **implementation SHA** named in the numbered report, a fresh run ID in place of NAME, and the indicated SUITE. Hold the shared machine lock exclusively through both traversals. Production runs used this lock with CARGO_NET_OFFLINE=true. The recorder expects the wrapper to own the lock. Other builds and tests take a shared lock.

```sh
export CARGO_NET_OFFLINE=true
python3 -B - NAME SUITE <<'PY'
import fcntl, os, subprocess, sys
with open(f'/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock','a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    subprocess.run(['python3', '-B', 'reports/sumcheck/phase5.py', 'measure',
                    sys.argv[1], '--suite', sys.argv[2]], check=True)
PY
python3 -B reports/sumcheck/phase5.py export NAME --raw
```

At the report-bearing tip run `python3 -B reports/sumcheck/phase5.py audit NAME` with the archived name. Append `--raw` only with the original ignored local recording. This verifies both traversals and re-renders the complete comparison from the raw counts.

## Full factorial analysis

The full suite has an ordinary control plus every combination of seven switches in three modes on each of the 20 fixtures. Cold rebuilds and drops the plan per proof, hot reuses the plan and compile times only building and dropping it. All three execute a complete untimed preflight. Compilation uses the public circuit and variable count. Even hot proof timing includes rebuilding any witness-dependent affine columns, the initial sum and full verification. Repetitions reuse the same fixture.

For each family and timing policy, rank ordinary and 128 masks by geometric mean of the four ordinary/candidate speedups, weighting each width and traversal equally. Exact fractions here refer to exported six-decimal medians. Ties prefer ordinary, then fewer switches, then lower mask. Winners are descriptive selections on this sample. A reuse threshold is the smallest positive integer k for which compile + k × hot < k × ordinary. It assumes a stationary cost and one eventual plan disposal. No threshold exists when hot is slower or tied. It does not time a batch.

Each switch effect pairs the 64 masks with that bit off against the same masks with it on, per family, width and proof policy. Count a win when both orders reach 1.05× and a loss when both are at or below 1/1.05. Opposite directions are split. For every pair of switches compare 32 matched backgrounds with the ratio (t₁₀ t₀₁)/(t₀₀ t₁₁). Above one means the combined speedup exceeds the product of the isolated speedups. It can still be slower than ordinary. Rank by the weaker departure from one when both geometric means agree in direction. In the first seven-bit matrix the cost switch controls both regrouping and affine selection. See the separate policy trial for mixed choices.

## Heap and work counts

Alongside each full suite, compile the two branch-only probes at the exact same implementation SHA. Run under the shared build lock outside timing. The counting allocator checks every message, tensor openings and live-byte balance. A successful resize replaces the previous request and counts as one request. These are peak incremental bytes requested from the allocator. They exclude preexisting fixtures, allocator metadata, physical relocation overlap, stacks and process overhead. Peak across a one-shot proof is max(plan build peak, retained plan + additional proof peak). Hot resident peak uses the second quantity. The proof-only column excludes the retained plan. The fixture baseline includes the reference, so do not equate it with the original input payload.

The static probe counts products per evaluated suffix, one per specialized square, and Q slots in coefficient scratch. Exclude input pair caches, the output accumulator, column creation, binding, opening recovery, verifier and plan metadata. Static counts alone cannot predict timing.

```sh
mkdir -p target/phase5
set -eu
cargo build --locked --release -p kyet-sumcheck -p kyet-field -p kyet-polynomial
for probe in stats5 memory5; do
  rustc --edition=2024 -D warnings -O reports/sumcheck/$probe.rs -L dependency=target/release/deps --extern kyet_sumcheck=target/release/libkyet_sumcheck.rlib --extern kyet_field=target/release/libkyet_field.rlib --extern kyet_polynomial=target/release/libkyet_polynomial.rlib -o target/phase5/$probe
  target/phase5/$probe >target/phase5/$probe.tsv
done
python3 -B reports/sumcheck/impact.py target/phase5/memory5.tsv target/phase5/stats5.tsv --masks 0 127 >target/phase5/impact.tsv
wc -l target/phase5/*tsv
```

With the archived run in `d=reports/sumcheck/runs/circuits/sc53-full` or the corresponding later directory, verify the analysis and selected heap rows with

```sh
python3 -B reports/sumcheck/coverage.py "${d##*/}" --suite full
python3 -B reports/sumcheck/analysis5.py "$d/times.tsv" --out "$d" --audit
python3 -B reports/sumcheck/impact.py "$d/memory5.tsv" "$d/stats5.tsv" --masks 0 127 --winners "$d/winners.tsv" | cmp - "$d/impact.tsv"
```
