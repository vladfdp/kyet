# Decision log

## 2026-12-26 · MT01–05

- A. Isolate batched mixed folds, evaluation, weights and basis changes. The existing CPU library supplies directly comparable oracles. Interactive challenge generation and protocol rounds remain separate.
- B. Preserve a 64-step fixed-access shader, then compare spaced-bit Karatsuba and all five four-bit maps. Keep indexed results restricted to public differences. A public challenge alone is insufficient. None of the code claims constant time.
- C. Use shared storage at Rust boundaries. Ordinary slices lack page-aligned VM bounds for a general no-copy wrapper. Separate CPU access from GPU dispatch by ownership and completion. Compare private scratch, CPU handoff and layout separately.
- D. Depend on the core crates in one direction. Use target-specific objc2-metal and runtime MSL since the installed Command Line Tools lack the offline utilities. This keeps the Rust host and native kernels directly inspectable. No Swift shim or cross-platform execution interface is needed.
- E. Keep both unfused controls. Only fuse known coordinates. Compare lost parallelism and local barriers against traffic and dispatch savings. Leave default backend selection with the caller.
- Review identified alignment and parameter provenance checks. Validate alignment, derive the pointer from the full parameter slice, and require less than 4 KiB of inline data. [Device evidence](001-reference.md).
