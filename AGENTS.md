# kyet — Cryptographic Primitives

## Purpose

kyet is a Rust library for binary-field arithmetic and multilinear polynomial operations used in zero-knowledge proof systems. Build reusable primitives with clear mathematical contracts, predictable memory costs, and a portable CPU reference. Start with scalar fields, explicit field relationships, and dense polynomials. Add encoding, bulk operations, and acceleration as concrete workloads justify them.

Keep library interfaces independent of any particular proof protocol or execution model. Use downstream workloads to establish which operations, fields, and layouts are useful.

## API Stability

Breaking API changes are expected and welcome during early development, including changes to public traits. Prefer clear, consistent interfaces over preserving backward compatibility. Update affected workspace callers, tests, and documentation together. During review, flag concrete regressions or missed updates. A break in downstream source compatibility alone does not block a PR.

## Pull Requests

Open a pull request (PR) by default for substantial work, including large diffs, algorithm changes, public API changes, and cross-crate refactors. For work that spans several steps, open a draft PR early so reviewers can follow along.

Use squash merging by default so each PR lands as a single commit on the target branch.

Summarize the goal and scope in the PR description. Post a PR comment when a significant design decision is made, benchmark results arrive, or review feedback changes the implementation. Explain what changed, why you chose that approach, which alternatives you considered, and what tradeoffs remain. Include the checks you ran, their results, and any open questions.

For algorithm changes, walk through the old and new approaches in the comment. Explain why the new approach preserves the required behavior and how it affects runtime and scratch space. Include a benchmark table with one row per representative case, including regressions.

| Workload | Field and input size | Baseline time | New time | Speedup |
| --- | --- | ---: | ---: | ---: |
| MLE fold | Binary64, 16 variables | `before` µs | `after` µs | `before ÷ after`× |

Use the [benchmark comparison guide](benches/README.md#stable-comparisons-across-revisions). Identify both revisions, hardware, build flags, and reproduction commands. State whether timings include allocation and conversion. If comparable measurements are unavailable, explain the gap and mark the speedup as unavailable.

## Rust Workspace

Run workspace commands from the directory containing this guide. All workspace crates use stable Rust and support `no_std`. Dense polynomial storage and sumcheck use `alloc`. Public types and traits are re-exported from each crate root.

| Crate | Responsibility |
| --- | --- |
| [`kyet-field`](crates/field/) | Scalar and extension field traits, binary-field representations, and reference arithmetic |
| [`kyet-polynomial`](crates/polynomial/) | Dense univariate polynomials, dense multilinear extensions, and equality polynomials |
| [`kyet-sumcheck`](crates/sumcheck/) | Arithmetic circuits and interactive sumcheck over multilinear input tables |

Place low-level carryless multiplication and polynomial reduction in the field crate's `arithmetic` module. Place scalar and extension-field contracts in `traits`. Keep each polynomial trait alongside its dense implementation. Introduce package boundaries and backend abstractions when a concrete consumer or second implementation establishes their requirements.

After editing Rust code, run the workspace checks.

```sh
cargo fmt --all
cargo check --workspace
cargo test --workspace
```

Keep crate-local integration tests in `tests/` and reusable benchmarks in `benches/` as operations warrant them.

### Reference Implementations and Algorithm Selection

Keep a simple, readable, portable reference implementation for each nontrivial mathematical operation. Use it as an executable specification for correctness tests, performance comparisons and formal verification.

When multiple implementations exist, keep the public API thin. Define the operation's contract, handle shared validation and delegate to a named implementation. Keep algorithm selection internal unless callers have a concrete need to control it.

- Name implementations after their algorithms, such as `mul_schoolbook` and `mul_karatsuba`.
- Keep reference implementations directly callable by tests and benchmarks, independently of the selected default.
- Compare each new implementation against the reference using deterministic inputs, edge cases and representative workloads.
- Benchmark before changing the default. Account for runtime, allocation, conversion and scratch space.
- Preserve the public contract across implementations, including representation, ordering, error behavior, memory guarantees and input confidentiality requirements.
- Allow simple operations and single implementations to remain inline. Extract named helpers when introducing alternatives or when doing so improves clarity.

Retain the reference implementation permanently. Retain optimized alternatives while they serve a demonstrated purpose.

## Documentation and Comments

Write or update documentation alongside each change. Give every public Rust function and method a Rustdoc comment (`///`), including trait methods and APIs generated by macros. Document shared behavior on the trait and explain any implementation-specific details where they apply. Introduce each crate with `//!` and document public types, fields, variants, and constants. Use docstrings for shared Python helpers.

Keep the first sentence short and say what the caller gets. Include relevant input conventions, edge cases, errors, panics, and allocation costs. Use a small runnable example when it helps clarify a convention or show how operations fit together.

When a helper's name leaves its purpose unclear, add one short sentence above it saying what it does or returns. Keep implementation details next to the relevant code in brief `//` comments, and only when they help explain a non-obvious step. Avoid repeating a one-line implementation in prose or code.

When a function implements a named algorithm, mention its name in the function's documentation. Link to the relevant Wikipedia section when it gives a clear explanation.

Run `RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --workspace --no-deps` to check public API coverage and links. The workspace tests run the Rustdoc examples.

## Binary Fields and Representations

The field crate implements `F2`, a degree-64 polynomial basis field, and three representations of the degree-128 field.

| Representation | Construction |
| --- | --- |
| `Binary64` | `GF(2)[X]` modulo `X^64 + X^4 + X^3 + X + 1` |
| `Binary128` | `GF(2)[X]` modulo `X^128 + X^7 + X^2 + X + 1` |
| `Quadratic128` | `Binary64[Y]` modulo `Y^2 + x*Y + 1`, where `x` is the residue of `X` |
| `Tower128` | Seven successive quadratic extensions `z_i^2 + z_(i-1)*z_i + 1 = 0`, starting at `z_0 = 1` over `F2` |

`Binary64` and `Binary128` use bit `i` for the coefficient of `X^i`. Quadratic types list the constant coordinate first, followed by the linear coordinate. Tower fields pack these coordinates into one unsigned word, with the constant half low at every layer. `Tower2` and `Tower4` use the low two and four bits of a byte and require zero unused bits. These are native coordinate conventions. A canonical wire encoding remains open.

The current reference arithmetic is portable and variable-time. Tests include independent reduction vectors and defining relations for every tower layer. The polynomial basis moduli and recursive tower follow CompPoly. The shallow quadratic follows leanVM. [CompPoly degree-64 irreducibility proof](https://github.com/Verified-zkEVM/CompPoly/blob/e28da34817c3775cfb935376acf5d416f555d64f/CompPoly/Fields/Binary/BF64/Basic.lean#L130) · [CompPoly degree-128 irreducibility proof](https://github.com/Verified-zkEVM/CompPoly/blob/e28da34817c3775cfb935376acf5d416f555d64f/CompPoly/Fields/Binary/BF128Ghash/Basic.lean#L128) · [CompPoly tower irreducibility proof](https://github.com/Verified-zkEVM/CompPoly/blob/e28da34817c3775cfb935376acf5d416f555d64f/CompPoly/Fields/Binary/Tower/Abstract/Core.lean#L531) · [leanVM field specification](https://github.com/leanEthereum/leanVM/blob/main/AGENTS.md)

Specify each new field's modulus and irreducibility evidence, basis, coefficient-to-bit mapping, and inversion behavior at zero. Specify limb order, byte order, and canonical encodings when introducing serialization. Compare polynomial basis and quadratic arithmetic on representative workloads, including mixed-field operations and conversion costs.

### Embeddings and Coordinate Maps

`Field` describes scalar operations. `BinaryField` adds characteristic-two properties. `ExtensionField<Base>` specifies a chosen embedding and coordinate basis, and `QuadraticExtension<Base>` specializes that relation to degree two.

- Expose the embedding and coordinate basis together. Provide decomposition and recomposition in that basis and support mixed multiplication where useful.
- Derive each embedding from the chosen bases. Check whether integer zero-extension represents the embedding before using it. When multiple embedding paths exist, check that direct and composed maps agree.
- Use explicit isomorphisms between representations of the same field. The [basis construction](crates/field/src/conversions/basis.rs) fixes the Plonky3 tower roots and the compatible quadratic generator. Keep input-indexed `_public` conversions limited to public values. Check that each map preserves zero, one, addition, multiplication, inversion, and any subfield embeddings used by consumers.
- Use binary linear algebra for basis maps. Check both the round trip and multiplicative compatibility when the map is meant to be a field isomorphism.

## Polynomial Operations

Name concrete types with the polynomial kind first, the representation (`Coefficient` or `Evaluation`) second, and `Polynomial` last.

### Multilinear Evaluation Form

`MultilinearEvaluationPolynomial` stores the Boolean-hypercube evaluations of a multilinear extension (MLE) in a nonempty vector of power-of-two length. Coordinate `x_i` corresponds to bit `i` of the evaluation index, with `x_0` at the least significant bit. Each fold fixes `x_0` by combining adjacent entries and shifts the remaining coordinates down by one. Equality weights follow the same index order. A zero-variable MLE has one evaluation and an empty evaluation point. Folding a constant returns `None`. Evaluation reports a point-length mismatch.

Binding uses `a + r * (b - a)`. A borrowed fold allocates a half-length output table in the challenge field. The extension-field fold reads one base-field pair at a time and uses mixed multiplication. In-place folding uses constant scratch space and retains the vector's capacity. Nonconstant evaluation allocates one half-length scratch table and folds it in place.

Specify output fields and scratch costs in bulk APIs. Binding a small-field table at an extension-field challenge generally produces extension-field values. Pointwise multiplication of MLE tables gives the multilinear extension of the Boolean-cube product. Its off-cube evaluations can differ from evaluations of the ordinary product polynomial.

### Univariate Polynomials and Encoding

`UnivariateCoefficientPolynomial` stores monomial coefficients in ascending degree order. Remove trailing zeros. The empty vector represents the zero polynomial, whose degree is `None`. Evaluation uses Horner's method in the base or extension field.

Add arithmetic, interpolation, and conversions between MLE representations when a consumer establishes the required interfaces. For encoding, start with an independently checkable reference. Specify the field, evaluation domain, ordering, basis, degree bounds, and normalization. Use distinct field points. In characteristic two, the canonical integer map sends both `0` and `2` to zero. Investigate additive transforms when a measured workload warrants them.

## Memory and Acceleration

Keep the CPU reference usable on its own. Separate scalar mathematics from execution scheduling. Bulk interfaces should make ownership, layout, scratch space, and synchronization visible. Account for the lifetime and peak size of input, output, and scratch buffers, including any simultaneous copies. When evaluating a streaming schedule, record its data access order, number of passes, bytes reread, and recomputation cost.

Benchmark representative workloads before choosing an optimization. Record hardware, input sizes, fields, and layouts. Measure allocation and conversion costs alongside arithmetic. Compare `Binary128` and `Quadratic128` on operations that use both base and extension fields.

Apple Silicon Metal is the first GPU direction. Candidate workloads include MLE binding, equality weights, basis conversion, and encoding. Select a workload based on CPU measurements. Compare the GPU output against the CPU reference and measure end-to-end costs across realistic batch sizes, including allocation, transfer, dispatch, synchronization, and bandwidth. Check support and cost for carryless multiplication and 64-bit operations on the target hardware before choosing a limb layout.

## Correctness and Optional Formal Verification

Use independent reference results, deterministic vectors, algebraic identities, mixed-field identities, conversion round trips, and backend agreement. Test small fields exhaustively where practical. Include inputs with independently known outputs. Report the scope of each correctness, timing, or performance claim and the evidence supporting it.

Lean 4 and Aeneas are optional tools for verifying stable primitives. Start with a narrow routine such as polynomial reduction, a field embedding, or MLE binding. State the function, representation, assumptions, and trusted boundary of each proof. Identify intrinsics, unsafe code, FFI, and GPU operations outside any verified model. [Aeneas](https://github.com/AeneasVerif/aeneas)

### Verification and Acceleration

Consult CompPoly for executable algebra and polynomial specifications, ArkLib for protocol formalization, and the Metal documentation for GPU capabilities and profiling. Record the inspected revisions and the definitions, results, or measurements that support decisions. [CompPoly](https://github.com/Verified-zkEVM/CompPoly) · [ArkLib](https://github.com/Verified-zkEVM/ArkLib) · [Apple Metal documentation](https://developer.apple.com/documentation/metal)

## Near-Term Work

A local `PLAN.md`, when present, expands these priorities into a working checklist.

1. Measure the existing CPU reference for MLE binding and evaluation, including mixed-field workloads and scratch use.
2. Specify the next needed field embedding, basis conversion, or polynomial operation from a concrete consumer's requirements.
3. Add a reference encoder when an encoding workload establishes its field and domain. Use measurements to decide where a CPU specialization, fast transform, or first Metal kernel would help.

Record accepted decisions and their evidence with the relevant code or documentation. Keep open choices explicit and use inspected code and completed checks to describe implementation status.
