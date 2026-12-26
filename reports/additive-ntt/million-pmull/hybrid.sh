#!/bin/sh
# Run from the repository root with release Rayon dependencies already built.
set -eu
d=${1:?output directory}
rev=${2:?library revision}
rounds=${3:-25}
src=reports/additive-ntt/million-pmull
deps=${DEPS:-target/release/deps}
set -- "$deps"/librayon-*.rlib
rayon=${RAYON:-$1}
test -f "$rayon"
mkdir -p "$d/ref/$src"
git archive "$rev" crates/field/src crates/polynomial/src | tar -xf - -C "$d/ref"
git archive 4f122477f5bda990069314eaef0900a7cd073a03 crates/polynomial/examples/ntt_million_pmull | tar -xf - -C "$d/ref"
cp "$src/hybrid.rs" "$d/ref/$src/"
git rev-parse "$rev" > "$d/revision.txt"
rustc -Vv >> "$d/revision.txt"
rustc --edition 2024 -O --crate-type rlib --crate-name kyet_field \
    "$d/ref/crates/field/src/lib.rs" --out-dir "$d"
rustc --edition 2024 -O --crate-type rlib --crate-name kyet_polynomial \
    --extern kyet_field="$d/libkyet_field.rlib" --extern rayon="$rayon" \
    -L dependency="$deps" --cfg 'feature="parallel"' \
    "$d/ref/crates/polynomial/src/lib.rs" --out-dir "$d"
rustc --edition 2024 -O --extern kyet_field="$d/libkyet_field.rlib" \
    --extern kyet_polynomial="$d/libkyet_polynomial.rlib" --extern rayon="$rayon" \
    -L dependency="$deps" -L "$d" "$d/ref/$src/hybrid.rs" -o "$d/hybrid"
"$d/hybrid" "$rounds" > "$d/hybrid.tsv"
shasum -a 256 "$rayon" "$d/hybrid" | sed -E 's#  .*/#  #' >> "$d/revision.txt"
