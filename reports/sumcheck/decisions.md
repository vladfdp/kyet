# Decisions

## 2026-12-26 · SC01

- **Expression.** Keep topologically indexed gates and lower weighted products to the same graph. A tree can duplicate shared results. Expanding three sums of two terms costs 80 schoolbook coefficient products per suffix versus 10 when factored. Flat sums may favor direct loops. Boolean tabulation loses off-cube powers, witnessed by the Tower2 regression.
- **Fields.** Borrow explicitly typed columns and promote once on the first challenge, including zero and one. A common base excludes extension columns, and full pre-widening raises peak storage. A provider trait and owned inputs would complicate native access or witness retention. Defer those until needed.
- **Protocol.** Check sequencing at runtime to support simple interactive loops. Typestate would require additional public state types. Validate all gates including unused ones. Cap inputs and gates at 65,536 each, degree at 1,024 and total coefficient slots at 1,048,576 to bound metadata and per-round scratch even with nested squares. Reject unrepresentable cube and combined allocation sizes. No claim-derived coefficients in the reference.
- **Scope.** Keep the portable reference for all CPU comparisons. Decide dispatch and message format from measurements. Phase 3, commitments, hiding and challenge generation remain separate. [Evidence](001-reference.md).

## 2026-12-26 · SC02

Keep factored inputs when possible. At 16 variables identical factored, shared and expanded expressions took 9.081, 11.430 and 40.377 ms including the initial sum. The ten-column proof at 18 variables took 56.580 ms, versus 41.348 ms with a supplied sum. The older one-round workload has different boundaries, so a whole-proof speedup is unavailable. [Evidence and alternatives](002-sc02.md).

## 2026-12-26 · SC03

Keep scheduling and pruning explicit for now. Skipping three unused squares at 16 variables improves total time 3.42× and 5.50× in opposite orders. Scheduling raised the cost of the expanded circuit in both trials, despite a smaller arena. Across 46 first-pass proofs the median ratios were 1.019× scheduled and 1.018× pruned. [Evidence and alternatives](003-sc03.md).

## 2026-12-26 · SC04

Use two products when the sum is already known and three otherwise for direct quadratic roots. At 16 variables the two-product path took 1.343 and 1.386 ms end to end, or 2.27× and 2.06× faster than convolution. All measured total cases improved in both orders. [Evidence and alternatives](004-sc04.md).

## 2026-12-26 · SC05

Prefer seven products for a direct cubic given the sum. At 16 variables it cut end-to-end time from 4.77 to 2.73 ms and from 4.75 to 2.74 ms in reverse order. Fixed-generator reconstruction also improved over convolution but cost 2.86 and 2.92 ms. Degree-eight evaluation and interpolation regressed to 0.338× and 0.330×. [Evidence and alternatives](005-sc05.md).

## 2026-12-26 · SC06

Use index doubling for internal equal-ID products. Keep the two-product kernel ahead of generic squaring for a direct square when the sum is known. At 16 variables squaring improved the root by 1.57× and 1.58×, versus 1.94× and 2.05× for the direct kernel. [Evidence and alternatives](006-sc06.md).

## 2026-12-26 · SC07

Keep full normalized coefficients as the default. Compression saves one element per positive-degree round against fixed widths. The 18-variable mixed proof sends 54 instead of 72 elements, a 288-byte payload reduction assuming 16 bytes per element. Median total ratios were 0.999× and 0.998×. There is no wire format. [Evidence and alternatives](007-sc07.md).

## 2026-12-26 · SC08

Consider native first messages for mixed graphs. At 18 variables this reduced first-message time from 16.20 to 12.97 ms and from 17.00 to 13.23 ms. Whole-proof speedups were 1.063× and 1.040×. Direct products still warrant a separate choice. [Evidence and alternatives](008-sc08.md).

## 2026-12-26 · SC09

Keep fusion optional. It eliminated 41,942,720 logical read bytes on the ten-column scale case but changed elapsed time from 53.49 to 55.13 ms and from 63.23 to 65.60 ms. The table peak stays 28 MiB. [Evidence and alternatives](009-sc09.md).

## 2026-12-26 · SC10A

Prefer direct products when a correct sum is available. The seven-product cubic beat native-first plus seven products on all 18 targeted repeat comparisons. Mixed arithmetic and equal-operand squares worked well together. Retain the full format and separate folds by default. [Evidence and alternatives](010-sc10a.md).

## 2026-12-26 · SC10B

Select direct roots, native arithmetic on eligible first messages and equal-operand squares. Both public constructors improved 53 of 55 whole proofs in both orders. At 16 variables the product fell from 2.585 to 1.371 ms without a hint and 1.296 ms with one. Degree-zero totals sometimes regressed. [Evidence and alternatives](011-sc10b.md).

## 2026-12-26 · SC09B

Keep the separate fold. Fusion slowed every bind-plus-delivery trial on mixed10 in both memory conditions, and seven of eight whole proofs. An allocation difference between conditions prompted a second controlled experiment. [Evidence and alternatives](012-sc09b.md).

## 2026-12-26 · SC09C

Retain separate folding after the controlled repeat. At 18 variables the fused interval was slower by 2.2% to 5.8% with equal probe storage. All 16 matched comparisons favored separate calls. [Evidence and alternatives](013-sc09c.md).

## 2026-12-26 · Final review

- Keep the measured selector and full reference side by side. Guard every automatic table lookup with validation. The first unhinted quadratic uses three products, including explicit claim requests. Disable automatic native work above degree eight or where it would displace nonlinear squaring. A missing-sum cubic can fall back to a graph with unused squares, so that fallback retains specialization. [Selection evidence](011-sc10b.md).
- Preserve the original and corrected pressure trials separately. The second matches allocation lifetime and reverses condition as well as engine order. Both favor separate binding. No hardware counters were available. Keep the direct timings and derived traffic estimates separate. [Matched trial](013-sc09c.md).
- Publish an independent Git-based data audit and retain the complete raw records. Review corrected the scaling attribution, Tower2 test owner, terminal read accounting, SC10A scheduling and fusion wording, and one rounded ratio. No recorded samples changed. Clarify state ownership, allocator limits and local delivery costs in the shipping guides. [Final assessment and merge boundary](phases-1-2.md).

## 2026-12-26 · SC10D

Use `Prover::prepare` when producing a statement and proof together. The endpoint sum of a full first message replaces the extra scalar pass. Keep the two-pass controls and the independent verifier obligation. [Evidence and alternatives](014-sc10d.md).

## 2026-12-26 · SC11

For a public equality point and two extension tables, prefer split weights on this machine. Retain the stream for minimal auxiliary storage. [Evidence and alternatives](015-sc11.md).

## 2026-12-26 · SC12

For constrained memory use packed sources and choose how many dense folds to skip. Keep dense execution as the speed default. Full streaming removes all working columns at the cost of 19 source passes plus an optional initial claim scan at 18 variables. [Evidence and alternatives](016-sc12.md).

## 2026-12-26 · SC13

Use the weighted API for reducing four round sequences to one. Keep serial proofs as the speed control. Both general and factored graphs were slower in every supplied-sum comparison. [Evidence and alternatives](017-sc13.md).

## 2026-12-26 · SC15

Keep threading opt-in. Larger mixed proofs benefited from parallel preparation. Whole-proof speed depends on circuit and input size. The ordinary no_std build stays serial. [Evidence and alternatives](018-sc15.md).

## 2026-12-26 · SC14

Prefer direct typed slices for the supported quadratic and cubic workloads on this M1. Paired lanes with first-message preparation are the main candidate for interleaved confirmation. Retain the scalar and deferred variants and the portable general prover. [Evidence and alternatives](019-sc14.md).

## 2026-12-26 · SC16

Keep first binding on CPU. The standalone M1 trial checked all outputs and found regressions on every complete host-to-host operation in both orders. Resident dispatch omits copies and cannot stand in for the full cost. [Evidence and alternatives](020-sc16.md).

## 2026-12-26 · SC17

Of 13,806 nonbaseline requests, 5,505 won twice at eight variables. The exact fastest mask changed with order for every shape. At scale 97 of 111 selected comparisons won twice, three lost twice and eleven changed direction or tied. [Evidence and alternatives](021-sc17.md).

## 2026-12-26 · SC18

All seven grouped paths beat dense preparation at all four sizes in both orders. At 18 variables the deferred split path took 4.88–6.44 ms, with 14.5 MiB of table payload versus 28 MiB. [Evidence and alternatives](022-sc18.md).

## 2026-12-26 · SC18B

The direct kernel beat four serial proofs in both orders on all 12 stage and workload pairs. Both graph-based batch modes lost twice in all 12. At 16 variables four shared products with ready sums took 1.12–1.34 ms versus 3.47–4.04 ms serial. [Evidence and alternatives](023-sc18b.md).

## 2026-12-26 · SC18C

Both structured schedules beat default at every size and stage in both orders. Materializing three sums beat recomputation twice on 20 of 24 comparisons. Four changed direction. [Evidence and alternatives](024-sc18c.md).

## 2026-12-26 · SC19

Interleave both orders and use identical-engine controls to assess timing sensitivity. One-pass preparation won all 55 default comparisons. All 21 paired typed SIMD cases won. Grouping selectors at 18 variables gave a 7.70× paired estimate. Streaming made the memory tradeoff explicit at 0.47× the reference throughput there. [Evidence and alternatives](025-sc19.md).

## 2026-12-26 · SC20

All 32 comparisons to their respective two-pass schedules improved in both orders. All 32 also beat ordinary dense one-pass preparation twice. [Evidence and alternatives](026-sc20.md).

## 2026-12-26 · SC21

Packed grouping beat ordinary dense preparation in both orders at every size and stage. With conversion charged it never beat split row grouping twice. It remains useful for callers with already packed columns. [Evidence and alternatives](027-sc21.md).

## 2026-12-26 · SC22

Balanced multiplication beat iterative multiplication twice in 29 of 30 comparisons. Degree five at 12 variables changed direction on total time. Interpolation lost to the iterative method twice across all 30 cases. [Evidence and alternatives](028-sc22.md).

## 2026-12-26 · SC23

Of 288 noncontrol requests, 285 beat the ordinary schedule in both orders. The two repeat losses were single-worker scalar hinted extension cubics, one per delivery format. The two-worker compact version changed direction. [Evidence and alternatives](029-sc23.md).

## 2026-12-26 · SC24

The new policy beat the previous schedule on all 72 eligible stage IDs in both orders. Median per-case ratios for prepared proofs were 2.315× and 2.186×. Keep the unhinted, prepared and hinted branches on the measured platform. [Evidence and alternatives](030-sc24.md).

## 2026-12-26 · SC25

Keep the low-level protocol available. The optional local driver sequences callbacks around verifier acceptance and checks independent openings. A separate dense payload estimator exposes the cost of aliasing before allocation. [Review and validation](031-sc25.md).

## 2026-12-26 · SC26

Delaying the parity column for three challenges beat SIMD with split weights in both orders at all four sizes. At 18 variables this reduced 3.96–3.97 ms to 3.15–3.16 ms, about 1.25×. Four challenges took 3.31–3.32 ms and lost at eight variables. Blockwise openings alone beat the packed layout twice at all four sizes, but with SIMD they beat split in both orders at only one size. The extra workspace warrants an explicit choice. [Evidence and alternatives](032-sc26.md).

## 2026-12-26 · SC27

Four workers at 2,048 pairs per worker beat serial in both orders for all eight 18-variable cases. Median ratios were 1.67× and 1.70×. The prepared base cubic fell from 3.13–3.45 ms to 1.52–1.79 ms. At 16 variables six of eight cases won twice. Both two-factor cases lost twice. Keep typed scan parallelism opt-in. [Evidence and alternatives](033-sc27.md).

## 2026-12-26 · SC28

At 18 variables a separate Binary64 product sum fell from 2.13–2.14 ms to about 79 µs. With the same claim-aware prover on both sides, the proof including that sum fell from 3.46–3.47 ms to 1.40 ms. All 24 specialized totals improved twice. The four constant-offset controls split by order. Use the typed scan when a statement must be fixed separately. [Evidence and alternatives](034-sc28.md).

## 2026-12-26 · SC29

At 20 variables the ten-column proof took 209.44–210.10 ms with full convolution and 133.89–141.95 ms with dense preparation. Grouping the eight selectors with blockwise openings and paired SIMD took 14.40–15.23 ms on one thread and 7.54–8.12 ms with up to four workers. The combined improvement over the reference was 27.87× and 25.81×. Threading within the grouped path gave 1.91× and 1.88×. [Evidence and alternatives](035-sc29.md).

## 2026-12-26 · SC30

With eight dense Boolean columns plus base and extension data at 18 variables, the fixture retains 8 MiB of inputs. Above its baseline the reference requested a peak of 20,973,088 bytes. Both grouped selector variants peaked at 6,816,512 bytes. Blockwise openings increased cumulative requests by 50,176 bytes over split, but run after the folded columns have been released. The separate packed streaming prover needed 268,304 bytes of additional heap at peak and rereads the witness. Packing without delay increased the extra peak to 21,235,680 bytes. The packed selector diagnostic uses paired arithmetic, while the SC21 packed timing used deferred arithmetic. This study measures requested memory only. [Review and validation](036-sc30.md).

## 2026-12-26 · SC31

Both Metal first-fold paths lost against the ordinary CPU prover in all 16 comparisons in both orders. At 18 variables the CPU product took 1.54 ms. The same proof with a CPU restart took 1.48 ms, and the 32-bit and 64-bit device paths took 4.47 and 5.29 ms. The CPU cubic took 3.42 ms versus 7.51 and 8.84 ms with Metal. The device paths also lost against CPU restart at this size, so re-entry alone does not explain the gap. Keep this experiment standalone. These results cover one synchronous host-to-host bind on this device. They leave fully resident proofs open. [Whole proofs and controls](037-sc31.md).

## 2026-12-26 · SC32

One-pass preparation beat the full two-pass reference and the current two-pass default on all 55 size and circuit pairs in both orders. Median per-case ratios were 1.65× and 1.71× versus reference and 1.41× and 1.42× versus default. At 16 variables the two-base product fell from 2.58–2.72 ms to 337–342 µs. Use preparation when both sum and proof are needed. [Evidence and alternatives](038-sc32.md).

## 2026-12-26 · SC33

Both serial delays beat immediate paired SIMD by over 5% twice on all eight cases at 12 through 20 variables. Both lost twice on both eight-variable cases. At 20 variables with eight selectors, delaying by four challenges reduced 15.75–15.91 ms to 11.98–12.60 ms. At eight variables the same schedule increased 6.57–6.83 µs to 10.40–10.47 µs. Offer the delays explicitly. [Evidence and alternatives](039-sc33.md).

## 2026-12-26 · SC34

Across 945 worker requests, 865 beat serial SIMD twice. Only the mixed10 leader beat four SIMD workers twice. Retain the explicit worker controls and confirm the shortlist on fresh inputs. [Evidence and alternatives](040-sc34.md).

## 2026-12-26 · SC35

The frozen shortlist missed seven of nine family winners on the full 20-variable grid. Of 940 alternatives to four-worker SIMD, eight reached 1.05× twice at this size. None reached it in both orders at both sizes. Keep worker counts and cutoffs opt-in. [Evidence and alternatives](041-sc35.md).

## 2026-12-26 · Expanded review and integration

Retain the portable full reference, limit automatic dispatch to measured shapes and leave workers, specialized proofs and compact delivery explicit. The [final assessment](final.md) records the data, limitations, independent checks and review-only landing boundary. Preserve the branch evidence until a separately authorized integration excludes it.

## 2026-12-31 · SC36

[SC36 evidence](042-sc36.md)

Check the locally known endpoint sum before dropping a coefficient. Derive library paths from Cargo and require both GPU layouts on a detected device. A partial benchmark must not appear complete.

## 2026-12-31 · SC37

[SC37 evidence](043-sc37.md)

Save exact clean executables before timing. Repeat in reverse executable order with an unchanged harness. Keep serial heap instrumentation separate from throughput.

## 2026-12-31 · SC38

[SC38 evidence](044-sc38.md)

Cache only the ID list needed by scalar evaluation. Reuse scheduled execution for dead graphs, keeping all validation and original opening obligations intact.

## 2026-12-31 · SC39

[SC39 evidence](045-sc39.md)

Use Frobenius linearity on repeated IDs in every typed kernel. Keep the general convolution reference and explicit scheduling options intact.

## 2026-12-31 · SC40

[SC40 evidence](046-sc40.md)

Apply a literal affine chain after combining ranges. Preserve the general evaluator for unsupported subexpressions and keep caller-selected reference paths.

## 2026-12-31 · SC41

[SC41 evidence](047-sc41.md)

Retain selected arithmetic as rounds shrink. Let explicit direct callers keep the serial scan option, including after worker changes.

## 2026-12-31 · SC42

[SC42 evidence](048-sc42.md)

Use owned iteration and a terminal pair state. Keep the low-to-high variable order and validate all independent openings.

## 2026-12-31 · SC43

[SC43 evidence](049-sc43.md)

Try all four combinations on shared input IDs. Keep the public statement unchanged and perform cancellation in the internal evaluation list only.

## 2026-12-31 · SC44

[SC44 evidence](050-sc44.md)

Compute mask marginals by folding in descending bit order. Retain the timing and allocation controls for three binds and small packed inputs.

## 2026-12-31 · SC45

[SC45 evidence](051-sc45.md)

Keep the combined arithmetic and dispatch changes. The two orders confirm gains on the targeted shapes, with 15 smaller repeat slowdowns and more heap use for weighted metadata. Preserve the separate controls and allocate pending messages only where a later scan can use them.

## 2026-12-31 · SC46

[SC46 evidence](052-sc46.md)

Use persistent ranges explicitly for larger products. Coefficient sums commute with evaluation and each worker owns its columns. Reassemble for a serial tail. Budget extra table space during the join. Keep scoped workers available because they won six split-range cases twice at the margin. Retain generic preparation as a benchmark control.

## 2026-12-31 · SC47

Use explicit generic control constructors. All 19 scale pairs improved twice at the margin, including ten-column cases where selector grouping contributes. Keep the five automatic control losses visible. [SC47 evidence](053-sc47.md)

## 2026-12-31 · SC48

The fresh seed favors four workers with a 256-pair minimum as a starting point for these large M1 products. Keep the pool opt-in. Avoid parallel startup on tiny cubes. The single-scan and multi-scan controls explain when to compare another minimum. [SC48 evidence](054-sc48.md)

## 2026-12-31 · Final review

Keep the serial default, configurable worker limits and a separate reference. Both [worker studies](054-sc48.md) support amortizing the worker startup over at least two persistent scans. Leave this choice explicit because context, workload and join storage affect the best setting. Preserve the [allocation correction](051-sc45.md) and both reverse-order studies. The pre-change and follow-up audits use distinct file inventories and all unfiltered samples remain available.

## 2026-12-31 · SC49

Use matched ordinary preparation as the comparator. Removing the extra initial scan and scheduling existing gates already beats reference convolution in all 40 paired observations. Keep both controls and the corrected distinct triples. [SC49](055-sc49.md)

## 2026-12-31 · SC50

Keep exact structural keys and factoring independent. The all-on rewrite improves 16 cells while cost filtering alone hardly changes the geometric mean. Use an opt-in plan and retain ordinary dispatch. [SC50](056-sc50.md)

## 2026-12-31 · SC51

Retain sparse plans as an explicit option. Specializing squares already removes much of the benefit on powers. The residual index overhead matters on dense graphs. [SC51](057-sc51.md)

## 2026-12-31 · SC52

Materialize affine boundaries only. Keep both forced and estimated selections. The conservative filter can lower payload and give back time. Repeat the unstable run in full. [SC52](058-sc52.md)

## 2026-12-31 · SC53

Separate compile time and retained plan space from proof execution. Large differences remain between equivalent controls, so preserve the repeat, require order agreement and test selected settings on another seed. [SC53](059-sc53.md)

## 2026-12-31 · SC54

Retain the scheduling and support changes for lower setup cost. Hot proofs show no general gain. Preserve opaque shared sums and document missed reassociations. Clarify that SC53 ordering was a paired marginal across all backgrounds. [SC54](060-sc54.md)

## 2026-12-31 · SC55

Expose regrouping and affine cost decisions independently. Prefer the guarded residual sort because it recovers diamond sharing without widening powers. Keep the compiler opt-in. Factoring has the strongest pooled effect and combining it with columns often helps, but affine pricing regresses many settings. Freeze one choice per family and compilation policy before changing inputs. The [SC55 report](061-sc55.md) includes all inactive settings, time and space losses and order sensitivity.

## 2026-12-31 · SC56

Keep the circuit compiler explicit. The [SC56 holdout](062-sc56.md) supports reuse and factoring on repeated shapes but reverses the apparent distinct-cubic gains in every setting. The memory ceiling on extra columns also changes which boundaries can be used as the table size grows. Prefer ordinary preparation for unrelated shifted terms. Keep all frozen strategies and both timing orders for review.

## 2026-12-31 · Final review

Retain the ordinary fallback and the independent compiler switches. The same polynomial written three ways demonstrates both the value of structural sharing and the cost of redundant work on already shared graphs. Freeze the larger test as recorded, including all distinct-cubic losses. The [synthesis](final.md#phase-5-results-and-recommendations) distinguishes the training grid, larger holdout, maximum memory and reuse estimates. The branch keeps all reports for review. Future integration must exclude them.
