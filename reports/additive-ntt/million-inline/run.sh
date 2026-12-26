#!/bin/sh
# Compile all variants on the same archived harness with a shared release profile.
set -eu
d=${1:-target/million-inline}
r=reports/additive-ntt/million-inline
suite=benches/ntt-compare
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$PWD/$suite/target"}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export CARGO_PROFILE_RELEASE_LTO=fat
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_PROFILE_RELEASE_CODEGEN_UNITS
mkdir -p "$d/source"
git archive bf08864 Cargo.toml Cargo.lock crates "$suite" | tar -xf - -C "$d/source"
file="$d/source/crates/field/src/arithmetic/radix4/pmull.rs"
cp "$file" "$d/original.rs"
names=""
for variant in control explicit explicit-io explicit-fixed explicit-io-fixed packed-never packed-always blocks-never blocks-always stripe-never short-always zero-never quad-never; do
    python3 -B "$r/variant.py" "$d/original.rs" "$file" "$variant"
    cargo +1.100.1 build --release --locked --offline --manifest-path "$d/source/$suite/Cargo.toml" \
        --bin million --features parallel
    cp "$CARGO_TARGET_DIR/release/million" "$CARGO_TARGET_DIR/release/million-parallel-$variant"
    names="${names:+$names,}$variant"
done
python3 -B "$suite/million.py" run "$d/inline" --mode parallel --profiles "$names" \
    --workers 2,4,8 --bits 64 --rounds 12
