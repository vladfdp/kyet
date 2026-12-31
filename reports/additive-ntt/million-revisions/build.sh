#!/bin/sh
# Extract each revision into an isolated folder and link both with the same Rayon.
set -eu
dest=${1:-target/million-revisions}
revision=${2:-HEAD}
mkdir -p "$dest"
cargo build --locked --release --features parallel --package kyet-polynomial --message-format=json > "$dest/build.jsonl"
rayon=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="rayon") | .filenames[] | select(endswith(".rlib"))' "$dest/build.jsonl" | tail -1)
deps=$(dirname "$rayon")
build_rev() {
    label=$1
    rev=$2
    path=$dest/$label
    mkdir -p "$path"
    git archive "$rev" crates/field/src crates/polynomial/src | tar -xf - -C "$path"
    rustc --edition 2024 -O -C metadata="$label" --crate-type rlib --crate-name kyet_field "$path/crates/field/src/lib.rs" --out-dir "$path"
    rustc --edition 2024 -O -C metadata="$label" --crate-type rlib --crate-name kyet_polynomial "$path/crates/polynomial/src/lib.rs" \
        --extern kyet_field="$path/libkyet_field.rlib" --extern rayon="$rayon" -L dependency="$deps" \
        --cfg 'feature="parallel"' --out-dir "$path"
}
build_rev before 29bd5db
build_rev after "$revision"
rustc --edition 2024 -O --extern old_field="$dest/before/libkyet_field.rlib" --extern new_field="$dest/after/libkyet_field.rlib" \
    --extern old_poly="$dest/before/libkyet_polynomial.rlib" --extern new_poly="$dest/after/libkyet_polynomial.rlib" \
    --extern rayon="$rayon" -L dependency="$deps" -L "$dest/before" -L "$dest/after" \
    reports/additive-ntt/million-revisions/check.rs -o "$dest/check"
