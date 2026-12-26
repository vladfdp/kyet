#!/bin/sh
# Build from the repository root with a stable Rust toolchain.
set -eu
out=${1:?output directory}
profile=${2:?standard or thin1}
mkdir -p "$out/$profile"
d=$(cd "$out/$profile" && pwd)
mkdir -p "$d/ref"
git archive 4f122477f5bda990069314eaef0900a7cd073a03 crates/field/src crates/polynomial/src \
    crates/polynomial/examples/ntt_million_pmull.rs crates/polynomial/examples/ntt_million_pmull |
    tar -xf - -C "$d/ref"
cd "$d/ref"
case "$profile" in
    standard) set -- ;;
    thin1) set -- -C codegen-units=1 ;;
    *) echo "Use standard or thin1" >&2; exit 1 ;;
esac
rustc --edition 2024 -O "$@" --crate-type rlib --crate-name kyet_field \
    crates/field/src/lib.rs --out-dir "$d"
rustc --edition 2024 -O "$@" --crate-type rlib --crate-name kyet_polynomial \
    -L "$d" --extern kyet_field="$d/libkyet_field.rlib" \
    crates/polynomial/src/lib.rs --out-dir "$d"
if [ "$profile" = thin1 ]; then
    set -- "$@" -C lto=thin
fi
rustc --edition 2024 -O "$@" -L "$d" --extern kyet_field="$d/libkyet_field.rlib" \
    --extern kyet_polynomial="$d/libkyet_polynomial.rlib" \
    crates/polynomial/examples/ntt_million_pmull.rs -o "$d/probe"
"$d/probe"
