# 003 · Evaluation schedules, memory and fusion

[Experiment tracker](experiments.md) · [Decision log](decisions.md) · [Index](README.md)

MT06–11 use one point known before dispatch. This permits combining consecutive bindings. An interactive round would have to wait for the next challenge. The byte counts below follow from the dispatches and element sizes. No hardware counters or timing estimates enter these calculations.

## MT06 · Which values survive a pass

Let `B` tables each contain `N = 2ⁿ` evaluations in increasing Boolean index order. The CPU binds the least significant bit by replacing adjacent values with `a + r(b − a)`. Each pass removes that bit and renumbers the rest. The GPU does the same work in parallel, one independent output per pair. Because each table has an even number of entries until the last pass, flattening table-major pairs cannot mix two tables.

The first pass interprets each 16-byte slot as two low-word-first `Binary64` elements. For challenge `(r₀,r₁)` and `d = a XOR b`, its two output words are `(a XOR r₀d, r₁d)`. Later passes operate on adjacent 16-byte `Quadratic128` elements. Multiplication in that basis uses three base products and the relation `Y² = 1 + xY`. The output of every stage therefore equals the CPU table restricted to the same prefix of the point. An empty point embeds a singleton per table on the host. A one-coordinate point needs only the mixed pass.

The [planner](../../crates/metal/src/schedule.rs) calculates each source, destination, logical count and stride before submission. Each dense destination has capacity for its largest use. The [evaluation driver](../../crates/metal/src/evaluate.rs) submits one ordered encoder per pass in a single command buffer with tracked resources. It checks completion before allowing reads or reuse. Diagnostic snapshots synchronize after every pass and copy each live table to Rust, so those checks must stay outside performance samples.

## MT07–09 · Live storage

Set `S = 8BN` bytes. The first output has half the entries and twice the element width, so it occupies exactly `S`. Later outputs halve in size. For four tables with 20 variables, `S = 32 MiB` and the final vector occupies 64 bytes. The following capacities apply once the largest destination of each kind has been used.

| Schedule | Concurrent Metal table capacities | Metal payload | Including original Rust tables and returned scalars |
| --- | --- | ---: | ---: |
| Preserved dense input | S + S + S/2 | 80 MiB | 112 MiB + 64 B |
| C1 matched shared or private intermediates | S + S + S/2 + 16B | 80 MiB + 64 B | 112 MiB + 128 B |
| Consumed, separate first output | S + S | 64 MiB | 96 MiB + 64 B |
| Consumed, compact | S + S/2 | 48 MiB | 80 MiB + 64 B |
| Consumed, strided | S | 32 MiB | 64 MiB + 64 B |
| Preserved, first two folds fused | S + S/2 + S/4 | 56 MiB | 88 MiB + 64 B |

The Rust-only control retains the original `S`, one table's `S/B` scratch and the answer, or 40 MiB + 64 B here. The table counts logical payloads. Add 16 bytes per point coordinate and a further 16 bytes per table for an independently retained oracle answer in a validation harness. Allocator rounding, CPU vector metadata, command descriptors, pipeline state and device-managed allocations are outside these formulas. A producer writing straight to shared storage can omit the Rust input copy. A resident trial retaining its fixture still pays that copy in its live footprint.

**C1.** Keep identical dense arithmetic, dispatches and shared boundary buffers in both trials. The final dispatch writes directly to a separate shared result, so neither variant needs a blit. Only the two intermediate storage modes differ. Private allocations still consume unified memory.

**C2.** With `r` coordinates left, the last GPU pass leaves `16B·2ʳ` live bytes. Wait once, gather one table at a time into a `16·2ʳ`-byte vector, then fold those coordinates in order in place. At `r = 8` that adds 4 KiB of live CPU scratch regardless of batch size. At `r = 0` directly collect the final scalars. Fewer small dispatches must compensate for gathering and CPU arithmetic.

**C3.** A consuming call can overwrite the mixed input because one thread owns the entire slot. In later compact stages, writing densely back over the input could destroy an unread neighbor. The compact path instead alternates the original allocation with a disjoint half-size scratch buffer. The separate-first path consumes the original allocation only as a destination for the second fold.

The [strided path](../../crates/metal/shaders/consuming.metal) starts with stride one in 16-byte units. At stride `s`, thread `i` owns slots `2is` and `(2i+1)s` and writes only the first. Distinct threads own disjoint pairs. After synchronization the stride doubles, preserving the original table pitch. For eight live inputs the surviving indices become `[0,2,4,6]`, then `[0,4]`, then `[0]`. The holes stay allocated. They can increase traffic per useful byte even when the logical read and write counts agree. CPU handoff reads live positions directly.

**Allocation controls.** Reset the pool between configurations. The reusable paths return all buffers, including the borrowed packed input, before the next iteration. Otherwise the shared and private comparison can accidentally change which allocator calls are timed. The allocating control clears retained buffers inside each iteration. Both pack the original tables, submit, wait and return Rust scalars. The resident control packs only once. The pool retains at most four allocations. Clear it before a single-allocation trial so unrelated compact scratch does not inflate the peak.

## MT10–11 · Fused passes

A separate mixed pass reads and writes `S` bytes. Each subsequent extension pass reads twice its output size. Summing the geometric series gives `5S − 48B` logical table bytes for `n ≥ 1`. Here `B` denotes the batch count. Counts exclude packing, challenge words, cache effects, local memory and any spills.

The [early kernel](../../crates/metal/shaders/early.metal) loads four base elements, binds pairs at the first coordinate and binds those two extension values at the second. It writes one extension element to disjoint storage and skips the first intermediate write and reread. This saves `2S` bytes but halves initial parallelism and increases live state. The first two coordinates must be present. The standalone fold still returns every mixed result.

The [tail kernel](../../crates/metal/shaders/tail.metal) assigns one full group to each table of `2ᵏ` residual extension elements. A static array reserves 512 slots, or 8 KiB per group. The planner limits `k` to 1 through 9 and the pipeline limit can narrow that range. Every lane reaches a barrier before each of the `k` local reductions. Active lanes update disjoint strided pairs. Lane zero writes the final slot and reads it back itself, so no additional barrier is needed. A single tail dispatch replaces `k` separate passes, at the cost of barriers, local storage and only `B` groups.

For four tables and 20 variables the separate last eight passes move 48,960 bytes. A fused tail reads 256 elements and writes one per table, or 16,448 bytes across the batch. The larger potential saving is seven dispatches. Timing determines whether this repays the barriers.

| Known-point schedule | Dispatches | Logical table bytes | Bytes saved |
| --- | ---: | ---: | ---: |
| Separate passes | 20 | 167,771,968 | 0 |
| First two fused | 19 | 100,663,104 | 67,108,864 |
| Final eight fused | 13 | 167,739,456 | 32,512 |
| Both | 12 | 100,630,592 | 67,141,376 |

## Review boundaries

The planner tests trace slot ownership through each stage, including odd batches, coordinate overlap errors and the 512-slot limit. Differential GPU checks should compare every dense or strided intermediate, the early fused second table and final scalars with the CPU. Verify preserved input after repeated calls and reject mismatched contexts. The [tracker](experiments.md) records execution status and implementation revisions separately from these arithmetic and storage arguments.
