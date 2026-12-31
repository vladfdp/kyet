#!/bin/sh
# Generate a throwaway copy of 640c081 with the matched addend study.
set -eu
d=reports/additive-ntt/million-subfield
out=${1:?pass an unused directory for results}
mkdir -p target/ntt3
mkdir target/ntt3/timing.lock
trap 'rmdir target/ntt3/timing.lock' EXIT
mkdir "$out"
tmp=$(mktemp -d)
git archive 640c08121a6e06cb6abfb0aba2320c52c218f4f2 crates | tar -xf - -C "$tmp"
python3 -B "$d/fold.py" "$tmp"
date -u
rustc --edition 2024 -O --crate-name kyet_field --crate-type rlib \
    "$tmp/crates/field/src/lib.rs" --out-dir "$tmp"
rustc --edition 2024 -O --crate-name kyet_polynomial --crate-type rlib \
    --extern kyet_field="$tmp/libkyet_field.rlib" "$tmp/crates/polynomial/src/lib.rs" --out-dir "$tmp"
make_driver() {
    rustc --edition 2024 -O -L "$tmp" --extern kyet_field="$tmp/libkyet_field.rlib" \
        --extern kyet_polynomial="$tmp/libkyet_polynomial.rlib" \
        "$tmp/crates/polynomial/examples/ntt_million_subfield.rs" "$@"
}
make_driver --test -o "$tmp/tests"
"$tmp/tests"
make_driver -A dead_code -o "$tmp/run"
date -u
"$tmp/run" 15 20 forward tight > "$out/a.tsv"
date -u
"$tmp/run" 15 20 reverse tight > "$out/b.tsv"
date -u
python3 -B "$tmp/$d/reduce.py" --grid tight --rounds 15 "$out/a.tsv" "$out/b.tsv" > "$out/summary.tsv"
