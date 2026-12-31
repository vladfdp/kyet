# Sumcheck phases 1 and 2

Historical assessment at `756d79c`. The [expanded synthesis](final.md) covers the later scope and current recommendations.

**Branch-only evidence for [draft PR #4](https://github.com/vladfdp/kyet/pull/4). Exclude the entire `reports/sumcheck/` directory before landing.** The branch retains it for review. The [crate guide](../../crates/sumcheck/README.md) and [benchmark guide](../../benches/README.md#interactive-sumcheck) stand alone.

## Recommendation

Start with `Prover::new`. If the correct Boolean sum is already available, pass it to `Prover::with_claim`. The latter saves work on direct product roots. Avoid an extra pass just to obtain a hint. Both produce the same normalized full messages, fold the low bit first and switch once to uniform Quadratic128 storage. `Prover::reference` keeps the portable convolution algorithm. `Prover::with_options` exposes isolated choices. The verifier still needs independent or authenticated evaluations of the original inputs at the returned point.

The [complete constructor comparison](011-sc10b.md) covers 18 shapes and 55 graph-size pairs. On an Apple M1, the unhinted default improved 53 of 55 end-to-end cases in **both** orders. The median of the individual ratios was **1.206× forward and 1.209× reverse**. All losses were degree zero. The same 53 improved in both orders with a hint. The other cases are controls with a constant output. No universal speedup is implied.

### Representative end-to-end times

These are filtered medians in µs for `Prover::reference` and `Prover::new` on the same clean build `1f38729bed74cd2bc75d1e1f05b1724d5e09d97c`. Use `sc10b-ref` and `sc10b-default`, then their `b` repeats. Each ratio divides reference by default. Allocation, conversion, initial sum, proving, verifier work, terminal check and destruction are included. Challenge and witness generation, independent opening preparation, transport and commitments are outside timing.

| Workload | Fields and variables | Reference | Default | Speedup | Reverse reference | Reverse default | Reverse speedup |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Product | Two Binary64, 16 | 2584.979 | 1370.733 | 1.886× | 2576.479 | 1365.204 | 1.887× |
| Cubic | Three Binary64, 16 | 4804.032 | 2874.111 | 1.671× | 4926.844 | 2876.653 | 1.713× |
| Shared square | Three Binary64, 16 | 6902.083 | 5661.792 | 1.219× | 6896.896 | 5482.073 | 1.258× |
| Cubic | F2, Binary64, Quadratic128, 16 | 4841.354 | 3139.218 | 1.542× | 4851.073 | 3135.750 | 1.547× |
| Held-out cubic | Three Quadratic128, 16 | 4945.927 | 4005.062 | 1.235× | 4937.594 | 3869.541 | 1.276× |
| Degree eight | Eight Binary64, 16 | 23760.459 | 19107.250 | 1.244× | 22588.417 | 18841.084 | 1.199× |
| Mixed ten | Eight F2, Binary64, Quadratic128, 18 | 52676.813 | 49937.625 | 1.055× | 53249.416 | 50025.958 | 1.064× |
| Constant | One unused Binary64, 8 | 4.786 | 5.062 | 0.945× | 4.855 | 4.851 | 1.001× |
| Constant | One unused Binary64, 16 | 941.196 | 961.191 | 0.979× | 983.976 | 959.482 | 1.026× |

With the initial sum computed and shared, the 16-variable product took 1.296 ms in both orders and the base cubic took 2.681 and 2.679 ms. The eight-variable constant slowed to 0.986× and 0.967×. With a pre-existing claim, thus omitting the initial scan, `with_claim` improved all 55 supplied cases in both orders. The harness changed after phase 1, so each comparison uses a fresh reference on the same build. The [phase 1 baseline](002-sc02.md) is a historical record and a reference implementation checkpoint.

## Coverage and decisions

| Group | Evidence and outcome |
| --- | --- |
| [SC01](001-reference.md) | Validate all IDs, output, topology, individual degree, resources, input counts and dimensions. Indexed products lower into the same reusable graph. Empty sums, empty products, repeated factors, cancellation, input-free constants, zero variables and terminal checks have explicit tests. |
| [SC02](002-sc02.md) | First-message timing includes state setup. Measure the claim scan, conversion, first bind, later rounds, terminal checks, supplied and total cost. At 16 variables factoring took 9.081 ms, sharing 11.430 ms and expansion 40.377 ms. The legacy one-round measurement has no comparable whole-proof ratio. |
| [SC03](003-sc03.md) | Scheduling, last-use reuse and backwards pruning preserve shared operands. Two kernel allocations become five. In the expanded case peak kernel payload drops from 1,600 to 1,160 bytes but scheduling slows both totals. Leave planning opt-in. |
| [SC04](004-sc04.md) | Use two products with the sum for a direct quadratic, three without it. Recover the linear term only after root aggregation. The first unhinted fallback changed in SC10B. |
| [SC05](005-sc05.md) | Prefer the seven-product cubic when possible. Six products plus three generator scalings and one interpolation per round also improved on convolution. The degree-eight interpolation experiment fell to 0.338× and 0.330×. |
| [SC06](006-sc06.md) | Double coefficient indices for equal operands in general evaluators. The direct square product wins with a sum. The internal shared-square case slowed to 0.943× at 12 variables on reversal. |
| [SC07](007-sc07.md) | Keep full messages. Padded compression saves 18 elements on the scale case versus fixed full width, or 288 bytes at 16 bytes each. Padding can exceed a normalized full message. No wire format or hiding is supplied. |
| [SC08](008-sc08.md) | Typed first-message gates improve 41 of 44 isolated totals, including all forward cases. Keep later storage uniform. Three reverse losses involved extension constants and rotated inputs. |
| [SC09](009-sc09.md) | Fusion removes 41,942,720 logical bytes of rereads at scale and preserves the 28 MiB table peak. It slowed 32 of 38 total comparisons. Retain the serial option and the cached-message order checks. |
| [SC10A](010-sc10a.md) | Test all combinations of five flags, six product choices and both hint states on 15 small fixtures. Reversing the cubic comparison exposed order sensitivity. Direct seven-product reconstruction won all 18 targeted repeat comparisons. |
| [SC10B](011-sc10b.md) | Use measured root and first-message selection. Guard nonlinear squares, unused gates and the degree-eight threshold. Rerun the portable reference against both constructors including two complementary-seed controls. |
| [SC09B](012-sc09b.md) and [SC09C](013-sc09c.md) | A review found unequal probe allocation. Repeat with matched 32 MiB buffers and reverse both engines and conditions. All 16 matched intervals favored separate calls. The probe measures timing sensitivity to intervening accesses. Hardware cache counters were unavailable with Command Line Tools alone. |

At 18 variables, borrowed columns occupy 8 MiB and the ten half-length folded columns retain 20 MiB until finish. This 28 MiB excludes metadata, spare capacity, scratch and verifier state. Dual validation uses up to 48 MiB of tables. The special pause experiment separately retains 32 MiB, reaching 60 MiB during the measured interval. These are derived payload estimates. No peak process memory or physical bus traffic was inferred.

## Acceptance and independent review

- [Public reference tests](../../crates/sumcheck/tests/reference.rs) and [independent oracle](../../crates/sumcheck/tests/oracle/mod.rs) use original vertices, explicit equality weights and hand-written expressions. Compare degree bounds and values at d+1 distinct field points, every remaining claim, the final point and all openings. The high-bit reduction vector checks both folds and the specified intermediate and final claims. The [Tower2 test](../../crates/sumcheck/src/round.rs) checks the zero sum with nonzero first polynomial X+X² and next polynomial X. Tests include a genuine cube and off-cube challenges.
- Rejected transitions leave pending messages and claims intact. Excess degree with matching endpoints, incorrect endpoint sums, constant shifts, false terminal values and malformed compressed widths exercise different checks. [Boundary tests](../../crates/sumcheck/tests/bounds.rs) include degree 1,024 and 2²⁰ coefficient slots. The highest-degree proof exercises explicit fallback. The [no_std client](../../crates/sumcheck/tests/defaults.rs) checks the public constructors on nine roots through degree 17. Separate unit tests exercise the selection limits through 1,024.
- [Differential tests](../../crates/sumcheck/tests/differential.rs) execute 5,760 short proofs, including 768 with no rounds. They compare 12,672 messages through each verifier format. [Product tests](../../crates/sumcheck/src/kernels/products.rs) exhaust the GF(4) affine pairs and triples and check 10,000 seeded examples per degree in GF(16). [Mixed tests](../../crates/sumcheck/tests/mixed.rs) exercise 768 two-round transcripts. These are algebra and implementation checks. They do not establish security of an application or a formal proof.
- Tables independently audited the full plan through `d7430b8702ef08c9a1ba6f0b790dacdbf1a6d386`. The audit covered all 13 implementation and evidence pairs, 160 tracker entries, acceptance tests, source hashes and measurements. Oracle independently replayed the raw evidence audit. Circuit checked the shipping diff and documentation. Review led to the nonlinear-square fallback guard, matched probe storage, explicit degree tests, tracker attribution fixes and clarifications about order-sensitive timings. The [decision log](decisions.md) records the evolution.
- The [ArkLib general specification at 3b2ff0c](https://github.com/Verified-zkEVM/ArkLib/blob/3b2ff0cc6938d7a8032afde7502b6080b5420eea/ArkLib/ProofSystem/Sumcheck/Spec/General.lean#L44-L76) informed suffix summation and advancing a claim at a challenge. This implementation checks full endpoints before sampling. The [CompPoly Binary64 definition at e28da34](https://github.com/Verified-zkEVM/CompPoly/blob/e28da34817c3775cfb935376acf5d416f555d64f/CompPoly/Fields/Binary/BF64/Basic.lean#L130-L146) documents the polynomial used by the shared vector with low reduction word `0x1b`. Neither project is a runtime dependency.

## Reproduce and inspect

The [index](README.md) identifies every measured commit. The [tracker](experiments.md) expands the variants. Inspect the complete history or just the shipping diff from a checkout with the full branch history.

```sh
git log --reverse --oneline ae42fa2..HEAD
git diff ae42fa2...HEAD -- . ':(exclude)reports/sumcheck/**'
python3 -B reports/sumcheck/audit.py --rev 756d79c
```

The audit uses Python 3.10+ and Git objects. On the measuring host add `--raw` to check every ignored Criterion sample and snapshot. Across 110 runs, 2,962 run/case rows contain 29,620 flat batches, 28,676 retained and 944 filtered. All raw data are preserved. The audit checks 373 standalone observations and 1,948 paired rows, including slower trials, plus harness, manifest and lockfile hashes. Compact JSON and TSV files are linked by the numbered reports.

### Checks run

On the Apple M1 host, formatting, checks, 103 workspace tests including doctests, strict Rustdoc, the interactive example, the standalone README example, 54 release sumcheck tests including doctests, strict sumcheck Clippy and five Python reporter tests passed. The full workspace list and dry run matched on all 669 IDs. The 505 sumcheck cases matched in all four modes below. The cross-target builds are compile checks only.

Use a shared advisory lock for sustained builds and an exclusive one for timings on this shared host. For example, from a clean workspace root define this helper once in the shell. Keep the lock file in place between runs.

```sh
kyet_locked_run() {
  python3 -c '
import fcntl, os, subprocess, sys
with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock", "a") as lock:
    mode = fcntl.LOCK_EX if sys.argv[1] == "time" else fcntl.LOCK_SH
    fcntl.flock(lock, mode)
    sys.exit(subprocess.call(sys.argv[2:]))
' "$@"
}
kyet_locked_run build cargo fmt --all -- --check
kyet_locked_run build cargo check --workspace
kyet_locked_run build cargo test --workspace
kyet_locked_run build env RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --workspace --no-deps
kyet_locked_run build cargo run --locked -p kyet-sumcheck --example interactive
kyet_locked_run build cargo test --locked -p kyet-sumcheck --release
kyet_locked_run build cargo clippy --locked -p kyet-sumcheck --all-targets --no-deps -- -D warnings
kyet_locked_run build cargo build --locked --workspace --lib --target wasm32-unknown-unknown --target x86_64-apple-darwin
python3 -B -m unittest discover -s benches -p 'test*.py'
for action in --list --test; do
  kyet_locked_run build cargo bench --locked --workspace --bench field --bench polynomial --bench sumcheck -- "$action"
done
for engine in reference default with_claim fused; do
  kyet_locked_run build env KYET_SUMCHECK="$engine" cargo bench --locked -p kyet-sumcheck --bench sumcheck -- --test
done
```

### Timings

Use a fresh, clean checkout at the implementation SHA in the relevant numbered report, with the same unchanged manifests, benchmark sources, lockfile, compiler and flags. Run that report's record commands in order under the exclusive lock, then its comparison commands. Run names are immutable. If the names are already present, use a new `--root` for all record and report commands. For example, on `1f38729bed74cd2bc75d1e1f05b1724d5e09d97c` this reproduces the unhinted forward comparison from SC10B under fresh names.

```sh
pattern='^sumcheck/([^/]+)/(total|supplied)/(8|12|16|18)$'
for engine in reference default; do
  kyet_locked_run time env KYET_SUMCHECK="$engine" python3 benches/record.py \
    --run "review-$engine" --filter "$pattern" --warm-up-time 0.02 \
    --measurement-time 0.06 --sample-size 10 --nresamples 1000
done
python3 benches/report.py --run review-default --against review-reference --filter "$pattern"
```

The host had 8 GiB RAM, macOS 26.6.2 arm64, Rust and Cargo 1.92.0, default optimized bench flags and no feature overrides. Inputs and points use SplitMix64 seed `0xffc7451a8e63019b` with its complement for the two SC10B controls. Compare per-case filtered medians only where settings and workloads match. Short samples support screening. Reversal and targeted repeats expose order effects without removing them. No GPU or other branch is required.

## Limits and landing

There are no open phase 1 or 2 implementation or timing blockers. The variable-time interactive core is non-hiding and needs an allocator. Enforce application memory budgets and the agreed statement outside the verifier. Challenges must follow message acceptance. The caller must check openings at the returned point. Transcript generation, commitments, authenticated openings, hiding, wire encoding and phase 3 remain outside scope. Structured equality, batching, packing, streaming, delayed widening, SIMD, threading and Metal remain deferred.

The final shipping documentation update is `da4437de52d098d0bdc99c67678b8e681d478edb`. Keep this PR in draft. At a future authorized landing, retain a permanent link to the last report-bearing commit before preparing a clean integration diff or a separate cleanup commit removing only `reports/sumcheck/`. Verify that the proposed diff against the target contains no report paths or dangling links, and reconcile workspace and recorder changes independently of other branches. Squashing alone keeps files present at the tip.
