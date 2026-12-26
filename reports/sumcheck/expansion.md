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
| SC18 | Combine selector columns and recover each input opening at the final point | Coordinator | Peers | In development |
| SC19 | Compare combined choices, independent audit and update recommendations | Coordinator | Peers | Pending |

The interactive core requires caller-provided randomness and independent or authenticated openings. The plan ties transcript security and hiding to a downstream commitment scheme. None has been specified in this workspace. The additional execution paths retain the interactive contract. No benchmark or compression result implies zero knowledge.

The reporting and merge boundary are unchanged. Keep this directory on the review branch and exclude it from the eventual integration diff.
