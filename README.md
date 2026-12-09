# kyet

kyet is a Rust library for binary-field arithmetic and polynomial operations used in zero-knowledge proof systems. `kyet-field` provides portable CPU arithmetic for binary fields through degree 128. `kyet-polynomial` provides dense univariate and multilinear polynomials in coefficient and evaluation form, with operations such as multilinear folding and evaluation over extension fields.

The goal is to give proof-system builders reusable primitives with clear mathematical contracts and predictable memory costs. Near-term work focuses on measuring the runtime and scratch space of multilinear folding and evaluation on the CPU. Those measurements and downstream workloads will guide field conversions, encoding, and possible Metal acceleration.

See the [CPU benchmark guide](benches/README.md) for per-operation and end-to-end workloads, cross-library comparisons, and saved baselines.
