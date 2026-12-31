# kyet-sumcheck

Prove an agreed sum of a circuit over multilinear tables on the Boolean cube. The interactive protocol uses `no_std` with `alloc`. Its arithmetic is variable-time and its messages can reveal witness information. The caller supplies challenges and, where needed, a transcript, commitments and authenticated openings.

Run the [two-round example](examples/interactive.rs) from the workspace root. It reuses the gate `S W` in `S W E + S W`, with three different input fields.

```sh
cargo run -p kyet-sumcheck --example interactive
```

The [selector example](examples/selectors.rs) folds a sum of Boolean columns while checking all original openings. Run it with `cargo run -p kyet-sumcheck --example selectors`. See the [memory guide](memory.md) for peak table payloads and scratch. Before allocating dense columns, compare `circuit.first_fold_bytes(n)?` with your working budget. It counts every input ID, even if several refer to the same table.

## Choosing a prover

For any valid circuit, the verifier uses the original circuit, the original
ordered inputs and the agreed claim. The producer's execution choices are
local. Choose a message format and validate the instance before sampling.

| What is available | Entry point | Work to budget |
| --- | --- | --- |
| The sum and the proof are needed together | `Prover::prepare` | One first scan. Deliver the cached message before binding. |
| A correct sum is already known | `Prover::with_claim` | Can recover a missing root coefficient immediately. |
| The agreed claim is known only to the verifier | `Prover::new` | Compute the entire first message. |
| A local loop has challenge and opening callbacks | `run_interactive` | Accept each message, sample, then check every original opening. |
| A circuit has repeated expressions | [`CircuitPlan::new`](#reusing-a-circuit-plan), then `plan.prepare` | Compile once per circuit and variable count. Regenerate any affine tables for each proof. |
| A diagnostic oracle is needed | `Prover::reference` | Full convolution, separate folds and normalized coefficients. |
| Individual sums must be fixed before batching | `direct_claim` or `initial_claim` | A separate scan for each statement. |

Specialized provers require more structure than the general constructor.
Use `EqualityProver` for a public equality factor, `FormProver` for a
checked product of three sums, or `Prover::prepare_monomial` for an
unscaled product of four through sixteen homogeneous factors. A
`SelectorGroup` can replace a **sum** of Boolean inputs in a smaller
circuit. For a Boolean, Binary64 and Quadratic128 product, `MaskedProver` can defer the Boolean fold. When the original tables dominate memory, compare the
[peak table estimates](memory.md) for packing and streaming first.

Explicit product arithmetic and CPU worker settings let applications
select a policy for their target. Test a representative complete proof,
including claim generation and opening recovery where applicable.
Scoped workers share the original inputs and pay thread setup per
applicable round. [Persistent workers](#persistent-workers) can reuse
threads across several rounds. Message compression changes the elements delivered to
the verifier. It supplies no witness hiding.

## From a sum to a point evaluation

Fix the circuit, ordered inputs, variable count `n` and claimed sum before starting. Each column has `2^n` evaluations, with variable zero at the low index bit. `Table::Bit` embeds `F2` as zero and one, `Table::Base` embeds `Binary64` as `(a,0)`, and `Table::Extension` borrows `Quadratic128` directly. The prover uses `Quadratic128` for claims, constants, messages and challenges.

`Circuit::new` accepts topologically ordered gates and an output ID. `Circuit::from_products` takes weighted lists of input IDs. An empty product is one and an empty sum is zero. Repeated factors keep their powers. For example, `A² + A` for `A(x) = x` vanishes on the cube but its round polynomial is `X² + X`.

```rust
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Error, Prover, Table, Verifier};

fn main() -> Result<(), Error> {
    let a = Mle::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
    let tables = [Table::Bit(&a)];
    let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0]), (Q::ONE, &[0])])?;
    let mut p = Prover::new(&c, 1, &tables)?;
    let mut v = Verifier::new(&c, 1, Q::ZERO)?;
    v.receive_round(p.round_polynomial()?)?;
    let r = Q::new(B::ZERO, B::ONE); // Deterministic for this example.
    v.bind(r)?;
    p.bind(r)?;
    let claim = v.finish()?;
    claim.check(&c, &[r])?; // The public input A evaluates to r.
    assert_eq!(p.finish()?, [r]);
    Ok(())
}
```

For each variable, send one polynomial in ascending coefficient order. The verifier checks the circuit's individual degree bound and `g(0) + g(1) = claim`. **Sample a fresh independent uniform challenge only after accepting the message.** Both sides bind it, updating the claim to `g(r)`. A rejected message or challenge leaves the state unchanged. Calling `finish` consumes the state even when called too early. Zero variables need no rounds and give the empty point.

`Verifier::finish` returns an obligation. Call `EvaluationClaim::check` with independently evaluated or authenticated values at that point, in the agreed order. The verifier stores the degree bound. The caller must keep the same circuit and input order throughout. The values from `Prover::finish` alone cannot establish correctness.

For compressed delivery, pass `CompressedRound::encode(&g, c.degree_bound())?` to `receive_compressed`. At bound `d ≥ 1` send `c₀, c₂, …, c_d`, padding high zeros. At degree one the only element is `c₀`. The verifier recovers `c₁` from the claim, so the endpoint equation holds automatically. At degree zero send the constant and require a zero claim. These are field elements with no specified wire encoding. Compression can exceed the length of a normalized polynomial after cancellation.

## Execution and memory

`Prover::new` selects CPU kernels without a hint. If the producer needs to compute the sum, `Prover::prepare` returns it together with a prover that caches the first round, saving the separate claim scan. The verifier still checks the independently agreed sum. `Prover::with_claim` can use a correct sum immediately. For all three constructors, `round_polynomial()` returns normalized full coefficients and `bind` is a separate step. Direct products of two distinct input IDs use three multiplications until a sum is known and two thereafter. For direct three-input products with a known sum, the cubic formula uses three inner and four outer products per suffix. A typed Boolean factor replaces the three inner products with selections. The unhinted typed cubic adds one outer product. These rules include repeated inputs and both associations of a triple. Only the designated root can use the global claim.

In the general graph evaluator, equal-operand multiplication gates use squaring. A dedicated direct-product root can take precedence, even for repeated inputs. A first message with a bit or base input gate may instead use native arithmetic on positive-degree graphs, including a direct cubic without a sum. This requires every gate to have degree at most eight and every equal-operand product to have degree at most two. Automatic native execution also requires every gate to be reachable from the output. All later messages have uniform extension inputs.

`Prover::reference` and `Options::default()` use full convolution. `Prover::with_options` accepts explicit choices and an optional correct initial sum. The prover trusts that hint. `initial_claim` computes it in a separate pass. Without it, the first message computes all coefficients and claim-dependent options can use the running sum in later rounds.

| Choice | Work and storage |
| --- | --- |
| Reference | Stream adjacent pairs. Keep two elements per input, one per gate coefficient and a `d+1` accumulator. |
| `native` | On the first message, use one buffer per gate in its native field. This takes precedence over other message kernels. |
| `product` | A direct unweighted quadratic uses three products per suffix with `QuadraticThree`. Claim-aware selection can reduce this to two when a sum is known. A direct cubic with a sum uses seven products, or six plus three fixed scalings with one interpolation per round. `Interpolate` evaluates the graph at `d+1` distinct points for degrees 4 through 16. |
| `schedule`, `prune`, `squares` | If no requested product kernel applies, scheduling reuses slots after last use. Pruning enables scheduling and skips unneeded linear terms when the sum is known. Squaring writes doubled indices and clears odd ones in either general evaluator. |
| `fuse` | Bind and cache the next message in one pass. Call `round_polynomial` before binding again. |

For `N = 2^n ≥ 2` and `k` borrowed columns, the first bind allocates `8Nk` bytes of extension-table payload, even at zero or one. Later binds retain this capacity. Fusion saves `16k(N−2)` logical read bytes over a proof. Even when multiple IDs borrow the same column, each gets its own output. Size checks guard representability. Callers must budget physical memory, including any spare vector capacity. If messages come from outside the application, enforce size limits before allocating their coefficient buffers. Count original tables, gate metadata, scratch, verifier point, pending and cached messages separately. Claim-dependent choices can retain a copy of the pending polynomial. See the [benchmark guide](../../benches/README.md#interactive-sumcheck) for timing boundaries.

## Structured equality products

For `A(x) B(x) eq(z,x)` with two `Quadratic128` tables and a fixed public point `z`, use `EqualityProver::new(&a, &b, &z, EqualityMode::Split)?` or `EqualityMode::Stream`. The point determines the number of variables. Use `Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])])?` for the verifier. Both modes return the same ascending cubics and final `[A(r), B(r), eq(z,r)]` order as the dense three-column prover. Follow the ordinary send and bind order. Check the final claim with independent openings for `A` and `B` and `evaluate_equality(&z, &claim.point).map_err(|_| Error::Dimension)?`.

`sum()` computes the current Boolean sum with a separate scan. At construction this equals the multilinear extension of the *pointwise* product evaluated at `z`. Each round and the terminal obligation instead require the ordinary product of the two extensions. The empty point gives one for equality and requires no messages. Boolean coordinates, Boolean challenges and zero equality prefixes require no division.

## Packed Boolean inputs and deferred folding

Use `PackedBits::pack(&bits)` to pack an existing Boolean table or `PackedBits::from_bytes(n, bytes)` to take ownership of packed storage. Byte `i / 8` holds vertex `i` at bit `i % 8`, low bit first. For fewer than eight vertices use one byte and clear its unused bits. Combine `Source::Packed(&packed)` with `Source::Dense(table)` in public input order. The sources remain borrowed throughout the proof. Once packing is complete, the original dense Boolean table can be released if nothing else needs it.

`StreamingProver::new(&circuit, n, &sources, delay)` uses the ordinary full-message verifier. Its optional `initial_claim()` reads the original inputs once. Use the same `round_polynomial`, `bind` and `finish` sequence as the dense prover. The streaming prover uses reference convolution for every message. It skips storing the first `delay` folds. With zero delay and at least two variables, the first binding creates half-length extension columns. With full delay or one fewer delayed bind, the final round's reconstructed pairs supply the openings without another source pass. The final verifier check still requires independent or authenticated evaluations.

For `N = 2^n`, `k` inputs and `t = delay` in `0..=n`, a positive-dimensional proof makes `min(t + 2, n)` source passes per column. A zero-variable proof reads the single original entry at `finish`. Compute the optional initial claim with one extra pass. After `j` challenges each reconstructed entry consumes a contiguous block of `2^j` original entries. For `h = min(t + 1, max(n − 1, 0))`, prefix storage costs `16(2^min(h, 8) + 2 max(h − 8, 0))` bytes across all columns. If `t + 1 < n`, binding `t + 1` creates `8kN / 2^t` bytes of extension values and retains that capacity. Otherwise for `n > 0` the prover keeps the last `32k` bytes of input pairs through the final challenge. Budget for round scratch and the `16k`-byte output separately.

## Batching sums on the same cube

Use `Batch::new(&circuit, n, &claims)` for a nonempty ordered list of `(gate_id, claimed_sum)` pairs. Each gate denotes a complete statement on the same ordered inputs and variables. Reuse an input ID for a shared table and assign distinct IDs to disjoint inputs. The original circuit output does not restrict which gates may be selected.

Fix the circuit, inputs, variable count and all claims before the verifier samples one independent uniform Quadratic128 weight per claim. Both parties call `batch.combine(&weights)` to reduce the claims to one weighted sum. For direct products sharing an input, `batch.combine_factored(&weights)` builds `A · (Σ wᵢ Bᵢ)` for `Σ wᵢ A Bᵢ`. Other shapes use the general combination. The factored constructor also falls back to the general combination if the factored circuit would exceed the gate limit. The individual degree bound is the maximum across the selected outputs. Constant weights and factoring preserve that bound even if cancellation lowers the actual degree.

Use `combined.prover(&tables)` and `combined.verifier()` with the usual interactive loop. Choose a fresh challenge after each accepted message, independently of the weights. Obtain independent or authenticated openings for **every** ordered input at the returned point. Call `combined.check(&terminal, &openings)` even for zero variables. One weighted terminal check covers the combined statement. It does not check each sum separately. If any fixed claim is wrong, fixing all weights except one corresponding to an error leaves exactly one value for that weight that cancels the error. This gives a 1/|Quadratic128| cancellation probability for independent uniform weights, in addition to the ordinary sumcheck error. The caller supplies and authenticates the randomness and inputs. Predictable weights can let errors cancel. Batching adds no hiding.

## Optional CPU workers

Enable the `parallel` feature of `kyet-sumcheck` to use scoped threads from `std`. The default build still requires only `no_std` and `alloc`. Enabling the feature by itself leaves constructors serial. Use `Prover::new(&c, n, &tables)?.with_workers(4)?` to request up to four CPU threads including the caller. The same setting works on a prover created with a known sum, the reference constructor or explicit options. Use `Prover::prepare_parallel(&c, n, &tables, 4)?` to include first-message preparation. Applying `with_workers` to an already prepared prover only affects future computation.

The limit is 1 through 16 threads. Each worker normally needs at least 2,048 suffix pairs. To change the minimum, use `with_worker_cutoff(count, min_pairs)` with a positive number of pairs. Small rounds run serially. Each suffix range uses its own round scratch and all scoped workers join before the result is returned. Separate binds distribute whole columns. Fused binds remain serial, including the cached next message. Use fewer workers for large circuits or constrained memory.

## Typed product slices

`Prover::direct(&circuit, n, &tables, sum, mode)` accepts an optional correct sum. `Prover::prepare_direct(&circuit, n, &tables, mode)` derives that sum from a complete first message. Both use the ordinary verifier and full messages. For a direct product root the prover reads the participating slices in adjacent pairs, bypassing input-pair allocation and gate dispatch inside the loop. The check follows the designated output, supports repeated inputs and accepts either association of a cubic. Outer additions or multiplications by literal constants keep the typed kernel. Adding another nonconstant term uses the general fallback.

The first message supports `Binary64` and `Quadratic128` factors in every arrangement, plus one `F2` selector on a cubic. The two narrower operands are multiplied first. A selector uses a choice between zero and the other operand. A quadratic with a bit uses the fallback unless both factors have the same input ID. Multiple bit factors in a cubic use the fallback. After the first bind all factors are extension values.

- `Direct::Scalar` uses ordinary typed products.
- `Direct::Deferred` uses a running sum of full carryless products and reduces at the end of each outer coefficient sum in each scan range.
- `Direct::Simd` also processes two consecutive suffixes per iteration. On Apple AArch64 with AES and NEON the paired accumulator uses PMULL and PMULL2 on the low and high lanes. Each `Binary64ProductSum::add_pair` uses two polynomial multiply instructions. A mixed base and extension result uses two accumulators and an extension product uses three. Other targets use the existing portable carryless multiplier twice. A single remaining pair follows the deferred scalar path.

## Folding a sum of selectors

If a circuit uses up to eight Boolean columns only through their sum, `SelectorGroup::new` produces the exact multilinear sum and stores each row in one byte. For example, prove `(S₀ + … + S₇) W Q` by passing `Table::Bit(group.sum())` to the three-input product prover. Linearity holds at every extension-field challenge. Only apply this transformation when the circuit identity holds off the cube as well as on it. Keep the original verifier and input order.

After binding, use `group.openings(&point, SelectorWeights::Split)` to recover each original selector opening. Append the two remaining product openings. The verifier still checks its original ten inputs using independently obtained or authenticated evaluations. The grouped prover does data-dependent lookups and provides no hiding.

Use `group.openings(&point, SelectorWeights::Blocks)` to scale each selector once per high-coordinate block. The method supports one through eight columns, including repeated columns and zero variables. For `n` variables and `k = min(n, ceil((n + 6) / 2))`, it stores `2^k + 2^(n-k)` equality weights and 256 buckets. At 18 variables, eight openings use 70,784 bytes including results. This trades more scratch than `Split` for fewer extension multiplications on large inputs. Both methods return the same ordered openings.

## Direct product batches

When each selected gate multiplies two input gates and all tables are Binary64, including unused columns, use `let products = batch.combine_products(&weights)?;`. The statements, timing of verifier randomness and independent opening requirements are the same as for `Batch::combine`. Repeated inputs, squares, duplicate claims, disjoint pairs and arbitrary sharing are allowed. The prover uses `products.prover(&tables)?`. The verifier derives the same weighted statement independently and uses `products.statement().verifier()?` followed by `products.statement().check(&terminal, &openings)?`. Other gate shapes or input fields can use the general batch API.

After validating every term, the prover sorts the unordered input pairs in place and adds the weights of identical pairs. For `m` claims this costs `O(m log m)` setup time. Each remaining pair with nonzero weight requires one scan per round. For a square the prover sums even and odd entries separately and squares the constant and slope sums. Different pairs still reread shared columns, but folds are shared by input ID. Coefficient scratch per scan is constant. The weighted statement, input tables, folded tables, pair list and verifier state remain live separately. Even complete cancellation preserves the public statement and all original opening obligations.

## Products of three input sums

Use `FormProver::new(&circuit, &columns, groups, mode, sum)?` with ordered `Binary64` columns and three lists of input IDs. For example, `[&[0,1], &[2,3], &[4,5]]` proposes `(A+B)(C+D)(E+F)`. A supplied sum must be correct. Keep the original verifier, challenges and opening checks. Call `round_polynomial`, `bind` and `finish` as for the ordinary prover. The result contains every original opening, including those for unused columns.

The circuit must have syntactic degree bound three. Each proposed group must be nonempty and list valid IDs. Groups can overlap, and repetitions are retained. The constructor checks formal equality with the original circuit. It returns `Error::Expression` on a mismatch and `Error::ResourceLimit` for more than 16,384 total expanded terms across reachable gates and the proposed product before cancellation. The ordinary prover remains available for circuits outside these limits.

`FormMode::Materialize` builds three base tables and releases each as soon as its first fold finishes. This keeps at most four form tables live. At the completed point it evaluates each original input separately. `FormMode::Recompute` forms three pairs of endpoints during each suffix visit and folds the originals throughout.

## Preparing the initial sum and first message together

When the producer also computes the initial sum, call `EqualityProver::prepare(&a, &b, &z, mode)?` or `FormProver::prepare(&circuit, &columns, groups, mode)?`. Each returns `(sum, prover)` and performs the checks of its usual constructor. Use `Prover::prepare` for the ordinary dense circuit. The agreed statement and independent terminal opening checks remain the verifier's responsibility.

Deliver the first message with `round_polynomial` as usual. Before delivery, `bind` returns `Error::MissingRound` without consuming the cached coefficients. Bind only after the verifier has accepted the message and the challenge is available. If there are no variables, the initial sum is the product at the single vertex. Call `finish` directly. If the sum is already available, use the ordinary structured constructors and pass `Some(sum)` to the forms constructor. Calling `EqualityProver::sum` still performs a separate scan.

## Packed Boolean selector groups

`PackedSelectors::new(&columns)` borrows one to eight equal-dimension
`PackedBits` columns, including repeated columns. It XORs corresponding
bytes and expands just the sum to a dense Boolean table. Use
`Table::Bit(group.sum())` in a smaller prover circuit when the original
circuit uses these inputs only through their sum. Linearity of multilinear
extension gives the same sum at every extension-field point, so every
round polynomial is preserved. With the ordinary dense prover the first challenge widens the aggregate
just like an ordinary bit input.

`group.openings(point)` returns one value per original selector in order.
The verifier still needs independent openings for every original input and
checks the original circuit. The packed columns remain borrowed through
the opening step. Below 256 bytes per column the prover looks up
the subset weight of each byte directly. With larger inputs it groups
high-coordinate weights by byte, then sums the buckets for each set
bit before applying that bit's low-coordinate weight. This costs
eight final products per column. The byte lookups depend on witness values and are
variable-time.

## Products of four through sixteen factors

For an unscaled monomial use
`Prover::prepare_monomial(&circuit, n, &tables, method)?` to obtain the
sum and prover together, or
`Prover::monomial(&circuit, n, &tables, Some(sum), method)?` with a
correct sum. Pass `None` to compute all first-round coefficients without
a sum. Deliver each message before sampling and binding the challenge.
Check independent openings of all original inputs in order.

Only the designated output tree must be a product of four through sixteen
input occurrences. Shared subtrees and repeated inputs keep their full
multiplicity. Addition or an explicit constant in that tree, including
a scale of one, returns `Error::InvalidGate`. All input tables, including
unused ones, must be uniformly Binary64 or uniformly Quadratic128.
Mixed layouts return `Error::InvalidInput`. The ordinary prover supports
other shapes and layouts. `Monomial::Iterative` multiplies by one affine
factor at a time. `Monomial::Balanced` computes two partial products
before convolving them with deferred reduction. Both scan serially and
support parallel column folds with the optional worker feature.

## Product selection

The default selects `Direct::Simd` for a measured family of product roots on macOS builds targeting Apple AArch64 with AES and NEON. These are the field implementation's target-wide PMULL conditions with the additional macOS restriction. The selection logic uses the compile target and requires no runtime CPU detection, unsafe code or allocation. The selected field kernel uses target-gated unsafe PMULL intrinsics in `Binary64ProductSum::add_pair`. Measurements on one Apple M1 do not establish the performance of every compatible processor.

The rule applies to `Prover::new`, `Prover::prepare` and `Prover::with_claim`. The original tables must have at least eight variables. The threshold is the smallest size tested with the paired kernel. The same schedule continues as the tables shrink. It applies only if the designated output is a product of input gates, optionally wrapped in additions or multiplications by literal constants, in one of these field combinations.

| Degree | Original fields |
| --- | --- |
| 2 | Two Binary64 factors |
| 3 | Three Binary64 factors |
| 3 | Three Quadratic128 factors |
| 3 | One each of F2, Binary64 and Quadratic128 |

The check follows the actual gate and input IDs. It accepts both associations, permutations, repeated factors, dead gates and unused inputs. A product of sums or a higher power outside these roots keeps the general schedule. For a scaled or shifted product, the constant shift survives only in the final round. The running sum already includes the scale, so reconstruction requires no division, even for zero scale. Squares of a single input ID use endpoint sums at any size and on every target. Other small proofs and unmeasured field combinations keep the general schedule, including after widening.

The prover still validates all columns and folds each one once per challenge. The typed kernel uses the same ordinary endpoint and leading-coefficient identities as explicit SIMD. It processes two suffixes per iteration and reduces outer products at the end of the scan. A final single suffix uses the deferred scalar path. The message needs fixed arithmetic scratch plus its coefficient vector and any tracked copy. No folded column or original opening is removed. Construction checks at most three root input descriptors in addition to the existing policy checks.

`Prover::reference` still uses full convolution. `Prover::with_options` honors the caller's exact selection and `Prover::direct` and `Prover::prepare_direct` honor their explicit modes. The monomial path stays separate. With the optional `parallel` feature, configuring workers preserves the automatic kernel. Automatic typed scans distribute whole blocks and use the same serial kernel below the cutoff. With ordinary worker settings an explicit direct choice takes precedence over scan workers. Use `with_direct_workers` or `prepare_direct_parallel` to split explicitly selected typed scans. Already prepared messages are unchanged.

## Local interactive driver

Use `run_interactive(&circuit, n, &tables, sum, delivery, sample, openings)` to run the ordinary prover and verifier together. Fix and bind the circuit, ordered input identities, variable count, field, initial sum, delivery format, commitments and application context before the call. The caller supplies any transcript framing and challenge source.

For each accepted message, `sample(index, elements)` sees the zero-based round index and exactly the delivered elements. `Delivery::Full` gives normalized coefficients, possibly empty. `Delivery::Compressed` gives the padded elements with the linear coefficient omitted. Record the message before drawing a fresh independent uniform challenge. For positive degree, compressed reception reconstructs the omitted coefficient from the running claim.

After the final round, the driver calls `openings(point)` once with the complete challenge point. Supply independently evaluated or authenticated openings for every original input in order. Even zero variables require this check, with an empty point and no sampling. The driver checks the terminal circuit value and compares each opening with the local prover's result, including unused columns. A successful call returns the checked point.

Both callbacks return a `Result` with the same error type, which must implement `From<kyet_sumcheck::Error>`. Callback or protocol errors stop the run without rolling back prior external effects. The driver retains a temporary copy of each transmitted message while the verifier accepts it. It defines no serialization, commitment scheme or challenge derivation.

## Parallel typed product scans

With the `parallel` feature, call
`Prover::prepare_direct_parallel(&circuit, n, &tables, Direct::Simd, 4, 2048)?`
to compute the sum and first message with up to four workers. To supply
a known sum, use
`Prover::direct(&circuit, n, &tables, Some(sum), Direct::Simd)?.with_direct_workers(4, 2048)?`.
The last argument sets the minimum number of adjacent input pairs per
worker. Scalar and deferred arithmetic accept the same settings. Counts
include the calling thread and range from 1 to 16. The minimum must be
positive. Invalid limits return `Error::ResourceLimit`.

`with_direct_workers` requires an explicit direct constructor. It
returns `Error::InvalidGate` on other strategies, including automatic
selection. Unsupported roots and layouts use the ordinary worker
fallback. These settings affect future messages and separate column
folds. Already prepared or delivered messages stay in place. Calling
`with_workers` or `with_worker_cutoff` on an explicit direct prover restores serial typed scans
while retaining the selected arithmetic. Automatic typed scans remain eligible for splitting.

## Computing a sum separately

When a statement must be fixed before setting up the prover, use
`direct_claim(&circuit, n, &tables)?` for a separate scan. It recognizes
two- and three-factor Binary64 products, three-factor
Quadratic128 products and cubics with one input from each field.
It validates all input IDs and dimensions, including unused columns.
A repeated pair in any field takes a single column sum and squares the result. Outer additions and multiplications by literal constants are supported.
Other recognized cases reduce outer products after the scan. Both
associations and all permutations of the factors are allowed.
Zero variables and unsupported shapes use the row-by-row
`initial_claim` evaluator. Both methods return the same sum and are
independent of dense fold capacity.

If the proof can be started immediately, `Prover::prepare` computes
the sum and first polynomial in one pass. For a batch, fix **all**
individual claims before sampling the verifier weights.

## A product with a Boolean selector

Use `MaskedProver::prepare(&bit, &base, &extension, MaskDelay::Three)?`
for the ordinary cubic product of one `F2`, one `Binary64` and one
`Quadratic128` table in that order. The three columns must have the same
dimension. The return value is the Boolean sum and an interactive prover.
For `MaskDelay::Four`, the selector stays packed for one more bind. Both
choices stop at the available number of variables. With zero variables
the claim is the product at the only vertex. Call `finish` directly.

Keep the agreed circuit and initial sum on the verifier. Deliver each
`round_polynomial` to the verifier before sampling and binding the next
challenge. Even the cached first polynomial must be delivered. Full and
compressed delivery use the ordinary verifier. Use the original verifier’s degree bound for compression. `finish` returns the three
openings in input order. If the Boolean factor is a `SelectorGroup` sum,
recover every original selector opening at the completed point before
appending the other two. Check the original circuit on independently
evaluated or authenticated openings. Here a mask is a pattern of bits
used to index buckets. Lookups are variable-time and provide no hiding.

Each set bit in a mask contributes its own equality weight. For a
mask with `m` bits, the prover adds the buckets with that bit set
before multiplying by the weight, using `3m` products per range
after the scan. A four-bind delay also scales the eight individual
weights by the fourth challenge before building the two byte lookups.
This adds eight products and works at zero and one as well.

With the `parallel` feature, `MaskedProver::prepare_parallel(&bit, &base,
&extension, MaskDelay::Three, 4, 2048)?` requests up to four workers
including the caller, with at least 2,048 suffix pairs per parallel range.
The supported limits are 1 through 16 workers and a positive pair count.
Only message scans use workers. Packing, materialization and folds stay
serial. Each active mask range uses up to 12 KiB of stack buckets. If one input ID appears several times, account for its multiplicity in the sum but return just one opening per original input ID to the verifier. See the [memory guide](memory.md#delaying-a-boolean-factor) for packed storage and lookup costs.

### Unused gates

All gates are validated and keep their original indices for callers selecting a different output in a batch. Scalar evaluation and automatic general round construction skip gates outside the designated output's dependency graph. The reference round evaluator continues to process the entire circuit. Terminal verification still requires all ordered inputs.

### Repeated input squares

For two factors with the same input ID, automatic and direct scans add even and odd entries separately. With totals E and O, the round coefficients are E², 0 and (E + O)². All three input fields support this rule, including small proofs and portable targets. The original columns still fold and open as usual.

## Persistent workers

With the `parallel` feature, `Prover::prepare_pooled(&circuit, n, &tables, Direct::Simd, 4, 2048)?`
returns the sum and a `PooledProver`. Deliver full or compressed messages and call
`round_polynomial`, `bind` and `finish` in the same order as for `Prover`. Keep the
same circuit, verifier and independent openings. All three `Direct` choices work.
This option creates workers for a single proof. Dropping the prover closes its
channels and joins the workers, including on an early exit.

The first message uses ordinary scoped workers. The first challenge fixes
the lowest coordinate and partitions the resulting columns by their highest
bits. Each worker tracks the sum over its own subcube. Only their coefficient
sum is sent to the verifier. Each receives the same challenge, so subsequent
folds stay local. Once the remaining ranges are too small, the caller
concatenates columns in high-bit order and finishes serially. This reduces
thread creation in longer proofs at the cost of channels, a circuit copy
and a final table copy. See [the memory guide](memory.md#persistent-workers).

Compare the entire proof on the target machine before selecting a limit.
For the tested 16–20 variable products on an Apple M1, four workers
with at least 256 pairs per range were a useful starting point. With
only one scan per persistent range, splitting, starting workers and
joining the tables can cost more than scoped execution. Keeping a
second scan requires at least twice the minimum pairs per range
after the first fold. For tiny inputs prefer the serial prover.

For a general accumulator control with the same worker limit, use
`Prover::generic(&circuit, n, &tables, claim, count)?` or
`Prover::prepare_generic_parallel(&circuit, n, &tables, count)?`. Both
disable automatic typed slices and keep the ordinary graph decisions.

## Reusing a circuit plan

Compile a fixed circuit and variable count once with `CircuitPlan::new`.
Each `prepare` accepts fresh tables in the original order, computes the sum
and caches the first message when there are variables to bind. At zero
variables, go directly to `finish`. Keep the **original circuit and degree bound**
for verification and compression.

Here `S = AB + CD` appears twice in `SE + F(DC + BA)`. The plan can recognize
the reversed operands and factor the expression as `S(E + F)`. With
`A = E = x`, `B = C = F = 1` and `D = t`, the result is `(x + t)(x + 1)`.
Its Boolean sum is `t` for both proofs.

```rust
use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, CircuitOptions, CircuitPlan, Error, Gate::*, Table, Verifier};

fn main() -> Result<(), Error> {
    let c = Circuit::new(6, vec![
        Input(0), Input(1), Input(2), Input(3), Input(4), Input(5),
        Mul(0, 1), Mul(2, 3), Add(6, 7), Mul(8, 4),
        Mul(3, 2), Mul(1, 0), Add(10, 11), Mul(5, 12), Add(9, 13),
    ], 14)?;
    let options = CircuitOptions {
        cse: true, commute: true, factor: true, ..Default::default()
    };
    let plan = CircuitPlan::new(&c, 1, options)?;
    let column = |a, b| Mle::from_evaluations(vec![a, b]).unwrap();
    let x = column(Q::ZERO, Q::ONE);
    let one = column(Q::ONE, Q::ONE);
    for t in [Q::ZERO, Q::ONE] {
        let d = column(t, t);
        let tables = [&x, &one, &one, &d, &x, &one].map(Table::Extension);
        let (sum, mut p) = plan.prepare(&tables)?;
        assert_eq!(sum, t);
        let mut v = Verifier::new(&c, 1, t)?;
        v.receive_round(p.round_polynomial()?)?;
        let r = Q::new(B::ZERO, B::ONE) + t; // Deterministic example only.
        v.bind(r)?;
        p.bind(r)?;
        let openings = [r, Q::ONE, Q::ONE, t, r, Q::ONE];
        v.finish()?.check(&c, &openings)?;
        assert_eq!(p.finish()?, openings);
    }
    Ok(())
}
```

All `CircuitOptions` switches default to off. `cse` shares identical gates,
`commute` orders operands, `factor` seeks common factors and `simplify`
applies constant and characteristic-two identities. `demand` tracks which
coefficients contribute to each message. Later rounds can recover the
root linear coefficient from the running claim.

`materialize` builds selected affine columns for each proof. Each retains
`16 × 2ⁿ` bytes during folding, capped at 64 MiB total for these columns.
Budget separately for the plan, original inputs, other folds, messages
and scratch. `finish` releases the working columns before evaluating any
omitted originals one at a time. `cost` filters regrouping by estimated work.
`materialize_cost` independently filters the affine columns. Both cost
models assume dense coefficients even when `demand` is enabled. Compare
complete proofs with `Prover::prepare`, including compilation if you use the
plan only once. The [large circuit benchmarks](../../benches/README.md#large-arithmetic-circuits) describe how
to compare options on ten families of graphs.
