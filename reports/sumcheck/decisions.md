# Decisions

## 2026-12-26 · SC01

- **Expression.** Keep topologically indexed gates and lower weighted products to the same graph. A tree can duplicate shared results. Expanding three sums of two terms costs 80 schoolbook coefficient products per suffix versus 10 when factored. Flat sums may favor direct loops. Boolean tabulation loses off-cube powers, witnessed by the Tower2 regression.
- **Fields.** Borrow explicitly typed columns and promote once on the first challenge, including zero and one. A common base excludes extension columns, and full pre-widening raises peak storage. A provider trait and owned inputs would complicate native access or witness retention. Defer those until needed.
- **Protocol.** Check sequencing at runtime to support simple interactive loops. Typestate would require additional public state types. Validate all gates including unused ones. Cap inputs and gates at 65,536 each, degree at 1,024 and total coefficient slots at 1,048,576 to bound metadata and per-round scratch even with nested squares. Reject unrepresentable cube and combined allocation sizes. No claim-derived coefficients in the reference.
- **Scope.** Keep the portable reference for all CPU comparisons. Decide dispatch and message format from measurements. Phase 3, commitments, hiding and challenge generation remain separate. [Evidence](001-reference.md).

## 2026-12-26 · SC02

Keep factored inputs when possible. At 16 variables identical factored, shared and expanded expressions took 9.081, 11.430 and 40.377 ms including the initial sum. The ten-column proof at 18 variables took 56.580 ms, versus 41.348 ms with a supplied sum. The older one-round workload has different boundaries, so a whole-proof speedup is unavailable. [Evidence and alternatives](002-sc02.md).
