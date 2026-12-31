# Expanded implementation and experiment queue

The first audit at `756d79c` covers the original phases 1 and 2. A subsequent request reopened the optimization work and added phases 3 and 4. Each implemented alternative has rows in [the tracker](experiments.md). Historical decisions apply to the stated revisions and workloads.

The original plan names phase 3. It gives no phase 4 specification. For phase 4 we use an exhaustive search of the finite explicit CPU options, targeted follow-ups on larger inputs, and additional specializations informed by the results. No finite sweep can establish optimality for every input or machine.

| Group | Work and alternatives | Owner | Review | Status |
| --- | --- | --- | --- | --- |
| SC10D | Review fixes and first-message sum creation against two-pass controls | Coordinator | Storage and Benchmarks | [Measured](014-sc10d.md) |
| SC11 | Dense, hinted, split and streaming equality weights | Equality | Benchmarks | [Measured](015-sc11.md) |
| SC12 | Packed bits, delays 0, 2, 4 and full reconstruction | Storage | Equality | [Measured](016-sc12.md) |
| SC13 | Serial, weighted and factored shared or disjoint claims | Batch | Storage | [Measured](017-sc13.md) |
| SC14 | Typed slices, deferred reduction and paired carryless products | Products | Storage | [Measured](019-sc14.md) |
| SC15 | Optional scoped CPU workers, worker counts and serial cutoffs | Workers | Products | [Measured](018-sc15.md) |
| SC16 | Standalone Metal fold integration with CPU outputs and full boundary costs | Device | Products | [Measured](020-sc16.md) |
| SC17 | All 768 explicit CPU combinations per selected circuit and follow-up checks | Coordinator | Peers | [Measured](021-sc17.md) |
| SC18 | Combine selector columns and recover each input opening at the final point | Coordinator | Peers | [Measured](022-sc18.md) |
| SC18B | Direct weighted products on shared and disjoint inputs | Storage | Products | [Measured](023-sc18b.md) |
| SC18C | Checked materialization and recomputation of linear forms | Products | Storage | [Measured](024-sc18c.md) |
| SC19 | Interleaved orders, same-engine controls, all dense and streaming cases | Storage | Benchmarks | [Measured](025-sc19.md) |
| SC20 | Prepared equality and form totals | Products | Benchmarks | [Measured](026-sc20.md) |
| SC21 | Packed selector openings by subset weights | Storage | Products | [Measured](027-sc21.md) |
| SC22 | High-degree typed monomials | Storage | Benchmarks | [Measured](028-sc22.md) |
| SC23 | Worker, product, preparation and delivery combinations | Coordinator | Benchmarks | [Measured](029-sc23.md) |
| SC24 | Held-out selection and regressions | Coordinator | Peers | [Measured](030-sc24.md) |
| SC25 | Interactive adapter and generated checks | Products | Storage | [Checked](031-sc25.md) |
| SC26 | Selector block reductions and early rounds with small support | Products | Benchmarks | [Measured](032-sc26.md) |
| SC27 | Threaded typed product messages and fold cutoffs | Storage | Benchmarks | [Measured](033-sc27.md) |
| SC28 | Direct claim scans and batch retests after kernel selection | Coordinator | Benchmarks | [Measured](034-sc28.md) |
| SC29 | Full proof scale and fresh workloads through 20 variables | Storage | Benchmarks | [Measured](035-sc29.md) |
| SC30 | Heap high-water marks and allocation counts during whole proofs | Storage | Peers | [Measured](036-sc30.md) |
| SC31 | Complete hybrid proofs with a Metal first fold and two CPU controls | Storage | Peers | [Measured](037-sc31.md) |
| SC32 | Final matched phase 1 reference and constructor verification | Coordinator | Peers | [Measured](038-sc32.md) |
| SC33 | Delayed parity prover and cross-check at scale with threaded variants | Storage | Products + Benchmarks | [Measured](039-sc33.md) |
| SC34 | Worker and cutoff sweep across all thread counts through 16 | Storage | Products + Benchmarks | [Measured](040-sc34.md) |
| SC35 | Confirm the worker shortlist and repeat the entire grid at 20 variables on a new seed | Storage | Products + Benchmarks | [Measured](041-sc35.md) |
| SC36 | Check local claims and fail on incomplete benchmark configuration | Implementation team | Independent peers | [Verified](042-sc36.md) |
| SC37 | Freeze the cross-revision review baseline | Implementation team | Independent peers | [Verified](043-sc37.md) |
| SC38 | Skip unreachable work in general circuits | Implementation team | Independent peers | [Verified](044-sc38.md) |
| SC39 | Reduce squared lines before squaring | Implementation team | Independent peers | [Verified](045-sc39.md) |
| SC40 | Reuse product scans under affine wrappers | Implementation team | Independent peers | [Verified](046-sc40.md) |
| SC41 | Preserve automatic dispatch under parallelism | Implementation team | Independent peers | [Verified](047-sc41.md) |
| SC42 | Release first-fold forms and retain the final streamed pair | Implementation team | Independent peers | [Verified](048-sc42.md) |
| SC43 | Combine repeated weighted terms and square kernels | Implementation team | Independent peers | [Verified](049-sc43.md) |
| SC44 | Reduce mask buckets and scale weights before expansion | Implementation team | Independent peers | [Verified](050-sc44.md) |
| SC45 | Verify joint dispatch and memory costs | Implementation team | Independent peers | [Verified](051-sc45.md) |
| SC46 | Compare persistent ranges with scoped CPU workers | Implementation team | Independent peers | [Verified](052-sc46.md) |
| SC47 | Recheck generic controls against typed dispatch | Implementation team | Independent peers | [Verified](053-sc47.md) |
| SC48 | Confirm worker settings with a second seed and reversed traversal | Implementation team | Independent peers | [Verified](054-sc48.md) |
| Final | Independent audit and recommendations | Coordinator | Peers | [Complete](final.md) |

The interactive core requires caller-provided randomness and independent or authenticated openings. The plan ties transcript security and hiding to a downstream commitment scheme. None has been specified in this workspace. The additional execution paths retain the interactive contract. No benchmark or compression result implies zero knowledge.

The reporting and merge boundary are unchanged. Keep this directory on the review branch and exclude it from the eventual integration diff.

## Phase 5

The later request adds reusable circuit compilation and tests it on ten
families with 223–2,071 live gates. The [methods](phase5.md) define
the masks, memory probes, timing boundaries and follow-up checks. The
[tracker](experiments.md) expands them into 588 entries. The linked TSVs
record each size, option set, traversal and comparison.

| Step | Scope | Owner and independent review |
| --- | --- | --- |
| [SC49](055-sc49.md) | Large graph baselines, original verifier and independent openings | Benchmark coordinator and fixture reviewer |
| [SC50](056-sc50.md) | Structural equivalence, commutation, factors, simplification and cost | Rewrite implementation and algebra review |
| [SC51](057-sc51.md) | Static power support and global demand | Demand implementation and dependency review |
| [SC52](058-sc52.md) | Affine storage, original opening recovery and repeat | Materialization implementation and lifetime review |
| [SC53](059-sc53.md) | 128 settings, cold, reuse, compilation, allocation, same-build replication | Coordinator, allocation probe and data reviewers |
| [SC54](060-sc54.md) | Matched scheduling comparison and reuse of a single demand plan | Coordinator, rewrite and independent performance reviewers |
| [SC55](061-sc55.md) | Two independent cost choices, 256 joint settings and all pairwise interactions | Coordinator, API and independent oracle reviewers |
| [SC56](062-sc56.md) | Frozen strategies, new seed and larger cubes | Coordinator, holdout and archive reviewers |
