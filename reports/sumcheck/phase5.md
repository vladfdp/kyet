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
