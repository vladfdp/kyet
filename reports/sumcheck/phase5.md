# Phase 5 · Circuit compilation

This is branch-only evidence. Exclude the entire report directory before landing. [Index](README.md) · [Tracker](experiments.md) · [Decisions](decisions.md)

## Coverage

SC49 establishes controls for ten families. SC50 covers structural sharing (bit 0), commutative operand order (1), common factors (2), characteristic-two identities (3) and cost filtering (4). SC51 introduces coefficient demand (5). SC52 introduces affine column materialization (6). SC53 and SC54 cross all seven switches, count compilation separately and distinguish per-proof compilation from reuse. SC55 separates the two cost controls and crosses eight independent switches. SC56 checks selected configurations on new inputs. A switch may have no effect on a given graph. Preserve those cells as controls. Inspect held-out inputs before recommending a configuration.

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

At SC53 and SC54, alongside each 128-mask full suite, compile the two branch-only probes at the exact same implementation SHA. Run under the shared build lock outside timing. The counting allocator checks every message, tensor openings and live-byte balance. A successful resize replaces the previous request and counts as one request. These are peak incremental bytes requested from the allocator. They exclude preexisting fixtures, allocator metadata, physical relocation overlap, stacks and process overhead. Peak across a one-shot proof is max(plan build peak, retained plan + additional proof peak). Hot resident peak uses the second quantity. The proof-only column excludes the retained plan. The fixture baseline includes the reference, so do not equate it with the original input payload.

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

For `d=reports/sumcheck/runs/circuits/sc53-full`, `sc53-repeat` or `sc54-fast` in the same parent directory, verify the analysis and selected heap rows with

```sh
python3 -B reports/sumcheck/coverage.py "${d##*/}" --suite full
python3 -B reports/sumcheck/analysis5.py "$d/times.tsv" --out "$d" --audit
python3 -B reports/sumcheck/impact.py "$d/memory5.tsv" "$d/stats5.tsv" --masks 0 127 --winners "$d/winners.tsv" | cmp - "$d/impact.tsv"
```

## Independent policy matrix

SC55 reruns every switch combination with separate decisions for regrouping and affine cuts. Define logical bits 0–7 in the order sharing, commutation, factoring, simplification, regrouping cost, coefficient demand, materialization and affine cost. The recorded decimal mask encodes bit 7 as the XOR of the two cost decisions so that IDs 0–127 preserve the original behavior. The analysis converts to logical bits before attributing effects. The timing schedule includes all equivalent settings. The tracker lists each encoded mask with its logical options. The proof-only ratio remains the matched ordinary control divided by the candidate, within one recorded run.

The full suite has 20 fixtures × (1 ordinary + 256 cold + 256 hot + 256 compile). This gives 15,380 timing cells and 215,320 raw blocks. For each policy and fixture there are eight single-bit comparisons of 128 matched pairs and 28 two-bit interactions over 64 backgrounds each. The two policy filters can both change work in 24 backgrounds. The separate four-way policy analysis compares the best of the shared settings with the best of the mixed settings per background. Treat this as a descriptive comparison over four options. Pair effects instead use every setting.

Use the same [locked recording protocol](#reproduction) and [two Rust probe commands](#heap-and-work-counts) through the end of the Rust probe loop, at the SC55 implementation SHA. The two probes now run all 256 masks. Use these commands for the exported analysis.

```sh
p=reports/sumcheck
d=$p/runs/circuits/sc55-policies
python3 -B $p/coverage.py sc55-policies --suite policies
python3 -B $p/analysis5.py $d/times.tsv --out $d --independent --audit
python3 -B $p/policies.py $d/times.tsv --audit $d/policies.tsv
python3 -B $p/impact256.py $d/memory5.tsv $d/stats5.tsv --winners $d/winners.tsv --extremes | cmp - $d/impact.tsv
```

Run the additional sensitivity checks at the report-bearing tip. They use exported medians and leave the selections unchanged. Compare A and B winners separately, check how many masks are within 1.05× of the best mean, and inspect variation between equivalent policies in the same traversal.

```sh
d=reports/sumcheck/runs/circuits/sc55-policies
python3 -B reports/sumcheck/robust5.py "$d/times.tsv" --winners "$d/winners.tsv" --out "$d/robust" --audit
```

## Larger holdout

Keep the winners of the independent policy matrix fixed. A shape gets one cold and one reusable strategy, selected before changing seed and cube size. Do not select again at the larger sizes. Recompile for each variable count because the cost test and the 64 MiB limit can change the number of materialized columns. At most 1,024 full columns fit at n=12 and 64 at n=16. When ordinary preparation wins training, record ordinary as the selected strategy and time a mask-zero control separately. Use width 128 at 12 variables and width 32 at 16 variables. The new seed is `0x7a216435ccc1e98b`. Each size uses the same seeded tables and point across all families. This changes cube size, entries and challenge point together. In both orders the cold mode sits between ordinary and reusable. The order reversal balances which endpoint comes first. The test does not estimate performance on a new family, another CPU or another field.

Run the recorder at the SC56 implementation SHA as described in [reproduction](#reproduction), with suite `holdout`. Use the Rust heap probe command with `probe=memory5` and run the resulting `target/phase5/memory5 --holdout` for fresh requested-byte observations. Seed, graph order and chosen masks come from checked source in the probe, while the timing archive also records the seed. Compare observed masks and fixture sizes with the published selections.

```sh
p=reports/sumcheck
d=$p/runs/circuits/sc56-holdout
w=$p/runs/circuits/sc55-policies/winners.tsv
python3 -B $p/coverage.py sc56-holdout --suite holdout
python3 -B $p/holdout5.py $w $d/times.tsv --out $d --audit
python3 -B $p/heap_holdout.py $d/memory5.tsv --winners $w | cmp - $d/impact.tsv
```
