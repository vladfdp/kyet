#!/bin/sh
# Run a focused verification from the repository root with rustc's standard library.
set -eu
src=${1:?pass the library checkout}
out=${2:?pass a fresh output directory}
target=${3:?pass a runnable target triple}
mkdir "$out"
rustc --target "$target" --edition=2024 -O --crate-name kyet_field --crate-type rlib \
    "$src/crates/field/src/lib.rs" --out-dir "$out"
rustc --target "$target" --edition=2024 -O --crate-name kyet_polynomial --crate-type rlib \
    --extern kyet_field="$out/libkyet_field.rlib" -L "$out" \
    "$src/crates/polynomial/src/lib.rs" --out-dir "$out"
for file in "$src/crates/field/tests/tower_radix4.rs" "$src/crates/polynomial/tests/prepared_tower.rs"
do
    rustc --target "$target" --edition=2024 -O --test --extern kyet_field="$out/libkyet_field.rlib" \
        --extern kyet_polynomial="$out/libkyet_polynomial.rlib" -L "$out" \
        "$file" -o "$out/check"
    "$out/check"
done
if grep -q 'pub struct TowerTail' "$src/crates/field/src/arithmetic/tower/packed.rs"
then
    rustc --target "$target" --edition=2024 -O --extern kyet_field="$out/libkyet_field.rlib" \
        -L "$out" reports/additive-ntt/subfield/check_tail.rs -o "$out/tail"
    "$out/tail"
fi
