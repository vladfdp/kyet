#!/bin/sh
# From the repository root, supply a production source checkout and an empty output path.
set -eu
src=${1:?pass the production checkout}
out=${2:?pass a fresh output directory}
d=reports/additive-ntt/subfield
mkdir "$out"
# Keep the measured example identical even if a later commit adjusts visibility.
git archive 791c15e1dd7c7bfa94a9244b05356d19c3831711 crates/polynomial/examples/ntt_subfield |
    tar -xf - -C "$out"
mkdir -p "$out/$d"
cp "$d/production.rs" "$out/$d/"
rustc --edition=2024 -O --crate-name kyet_field --crate-type rlib \
    "$src/crates/field/src/lib.rs" --out-dir "$out"
rustc --edition=2024 -O --crate-name kyet_polynomial --crate-type rlib \
    --extern kyet_field="$out/libkyet_field.rlib" -L "$out" \
    "$src/crates/polynomial/src/lib.rs" --out-dir "$out"
rustc --edition=2024 -O --extern kyet_field="$out/libkyet_field.rlib" \
    --extern kyet_polynomial="$out/libkyet_polynomial.rlib" -L "$out" \
    "$out/$d/production.rs" -o "$out/production"
"$out/production" > "$out/production.tsv"
jq -nRr -f "$d/production.jq" "$out/production.tsv" > "$out/production-summary.tsv"
cat "$out/production-summary.tsv"
