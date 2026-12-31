# Sumcheck implementation and measurements

**Draft PR #4 is for review. Keep this archive on the branch and exclude the entire `reports/sumcheck/` directory before landing.** A squash alone would include it.

[Chronology and measured revisions](README.md) · [Tracker](experiments.md) · [Decisions](decisions.md) · [Original phase 1 and 2 assessment](phases-1-2.md) · [Expansion](expansion.md) · [Crate guide](../../crates/sumcheck/README.md)

## Current guidance after the independent review

The [SC36 fixes](042-sc36.md) through [SC48 confirmation](054-sc48.md) extend the historical studies below. The functional implementation ends at `f4d99a5`. The held-out benchmark at `0ed2bf8` changes the inputs and traversal only. The draft stays interactive and non-hiding. Callers must supply fresh challenges in order and independently evaluate or authenticate every opening.

- Start with `Prover::prepare` to get an initial claim and the first full polynomial in one scan. Use `Prover::with_claim` only with a correct supplied sum. The local driver checks the true endpoint sum before dropping the linear coefficient in compressed delivery. The receiver of a compressed message still needs the independent terminal check. The full reference remains available.
- Validation checks every gate, including unreachable ones and alternate batch outputs. Automatic execution skips unreachable work. In a deliberately severe depth-nine example, the prover fell from about 572 ms to 49 µs in one order and 573 ms to 23 µs in the other. See [the scope of this synthetic comparison](044-sc38.md).
- Repeated input squares sum even and odd entries before squaring. Typed products cover chains of literal scales and shifts. Automatic worker limits preserve the measured typed policy. [SC45](051-sc45.md) found 1,013 of 1,119 matched comparisons improved by a factor of at least 1.05 twice. None fell past the reciprocal threshold twice. Fifteen were slower both times. All 756 wrapped cases improved at the margin. This grid deliberately emphasizes the changed shapes. The [40 isolated runs](factors.md) include all four versions each of weighted pairs and mask reduction, plus the separate pending-message comparison. The allocation shortcut helped 143 of 144 eight-variable squares twice. Larger squares had ten gains and six losses at the margin.
- Group duplicate weighted pairs before scanning. Benefit depends on repetition. Merging and sorting are in place. The reachable-ID list adds 152–1,592 bytes in these weighted cases. Early form release saves 4 MiB at 18 variables. Packing and delaying the switch still trade memory for repeated work. [Allocator results](heap-delta.md) count extra live requests, excluding stacks and allocator overhead. The mask changes reduced field operations but showed a repeat gain at the margin in only four of 24 isolated cases.
- [SC47](053-sc47.md) retested the explicit general accumulators. Automatic dispatch improved 85 of 144 one-worker cases twice at the margin with five losses. Four-worker typed preparation improved 19 of 19 scale comparisons twice at that margin. The ten-column SIMD arm also groups selectors and restores every opening. The generic control keeps the original circuit.

### When worker reuse paid off

For large measured products on the M1, start with `Prover::prepare_pooled(&circuit, n, &tables, Direct::Simd, 4, 256)` when the optional parallel feature and the [extra join storage](../../crates/sumcheck/memory.md#persistent-workers) are acceptable. Compare with 2,048 and a scoped or serial proof on the real workload. Worker limits remain explicit. Small inputs and pools that can perform only one scan are poor candidates.

[SC46](052-sc46.md) and [SC48](054-sc48.md) each crossed five circuits with four sizes, three worker limits, three cutoffs and two deliveries. Each paired the same scoped and persistent settings in both orders. The confirmation used new inputs and reversed the entire case list. When ranges lasted two scans or more, the pool cleared 1.05× in both orders in 213 of 220 cases on the first seed and 207 of 220 on the second. Zero cleared that margin in favor of scoped workers in this subset. With a single persistent scan, the pool lost at that margin in six and twelve cases respectively.

The preselected four-worker and 256-pair configuration won all 30 larger comparisons against matching scoped workers twice on the second seed. It was fastest across all 18 configurations in 33 of 60 individual observations and in both orders for 10 of 30 fixtures. In the 20-variable full square it took 1.13 ms in either order. The mixed cubic ranged from 5.60 to 9.94 ms. All times include proof preparation, worker startup, verification and teardown. Independent opening calculation is separate. The [per-setting table](confirmation.md) shows the sensitivity to worker limit, order and shape.

### Final checks and reproduction

The mathematical checks include the four shared folded entries and both claims recomputed by polynomial long division, the Tower2 vector, off-cube and degree checks, explicit tensor weights and a shift-and-reduce field oracle. The release suite of generated and specialized oracle tests checked 13,373 proofs over 42,771 rounds. The separate parallel matrix checked 10,296 proofs and 135,564 rounds with full and compressed delivery. Negative tests include wrong claims before sampling, an endpoint-preserving degree violation, terminal tampering, malformed messages, out-of-order calls, zero variables, early worker exit and a simulated launch error.

The library passed 184 default workspace tests, 203 all-feature workspace tests and 153 release sumcheck tests, including Rustdoc examples. The default workspace suite, formatting, strict Clippy and Rustdoc checks also passed after the held-out benchmark was added. Independent review reconciled all 490 tracker entries and the 54 numbered implementation reports with the branch history. Both examples, six Python tests, 831 default and 686 all-feature Criterion listings and dry runs, the 468-pair interleaved check and both Apple M1 Metal runners passed. The WebAssembly default and Intel macOS all-feature builds were compile checks. The final review executable preflight covers 2,559 IDs. The device experiments remain separate from the library.

The [pre-change review](review-original/review.md) preserves 16 additional Criterion recordings and the original dead-gate probe. SC37–46 retain 57 timed runs with 10,995 cases and 109,950 unfiltered blocks, plus two 96-case allocator records. SC47 adds eight Criterion recordings with 652 cases and 6,520 flat batches, including 6,240 retained after filtering. SC48 adds two timed runs with 1,440 cases and 14,400 blocks. Do not combine Criterion batches and standalone block measurements into one estimate.

Use Python 3.10 or later with the full Git history. From the repository root, run the following in addition to the [historical reproduction commands](#reproduction-and-integration). The two worker auditors check actual traversal in the raw rows. The SC47 verifier reconstructs all eight original snapshots and verifies their digests.

```sh
python3 -B reports/sumcheck/review-original/verify.py
python3 -B reports/sumcheck/review_audit.py
for tool in compare_review matrix factors heap_diff pool_review pool_confirm; do
    python3 -B "reports/sumcheck/$tool.py" --audit || exit 1
done
python3 -B reports/sumcheck/generic_check.py --audit --git
```

On the measuring machine, pass `--raw target/bench-runs` to the original review verifier, `--raw` to the review archive auditor and `--raw` to the generic-controls verifier as well. The individual reports specify the exact revisions, build flags, measurement boundaries and lock convention. Preserve all report paths here for review and exclude them at any future authorized landing.

## Historical results through SC35

The following sections preserve the original recommendations and trial counts as of decfd710. Use the current guidance above for execution policies and memory costs.

### Which prover to use

Start with `Prover::prepare` when producing a sum and its first round together. Use `Prover::with_claim` with a correct existing sum, and `Prover::new` when only the verifier starts with it. For a statement that must be fixed separately, `direct_claim` recognizes common products and falls back to the row evaluator. Use `Prover::reference` for full convolution and differential tests. The verifier always uses the original agreed statement and independent or authenticated openings.

The [reference](001-reference.md) and [baseline](002-sc02.md) precede optimization. Phases 1 and 2 implement SC01–SC10, including follow-ups on scratch, mathematical identities, execution order, message size and slowdowns. The expanded assignment includes the phase 3 execution experiments and a fourth phase of finite searches, new execution paths, scale tests and fresh confirmation. The original plan specified no fourth-phase checklist. The searches cover the stated sets of requests. They cannot establish a globally fastest implementation.

The [dense confirmation](038-sc32.md) remeasured the 18 SC10B circuit layouts under default features at `eb97bb37a9a552c1f2c80920c48b8b745f3c4079`. In both orders, preparation beat the two-pass full reference on 55 of 55 cases, with median per-case ratios of 1.65× and 1.71×. Against the two-pass default it also won all 55 twice, with medians of 1.41× and 1.42×. A 16-variable product of two Binary64 columns fell from 2.58–2.72 ms with the reference to 337–342 µs with preparation. The largest apparent ratios come from synthetic unused gates.

## Matched large proofs

SC29 table entries are per-proof filtered medians in milliseconds on the 8 GiB Apple M1. Each row gives the two orders from [SC29](035-sc29.md) at 20 variables, or 1,048,576 vertices per input. The same build at `cbf6e5f9c4da658dba6097825ffa5e90e77854c9` includes the parallel feature in every arm. The reference computes the sum separately. The explicit product methods prepare the first message and sum together. The ten-input case evaluates `(S₀+…+S₇)·B·Q`. Only its typed methods group selectors and recover all eight original Boolean openings. The last column isolates the effect of enabling workers within that method.

| Inputs at 20 variables | Full reference ms | Typed serial ms | Up to four workers ms | Reference ÷ four | Serial ÷ four |
| --- | ---: | ---: | ---: | ---: | ---: |
| Two Binary64 | 41.22 / 41.74 | 5.46 / 6.64 | 3.81 / 4.34 | 10.82× / 9.63× | 1.43× / 1.53× |
| Three Binary64 | 77.36 / 81.27 | 12.56 / 15.26 | 6.50 / 7.64 | 11.90× / 10.63× | 1.93× / 2.00× |
| One of each field | 77.88 / 82.61 | 13.37 / 15.02 | 7.32 / 7.62 | 10.64× / 10.84× | 1.83× / 1.97× |
| Three Quadratic128 | 79.16 / 85.05 | 19.68 / 22.14 | 9.97 / 10.77 | 7.94× / 7.90× | 1.97× / 2.06× |
| Eight F2, one Binary64, one Quadratic128 | 210.10 / 209.44 | 14.40 / 15.23 | 7.54 / 8.12 | 27.87× / 25.81× | 1.91× / 1.88× |

Timing includes claim acquisition, allocation, conversion and any grouping, delivery, folds, worker creation and joins, reconstruction, terminal verification and teardown. Witness generation and independent opening calculation are outside timing. SC29 checks all openings and the challenge point inside the measured proof. In the original dense harness, ordered opening equality is checked before sampling and each timed proof checks the terminal relation on ready openings. Neither includes network communication, commitments or challenge generation.

In SC29 at 16 variables four-worker typed proofs lost twice to equivalent serial SIMD on the two-base, mixed and grouped cases. At 18 and 20 variables they won twice on all five. Keep threading opt-in. The [cutoff study](033-sc27.md) also shows how a 256-pair threshold can make a short product six times slower.

[Delayed Boolean folds](039-sc33.md) are useful for a serial cubic with a Boolean selector, Binary64 and Quadratic128. The optional `MaskedProver` retains packed bits for three or four challenges and then switches to three uniform folded columns. With eight selectors at 20 variables a four-bind delay reduced the estimated live table payload from 58 to 51.125 MiB. On this fresh build, it reduced serial proof time from 15.75–15.91 ms to 11.98–12.60 ms. Both delays improved all eight serial cases from 12 to 20 variables by at least 5% twice, and both lost on the two small cases. For matching four- and eight-worker limits at 18 and 20 variables, delayed proofs lost 14 of 16 comparisons twice. The other two split. Masked scans can use multiple workers but their folds stay serial.

## Choosing a worker count

[SC34](040-sc34.md) compared all limits from two to sixteen with seven cutoffs on nine combinations of method and workload, plus serial controls. At 18 variables 865 of 945 parallel requests beat same-shape serial SIMD in both orders. Requiring at least 1.05× twice reduced that count to 842. Both raw and filtered medians gave the same decisions at those margins. Against the four-worker SIMD control at 2,048, 48 of 940 alternatives won twice and seven cleared 1.05× twice. Ranking against serial and then comparing just the five shape leaders to four workers asks a different question. Only the ten-input leader beat four twice. On the two-base product, the four-worker control itself split against serial SIMD, unlike the corresponding SC29 result. The ten-input leader's smaller gain was 0.17%.

Identical planned ranges at the largest cutoff supplied 72 duplicate comparisons. The median deviation was 0.39%, with a maximum of 24.39%. Across orders, 148 of 954 requests moved by over 10%, using the smaller time as denominator. Across the two recordings, 39 of 1,908 measurements had a within-run batch interquartile range over 10% of the raw median. Rankings can be unstable even when batches in the same recording agree.

[SC35](041-sc35.md) first repeated the frozen shortlist on a new seed at 20 variables. Four of nine leading settings kept first place among their three finalists. All 27 finalists beat serial SIMD by at least 5% twice. Of the 25 comparisons between a finalist and a distinct four-worker control using the same method, none reached 1.05× twice.

Repeating the full grid on that same 20-variable fixture found 937 of 945 requests faster than serial SIMD twice. Of 940 alternatives to four-worker SIMD, 113 won twice, 412 lost twice and 415 gave no consistent direction. Eight cleared 1.05× twice. The original shortlist included only two of nine best requests in this full grid. The eleven-worker mixed cubic at 4,096 pairs took 8.79 / 8.78 ms versus 9.41 / 9.39 ms with four workers at 2,048. Across the two full grids, 840 of 945 worker requests reached 1.05× versus serial SIMD in all four observations. Against four workers, 17 of 940 alternatives won all four. None cleared 1.05× in all four. This comparison checks the direction of local ratios. It never divides times across builds or sizes.

For a large eligible product, start by testing four workers at a minimum of 2,048 pairs against serial SIMD. The measurements support using that setting as a control. The two 20-variable cohorts share the same witness. In the full grid, 360 of 954 request medians differed by more than 10% between orders. Of 19,080 sampled batches, 16,960 timed just one proof. Counts use requested worker limits. They say nothing about achieved occupancy.

## Tradeoffs and negative results

- **General circuits.** Reuse a gate ID to share the result, preserve factorizations and use the indexed constructor for a flat expression. [Scratch reuse](003-sc03.md) trades planning for smaller live widths. [Fusion](009-sc09.md) removed 41,942,720 logical read bytes on the ten-column case at 18 variables yet slowed both trials. All 16 matched [pressure controls](013-sc09c.md) also favored separate folds. Neither the byte model nor that intervention measures actual cache misses.
- **Product arithmetic.** Only a complete root sum can supply the missing linear coefficient. [Quadratic](004-sc04.md) and [cubic](005-sc05.md) total timings include the cost of obtaining it. The supplied stage omits that scan. The initial higher-degree interpolation experiment was bounded to degree eight. [Higher-degree trials](028-sc22.md) later covered homogeneous monomials of degrees 4, 5, 8, 12 and 16. Balanced multiplication beat iterative convolution twice on 29 of 30 comparisons. Degree 16 at 16 variables took about 32–33 ms balanced against 375–389 ms interpolated.
- **Field layouts.** The dense reference widens once at the first bind. [Native initial arithmetic](008-sc08.md), [typed slices](019-sc14.md), [structural specialization](024-sc18c.md) and [one-pass preparation](026-sc20.md) reduce work on different inputs. Automatic paired products require an eligible unscaled root, at least eight variables and an arm64 macOS build with AES and NEON. The threshold covers unmeasured sizes too. Selection uses safe Rust. The paired field kernel uses target-gated unsafe PMULL intrinsics in `Binary64ProductSum::add_pair`. In [held-out selection](030-sc24.md), all 72 eligible stage measurements improved twice. The other cases include unchanged arithmetic and illustrate measurement drift. Explicit choices and the reference remain available.
- **Structure.** Use [split equality weights](015-sc11.md) for a public equality factor. Group only Boolean columns used through their sum. Linearity holds off the cube. Multiplying Boolean tables pointwise would give the wrong polynomial in general. [Grouping](022-sc18.md) still requires every original opening. [Packing](027-sc21.md) reduced source bytes but failed to beat split grouping twice with conversion included. [Blockwise openings](032-sc26.md) reduce products and increase scratch.
- **Batching.** Fix every statement before choosing independent verifier weights. General and factored batch graphs [lost to serial](017-sc13.md) with supplied sums. One factored total split by order. The [direct batch](023-sc18b.md) did better. Even with [faster individual claim scans](034-sc28.md), four shared products at 18 variables took 4.12 ms batched and 5.64–5.68 ms serial. The disjoint layout increased live table payload from 20 to 32 MiB for as little as a 1.016× improvement in one order.
- **Delivery.** [Compact messages](007-sc07.md) can omit the linear coefficient for positive degree. At 18 rounds this saves 18 elements relative to padded full width, or 288 bytes assuming 16 bytes per element. A wire format has not been defined. Normalized full polynomials can be shorter when high coefficients vanish. The [combination grid](029-sc23.md) saw 27 wins, 52 losses and 65 mixed outcomes from compact delivery. The endpoint identity becomes automatic after reconstruction, so the final opening check remains essential.
- **Memory.** The [allocator diagnostic](036-sc30.md) repeated 66 cases with byte-for-byte identical records. At 18 variables and ten input columns the dense originals occupy 8 MiB. Additional peak requests were 20,973,088 bytes for the reference, 6,816,512 for grouped selectors under either split or blockwise recovery and 268,304 for full streaming. This is requested heap above an 8,391,836-byte baseline including the retained fixture. The serial SC30 measurement excludes stacks, allocator overhead and resident pages. Later worker and delayed-fold table figures are models. [Streaming](016-sc12.md) with a packed source from the start has a different baseline. At 18 variables it makes 19 source passes plus an optional scan for the initial sum. The [paired study](025-sc19.md) measured a full-stream proof taking 2.13× the reference time.
- **Device execution.** The standalone [Metal fold](020-sc16.md) and [complete hybrid proof](037-sc31.md) both lost their 16 CPU comparisons twice. The hybrid study timed 71,200 proofs, including 1,480 with a device bind. Both device methods included buffer creation, transfers, dispatch and synchronization. A CPU restart control separated the continuation cost. The library has no device dependency. This experiment does not evaluate a device-resident proof.

## Search boundaries and review

The [finite CPU sweep](021-sc17.md) paired 768 explicit requests on each of 18 shapes at eight variables. Some requests select the same arithmetic. Of 13,806 nonbaseline comparisons, 5,505 won twice, 3,817 lost twice, 4,479 split and five tied. Every shape had different fastest requests in the two orders. The 54 selected nonbaseline requests yielded 97 repeat gains in 111 larger comparisons. Using raw medians instead would have changed two selections. The [interleaved study](025-sc19.md) covers 468 pairs with same-engine controls, 37,440 blocks and 1,742,938 timed proofs.

The original independent review found a claim-only scan that unnecessarily required a representable dense fold, a terminal obligation callers could discard without warning and a benchmark that charged an avoidable claim pass. [SC10D](014-sc10d.md) separates shape validation, marks the returned claim for use and adds one-pass preparation. The [local driver](031-sc25.md) checks callbacks in order and compares all original openings. Additional review clarified dead gates, claim-aware products, batch fallbacks, storage lifetimes and worker limits. A device packaging check now uses a loader-relative Swift library and reruns the correctness preflight. SC31 was measured on the original build in place.

Small-cube tests enumerate directly with independent equality weights at distinct field points, including non-Boolean challenges. They check degree, every full message, every remaining claim and each original opening. Other tests cover the published reduction vector, characteristic-two cancellation, a genuine cubic, repeated inputs, constant and empty cases, invalid sizes and IDs, excessive degrees, malformed messages, out-of-order transitions, endpoint-preserving tampering and incomplete proofs. Optimized schedules are checked against full convolution. Larger workload preflight extends differential coverage. It does not replace the small independent oracle.

### Checks on the complete implementation

At `bc4ca11526e5d723705d28f716a496fa5a4356c0` the measured code was complete. Only review artifacts change in the subsequent evidence and synthesis commits. Independent reviewers checked the plan against the Git history, source, test vectors, optimization fallbacks, memory models, worker settings, measurement boundaries and archived results. Review distinguished the safe dispatch logic from target-specific field intrinsics. The full second-size sweep checked whether the frozen shortlist missed better settings.

Verified the 41 numbered implementation reports, 436 tracker entries and the archived evidence through `6986f13778049521242d81c7eb21c97771ac08e1`. The 160 original and 276 subsequent entries link to their implementation and evidence. The raw archive audit verified 384 Criterion runs comprising 41,054 case records and 410,540 sample batches against the original snapshots. It reproduced 10,826 observation rows in Markdown. The filtered summaries retained 392,829 batches. Separate checks covered 80 standalone Metal case rows, the 13,824 paired CPU requests, 300 product combinations, 37,440 interleaved timing blocks and 640 hybrid timing blocks. The allocation diagnostic and the worker tables reproduce from their compact records. The on-device preflight rechecked eight fixtures and 32 proofs.

Passed 171 default and 181 all-feature workspace tests including doctests, 131 all-feature release tests for sumcheck, formatting, workspace checks, strict Rustdoc in both feature configurations, strict sumcheck Clippy, both examples and the crate guide example. The portable crate compiled for wasm32 and Intel macOS. Those targets were compile checks only. Listing and dry runs matched on 831 default workspace cases and 686 all-feature sumcheck cases. The six reporter tests and the 468-case paired preflight passed. There are no unresolved blockers for the tested scope.

[The sensitivity check](sensitivity.py) classifies both orders using raw and filtered medians. Requiring at least 1.05× in each order preserves all 55 SC32 preparation gains against the full reference and 54 against the default. The direct shared and disjoint batches in SC28 beat typed serial claim acquisition in eight of eight total comparisons at parity and six of eight at the 5% margin. Two SC27 decisions change under filtering at parity. At 18 variables, one coarse cutoff passes the 5% margin against one worker only with filtering. These effects reinforce keeping the choices explicit.

To repeat the main checks, use the [shared lock helper](phases-1-2.md#checks-run) on the shared machine. Run from the repository root with Rust 1.92.0, both cross targets installed and no schedule override in the environment.

```sh
kyet_locked_run build cargo fmt --all -- --check
kyet_locked_run build cargo check --locked --workspace
kyet_locked_run build cargo test --locked --workspace
kyet_locked_run build cargo test --locked --workspace --all-features
kyet_locked_run build cargo test --locked --release -p kyet-sumcheck --all-features
kyet_locked_run build env RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --locked --workspace --no-deps
kyet_locked_run build env RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --locked --workspace --all-features --no-deps
kyet_locked_run build cargo clippy --locked -p kyet-sumcheck --all-targets --all-features --no-deps -- -D warnings
kyet_locked_run build cargo check --locked -p kyet-sumcheck --target wasm32-unknown-unknown
kyet_locked_run build cargo check --locked -p kyet-sumcheck --target x86_64-apple-darwin
kyet_locked_run build cargo run --locked -p kyet-sumcheck --example interactive
kyet_locked_run build cargo run --locked -p kyet-sumcheck --example selectors
for action in --list --test; do
    kyet_locked_run build cargo bench --locked --workspace --bench field --bench polynomial --bench sumcheck -- "$action"
    kyet_locked_run build cargo bench --locked -p kyet-sumcheck --all-features --bench sumcheck -- "$action"
done
kyet_locked_run build python3 -B -m unittest discover -s benches -p 'test*.py'
kyet_locked_run build python3 -B benches/interleaved.py --test
```

On supported Apple hardware use the [hybrid run instructions](037-sc31.md) for the separate Swift and Rust build and device checks. On other targets the portable path has no dependency on that experiment.

## Reproduction and integration

Inspect all commits and the prospective shipping diff separately. Use the complete branch history for the audits. Run these checks at the repository root in a clean clone of the report-bearing branch with LF endings and a UTF-8 environment. Use Python 3.10 or later and Git. Several checks read committed objects, while others verify files in the checkout.

```sh
git log --reverse --oneline ae42fa2..HEAD
git diff ae42fa2...HEAD -- . ':(exclude)reports/sumcheck/**'
historical_revision=decfd7104923b4f6349e72f005dcb94427adeb53
python3 -B reports/sumcheck/audit.py --rev "$historical_revision"
python3 -B reports/sumcheck/next_audit.py --rev "$historical_revision" --complete
python3 -B reports/sumcheck/search_report.py --audit
python3 -B reports/sumcheck/grid_report.py --audit
python3 -B reports/sumcheck/interleaved_report.py --audit
python3 -B reports/sumcheck/metal_report.py --audit
python3 -B reports/sumcheck/hybrid_report.py --audit
python3 -B reports/sumcheck/sensitivity.py
python3 -B reports/sumcheck/worker_report.py --audit
python3 -B reports/sumcheck/confirm_report.py --audit
python3 -B reports/sumcheck/complete_report.py --audit
```

On the original measuring host add `--raw` to the two archive audits and to the interleaved and hybrid checks. The compact reports retain every sampled case, including losses, commands, sample batches and build metadata. For new timing, use a clean checkout at the implementation SHA in the relevant numbered report. Follow its commands in order with fresh run names and the [shared build and exclusive timing lock](phases-1-2.md#checks-run). Compare only matched workloads, flags, sources, toolchains and sampling settings. The old baseline is a historical checkpoint. Each subsequent change to a timing harness gets a fresh matched control.

All performance measurements are specific to this M1 and these fixtures. Two orders are a check on drift. They do not give a population confidence interval. Short samples and deterministic data limit generalization. For example, the SC29 `prepared` and `scale_simd` paths with the same arithmetic on the two-base product at 20 variables measured 5.49 and 5.46 ms forward, then 5.41 and 6.64 ms in reverse. Many workloads share data prefixes. Validate the choice on the deployment hardware before relying on small differences.

The implementation is interactive, variable-time and non-hiding. Callers must fix the statement, sample fresh independent uniform challenges after message acceptance and provide independent evaluations or authenticated openings. This crate defines no commitment, secure transcript, canonical wire encoding or hiding layer. Rust resource limits guard representability. Physical memory and stack budgets remain the caller's responsibility. The device experiment is independent of other branches.

Keep the PR draft. Before any separately authorized landing, preserve a link to the last report-bearing commit and exclude this folder from the integration diff. Verify that no shipping source depends on it. All library instructions live in the crate and workspace guides.
