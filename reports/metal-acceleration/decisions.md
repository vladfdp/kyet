# Decision log

## 2026-12-26 · MT01–05

- A. Isolate batched mixed folds, evaluation, weights and basis changes. The existing CPU library supplies directly comparable oracles. Interactive challenge generation and protocol rounds remain separate.
- B. Preserve a 64-step fixed-access shader, then compare spaced-bit Karatsuba and all five four-bit maps. Keep indexed results restricted to public differences. A public challenge alone is insufficient. None of the code claims constant time.
- C. Use shared storage at Rust boundaries. Ordinary slices lack page-aligned VM bounds for a general no-copy wrapper. Separate CPU access from GPU dispatch by ownership and completion. Compare private scratch, CPU handoff and layout separately.
- D. Depend on the core crates in one direction. Use target-specific objc2-metal and runtime MSL since the installed Command Line Tools lack the offline utilities. This keeps the Rust host and native kernels directly inspectable. No Swift shim or cross-platform execution interface is needed.
- E. Keep both unfused controls. Only fuse known coordinates. Compare lost parallelism and local barriers against traffic and dispatch savings. Leave default backend selection with the caller.
- Review identified alignment and parameter provenance checks. Validate alignment, derive the pointer from the full parameter slice, and require less than 4 KiB of inline data. [Device evidence](001-reference.md).

## 2026-12-26 · MT02–14

- Keep the two reference limb choices and the fixed scan as controls. Spaced-bit Karatsuba had the lowest fresh fixed-access wall median in all six initial shapes. Test it as the explicit Metal fold default. Keep indexed windows and shuffles opt-in for public values. [Arithmetic design](002-arithmetic.md) and [comparisons](005-fold.md).
- Use tracked, directly bound Metal resources and one command per evaluation. A reviewer required the shared C1 control to use the same separate final output as private scratch. CPU cutoffs operate after one wait and gather one table at a time. The 512-slot static limit takes precedence over a larger pipeline limit. [Memory model](003-schedules.md).
- Keep separate launch, storage, hybrid, fusion and materialization controls. Their costs differ, and a single fastest kernel cannot establish end-to-end benefit. [Measurement design](004-measurements.md). The larger 512 MiB input cohorts exceeded the five-copy safety budget. [Exclusions](008-cases.md).
- Cold source compilation and pipeline construction run once per process. Keep Criterion's repeated batches separate from the single-call matrix. Add follow-up measurements for true single-pair dependency chains and to bracket the observed conversion and residency crossovers. No automatic dispatch policy is justified by these trials.
