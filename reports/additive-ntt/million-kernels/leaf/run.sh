#!/bin/sh
# Build the six kernel choices against the same compact plan.
set -eu
d=${1:-target/million-leaves}
mkdir -p "$d/source"
r=reports/additive-ntt/million-kernels
git archive a71ba3c crates/field/src crates/polynomial/src | tar -xf - -C "$d/source"
cargo build --locked --release --features parallel --package kyet-polynomial --message-format=json > "$d/build.jsonl"
rayon=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="rayon") | .filenames[] | select(endswith(".rlib"))' "$d/build.jsonl" | tail -1)
deps=$(dirname "$rayon")
cp -R "$d/source/crates/field/src" "$d/source/field"
cp -R "$d/source/crates/polynomial/src" "$d/source/poly"
python3 -B "$r/leaf/leaf.py" "$d"
cmp "$d/source/crates/field/src/arithmetic/radix4/pmull.rs" "$d/base/field/arithmetic/radix4/pmull.rs"
set -- --edition 2024 -O --extern rayon="$rayon" -L dependency="$deps"
for name in base f fz fza fzas za; do
    out="$d/$name"
    rustc --edition 2024 -O -C metadata="$name" --crate-type=rlib --crate-name kyet_field "$out/field/lib.rs" --out-dir "$out"
    rustc --edition 2024 -O -C metadata="$name" --crate-type=rlib --crate-name kyet_polynomial \
        "$out/poly/lib.rs" --extern kyet_field="$out/libkyet_field.rlib" \
        --extern rayon="$rayon" -L dependency="$deps" --cfg 'feature="parallel"' --out-dir "$out"
    set -- "$@" --extern field_"$name"="$out/libkyet_field.rlib" --extern poly_"$name"="$out/libkyet_polynomial.rlib" -L "$out"
done
rustc "$@" "$r/time.rs" -o "$d/probe"
for rev in 0 1; do
    workers="1 4 8"
    if test "$rev" = 1; then workers="8 4 1";fi
    for w in $workers; do
        "$d/probe" "$w" 12 "$rev" > "$d/run-$w-$rev.tsv"
    done
done
python3 -B "$r/reduce.py" "$d"
