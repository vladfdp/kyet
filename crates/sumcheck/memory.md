# Choosing a memory budget

These are peak live **table payloads** in MiB for `N = 2^18` vertices.
They are estimates from the allocations, excluding gate and protocol
scratch below, spare capacity, allocator overhead, stacks and application
storage. Resident memory can differ substantially. The timed fixture column refers to the original Criterion suite. The review runner retains additional independent fixtures outside the measurement.
A packed Boolean column costs 32 KiB, dense Boolean 0.25 MiB, Binary64
2 MiB and Quadratic128 4 MiB. One retained half-length folded column
costs 2 MiB. Count shared inputs once for physical storage and once per
input ID for folds, even for unused IDs.

Use `circuit.first_fold_bytes(n)?` to check the dense working tables
before proving. With `k` declared inputs this is zero for no variables
and `8Nk` bytes otherwise. At 18 variables even one Boolean column
borrowed under 65,536 IDs would need 128 GiB for its folds. The check
covers representability of the combined payload. Compare the result
with your memory budget and allow for other live data.

| Workload and path | Production inputs | Other live tables at peak | Production peak | Timed fixture peak |
| --- | ---: | ---: | ---: | ---: |
| Two Binary64 factors, ordinary or direct | 4 | 4 | 8 | 8 |
| Three Binary64 factors | 6 | 6 | 12 | 12 |
| One dense Boolean, one Binary64 and one Quadratic128 | 6.25 | 6 | 12.25 | 12.25 |
| Three extension factors, including dense equality | 12 | 6 | 18 | 18 |
| Two extension factors and structured equality | 8 | 4 | 12 | 12 |
| Six Binary64 inputs, ordinary or recomputed forms | 12 | 12 | 24 | 24 |
| Same six, materialized forms | 12 | 8 across base and folded forms | 20 | 20 |
| Eight Binary64 inputs, degree eight | 16 | 16 | 32 | 32 |
| Four shared / disjoint products, separate serial proofs | 10 / 16 | 4 | 14 / 20 | 14 / 20 |
| Same products, weighted, factored or direct batch | 10 / 16 | 10 / 16 | 20 / 32 | 20 / 32 |
| Eight selectors, base and extension, dense | 8 | 20 | 28 | 28 |
| Same inputs, grouped rows or packed selectors | 6.25 | 0.25 sum + 6 folded | 12.5 | 14.5 |
| Same inputs packed, immediate fold | 6.25 | 20 | 26.25 | 28.25 |
| Packed, skip two / four stored folds | 6.25 | 5 / 1.25 | 11.25 / 7.5 | 13.25 / 9.5 |
| Packed, full streaming | 6.25 | 0 | 6.25 | 8.25 |

The fixture column assumes the same size even where the recorded series
stops at 16 variables. It keeps all original inputs alive. For grouped
rows, production replaces the eight dense selectors with one row byte
per vertex and releases the originals before binding. Packed variants
assume native packed columns. Converting all eight dense columns first
can briefly need 8.25 MiB, even for full streaming. If independent
opening checks need the dense originals throughout the proof, use the
fixture column.

In the paired runner the two arms borrow one fixture and execute
sequentially. Untimed checks can require much more. Two dense provers
in `Instance::checked` use 48 MiB together on the ten-input case.
Checking immediate packed folding alongside a dense prover reaches
48.25 MiB. Retaining only reference messages between proofs avoids
that overlap. Preparing independent openings by widening and evaluating
one original at a time temporarily adds 6 MiB to the original inputs.

### When to change paths

- With room for the first fold, ordinary dense proving works for all
  validated circuits. Preparation avoids a separate initial scan and
  keeps the same working capacity. Fused folds and direct product scans
  also keep that capacity. For fixed equality products, use two input
  tables and compute equality at the final point. Split weights add
  16 KiB, streamed weights at most 288 bytes.
- If the circuit uses selectors only through their sum, group them and
  recover every original opening. After the folded tables drop, split
  rows need two 512-element weight tables and 256 stack buckets
  (20,480 bytes combined). Packed selectors use 39,168 bytes including
  eight results. Both index witness-dependent tables. For `n ≥ 11`, let
  `h = n − 3`. Opening `k` packed selectors needs
  `16(2^ceil(h/2) + 2^floor(h/2) + 8 + 257k)` bytes for two high-coordinate
  tables, eight low weights, 256 buckets per column and the results.
  Shorter columns use direct lookup with at most 256 subset sums and no
  buckets.
- For a general circuit with less room, delay the first `a` stored
  folds. When `a + 1 < n`, the retained tables cost `8Nk / 2^a` bytes.
  Otherwise no dense tables are needed. When a + 1 ≥ n > 0 the final
  reconstructed pair buffer of `32k` bytes survives until the openings
  are computed. Budget separately for the `16k`-byte result vector.
  The source pass count per column is `min(a + 2, n)` for positive
  dimension and one for zero variables. At 18 variables these counts
  are 2, 4, 6 and 18 for the four packed schedules above. Add one
  pass to compute the sum if needed. Prefix storage is at most 4,384
  bytes here and is released on transition to dense tables or final pairs.
- For a verified product of three Binary64 sums, materialization uses
  less peak table storage than recomputation above four inputs for positive dimension.
  Each of the three base sums drops immediately after its own first
  fold. At most four forms of `8N` bytes each coexist. The folded forms
  drop before reevaluating originals with 2 MiB scratch. The formal
  check precedes materialization and permits 16,384 terms before
  cancellation, up to 640 KiB of term fields on a 64-bit target plus
  per-gate metadata and transient vector growth.
- Separate serial proofs minimize working memory for the four-product
  case. Batches reduce the number of proofs and share folds, keeping
  every column live. Direct batches require unscaled two-input Binary64
  products and add 32 bytes per allocated term slot on a 64-bit target
  alongside the weighted circuit. Combining duplicate pairs in place
  preserves the allocation's capacity. Fix all inputs and claims before
  sampling independent verifier weights. A supplied sum must be correct.

### Add circuit, worker and verifier costs

For `k` inputs, `G` gates, root degree bound `d` and
`C = Σ(degree(gate) + 1)`, a full message needs
`16(2k + C + d + 1)` bytes of pair, gate and accumulator payload. This
includes dead gates. The ten-input example uses 1,040 bytes. A product
of 1,024 copies of one input built left to right has `C = 525,824` and
needs 8,429,616 bytes per scan. At the circuit limits the full-scan
bound is 18,890,768 bytes per worker. Scheduling can reuse dead ranges
but adds a plan per worker. Native first scans allocate typed coefficient
buffers per gate. The circuit itself retains the gate list and `2G + 1`
metadata words. If the output leaves any gates unreachable, the circuit also stores one index per reachable gate. Automatic general scans then use the scheduled evaluator.

For `p` active suffix ranges, budget up to `p` full scans alongside the
shared tables, including after the first fold. At 16 ranges the full-scan
bound alone reaches 288.25 MiB. Even if thread creation fails, partial
accumulators remain live until merging. Allow up to 15 additional OS
stacks. Lower the worker limit or use serial scans on large circuits.
Separate parallel folds distribute columns without replicating the
working tables. Ordinary worker settings split automatically selected typed scans but leave explicitly chosen direct scans serial. Automatic and explicit direct workers add four extension scalars per range (64 bytes), tags, job metadata and fixed arithmetic temporaries. Unsupported shapes still require the generic worker budget.

With at least one input, `initial_claim` needs `16(k + G)` bytes.
Terminal circuit evaluation needs `16G` bytes.
Each 18-coordinate point costs 288 bytes and each
opening vector `16k` bytes. The local driver retains a copy during
delivery. Budget up to `16(d + 1)` bytes per full polynomial and
`16 max(1,d)` per compressed packet. Decoding can overlap two packets
and a reconstructed polynomial. Claim-aware provers may retain a pending
polynomial. The driver releases the folded tables before asking for
independent openings. Budget separately for that callback and any
commitments or transcript. Draw each challenge only after accepting the
message and check all original openings, including unused inputs.
Representability checks do not guarantee that allocations will succeed.

## Blockwise selector openings

`SelectorWeights::Blocks` uses two equality tables of lengths
`L = 2^k` and `H = 2^(n-k)`, where `k = min(n, ceil((n+6)/2))`.
With eight selectors budget `16(L + H + 256 + 8)` bytes for these
weights, a 4,096-byte stack bucket array and the results.
This gives 70,784 bytes at 18 variables or 137,344 at 20.
Collect and release the folded tables before opening the original inputs.

For eight dense bit columns, one base and one extension column at 20
variables, the grouped fixture retains the originals and uses 58 MiB of table elements versus 112 MiB
for a dense proof. Releasing all eight original selectors after grouping reduces the live table payload during proving to 50 MiB. The scale benchmark preflight still runs the dense
proof first. Computing independent openings one table at a time can add
24 MiB above originals, so the two-base case reaches 40 MiB in setup
versus 32 MiB during timing.

## Delaying a Boolean factor

Let `N = 2^n` and `t = min(n, delay)`. For positive dimension the prover
scans all three columns for its first message and rereads the Boolean
column once to pack it into `ceil(N/8)` bytes. The first challenge
creates two half-length extension columns from the original base and
extension columns. They retain `16N` bytes in total. For messages after
one through `t−1` binds it reads the two folded columns in adjacent
pairs and looks up masks in increasing order of the packed source.
At bind `t` it reads the packed bytes once more, materializes one
`N/2^t`-entry selector and releases the packed bytes. Subsequent
messages use paired direct products and all folds reuse storage.

At the switch the extra live table payload is
`16N + ceil(N/8) + 16N/2^t` bytes including packed storage. With eight
dense selectors retained alongside their row pattern and parity,
one base and one extension column, add `34N` bytes. At 18 variables
the table peak is 13.03125 MiB after a three-bind delay or
12.78125 MiB after four, versus 14.5 MiB for ordinary grouped folds.
The mask lookup and bucket scratch below, independent openings,
circuit, messages, state, allocation overhead, spare capacity and
thread stacks are additional. Zero variables need no folded or packed
tables.

After `j` binds, a mask round uses `m = 2^j` shared heap weights and
`2^m` stack buckets of three extension values per active range.
The maxima are 128 bytes of shared weights and 12 KiB of buckets per range.
The four-bind switch uses eight temporary equality weights and a
256-entry table of scalar pairs, or 8,320 bytes while building the
table. At three binds the corresponding sizes are eight weights and
256 single scalars, or 4,224 bytes. Parallel scans also retain per-range
sums, metadata and thread stacks.

## Persistent workers

For `Prover::prepare_pooled`, let `N = 2^n`, `k` be the input count,
`p` the requested threads including the caller and `m` the minimum
number of suffix pairs. The first scan uses ordinary scoped workers.
For `n ≥ 2` and nonempty inputs, the number of persistent ranges `s`
is the largest power of two no greater than
`max(1, min(p, floor(N / (4m))))`. Other cases use one range.
A single range keeps the scoped direct prover throughout.

For `s > 1`, the first fold partitions each column into `s` equal ranges.
All folded columns still occupy `16kN/2` bytes. Workers own disjoint
allocations and retain those capacities. Budget `ks` vector headers,
one shared copy of the validated circuit, queues, up to `s − 1` extra
stacks, and per-range scan scratch. A worker can hold a queued full
message and a tracked copy, each at most `16(d + 1)` bytes at root
degree `d`, plus the caller's aggregate. Every challenge follows
delivery of that aggregate, so requests cannot build up across rounds.

The ranges join when each has length `L` with `L/2 < m` for the
next message. The fresh serial tables require `16ksL` additional bytes
while all shard capacities are still live. At 18 variables, three
columns, four threads and a 2,048-pair minimum, `s = 4` and `L = 2048`.
The first fold retains 6 MiB and the join temporarily adds 384 KiB.
Original inputs, circuit, scratch, channels and verifier state are
additional. If a thread cannot start, the caller also runs its range.

## Compiled public circuits

`CircuitPlan` borrows the statement and retains a validated residual graph.
Structural rewriting uses linear temporary gate metadata. At most ten
regroupings follow local simplification. A candidate may have temporary
dead gates before compaction. During compilation a dictionary, exact
class indices, traversal queues, factor nominations and both old and
candidate graphs can be live together. The plan retains the residual
graph. With affine cuts it also retains the `P` preparation gates,
`m` output indices and one index per surviving original input.

For `N = 2ⁿ` entries per input the original tables remain borrowed. Each of
the `m` new affine columns retains `16N` bytes in addition to the originals.
Their total payload is bounded by 64 MiB per proof. The temporary tile
payload is at most `16 × W × P` bytes, where W is eight for N ≥ 8 and one
otherwise, and P is the number of preparation gates. Preparation scratch
is gone before the first binding allocates `8N` bytes for each surviving
original. New columns fold in place. If originals are omitted, keep n
challenges for recovery and first release the working columns. Recompute
omitted originals one at a time with a single half-table buffer. Every
proof returns one field value per original input, including unused IDs.
For `k` inputs this `16k`-byte output is live alongside the working columns
and stays live during opening recovery.

`round_work` reports per-suffix products and coefficient slots. Dense
evaluation also holds two field values per working input. Add the message
accumulator and, when tracking a claim, one copy of the pending polynomial.
Sparse planning stores at most two schedules. Each has gate order, offsets,
one 32-bit inverse index per dense coefficient through the output and
one 16-bit power per packed slot. A root without a possible linear term
can reuse the first schedule for all rounds. Allocator overhead, capacities,
vector headers, verifier state and caller-owned copies are additional.
