#!/bin/sh
# From the repository root, pass an unused directory for binaries and raw data.
set -eu
out=${1:?pass an unused directory}
mkdir "$out"
rustc --edition 2024 -O --crate-name kyet_field --crate-type rlib crates/field/src/lib.rs --out-dir "$out"
rustc --edition 2024 -O --crate-name kyet_polynomial --crate-type rlib crates/polynomial/src/lib.rs \
    --extern kyet_field="$out/libkyet_field.rlib" --out-dir "$out"
rustc --edition 2024 -O -L "$out" --extern kyet_field="$out/libkyet_field.rlib" \
    --extern kyet_polynomial="$out/libkyet_polynomial.rlib" \
    reports/additive-ntt/split/prepared/measure.rs -o "$out/measure"
"$out/measure" forward > "$out/prepared-a.tsv"
"$out/measure" reverse > "$out/prepared-b.tsv"
jq -Rnr --argjson rounds 9 -f reports/additive-ntt/split/summary.jq \
    "$out/prepared-a.tsv" "$out/prepared-b.tsv" > "$out/prepared-summary.tsv"
