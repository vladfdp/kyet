# Additive NTT experiments

The performance question is how quickly a reusable plan can evaluate or interpolate one dense binary-field polynomial on a fixed affine subspace. The target is a 5× improvement over a comparable, optimized implementation. This is a target until measured. The starting revision `ae42fa258b8f3d77919b238bc7ee72fe58d6cdba` has Horner evaluation and Newton interpolation on arbitrary points, but no additive transform.

## Conventions

Let the ordered independent directions be β₀, …, βₘ₋₁. The point at index j is the shift plus βᵢ for every set bit i in j. Define sᵢ as the monic vanishing polynomial of the span of the first i directions. Coefficient j multiplies the product of sᵢ(X)/sᵢ(βᵢ) over its set bits. The empty product is one. Monomials require a separate conversion. Forward and inverse operate in place on exactly 2ᵐ elements.

The two child cosets differ by βᵢ. The normalized polynomial is constant on each child, with values t and t+1. Therefore the two halves a and b combine into a+t·b and a+(t+1)·b. Adding the two outputs recovers b and adding t·b to the low output recovers a. Interpolation traverses stages in reverse order without a final scale factor.

## Measurement plan

- Check against direct products on small subspaces, Horner on monomials, and exact round trips on larger inputs. Compare optimized schedules against an independent staged implementation before timing.
- Separate reusable-plan kernels, plan construction, allocation, and basis conversions. Report the work performed by each baseline, memory requirements and regressions.
- Explore stage order within the dependency graph, blocking, unrolling, twiddle storage, field arithmetic, and parallelism on Apple M1. Repeat promising configurations and retain the results of unsuccessful experiments.
- Compare matching field and domain conventions against external implementations. Record implementation revisions, commands and machine details. A speedup over Horner alone cannot establish a lead over another additive NTT.
