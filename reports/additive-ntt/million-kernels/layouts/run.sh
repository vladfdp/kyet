#!/bin/sh
# Apply each measured source variant in a separate throwaway directory.
set -eu
d=${1:-target/million-layouts}
r=reports/additive-ntt/million-kernels/layouts
rr=reports/additive-ntt/million-revisions
mkdir -p "$d/source"
git archive a71ba3c crates/field/src crates/polynomial/src | tar -xf - -C "$d/source"
if [ "${2:-}" != --source-only ]; then
    cargo build --locked --release --features parallel --package kyet-polynomial --message-format=json > "$d/build.jsonl"
    rayon=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="rayon") | .filenames[] | select(endswith(".rlib"))' "$d/build.jsonl" | tail -1)
    deps=$(dirname "$rayon")
fi
for name in control expanded local-length vectors prefix combined; do
    out="$d/$name"
    mkdir "$out"
    cp -R "$d/source/crates/field/src" "$out/field"
    cp -R "$d/source/crates/polynomial/src" "$out/poly"
    if [ "$name" != control ]; then
        patch -s -p1 -d "$out" < "$r/$name/changes.diff"
    fi
    if [ "${2:-}" = --source-only ]; then continue; fi
    label=extra
    if [ "$name" = control ]; then label=after; fi
    rustc --edition 2024 -O -C metadata="$label" --crate-type=rlib --crate-name kyet_field "$out/field/lib.rs" --out-dir "$out"
    rustc --edition 2024 -O -C metadata="$label" --crate-type=rlib --crate-name kyet_polynomial "$out/poly/lib.rs" \
        --extern kyet_field="$out/libkyet_field.rlib" --extern rayon="$rayon" -L dependency="$deps" --cfg 'feature="parallel"' --out-dir "$out"
    if [ "$name" = control ]; then continue; fi
    # Compare both prepared parallel calls. The revision harness originally
    # used the ordinary parallel call on the earlier release.
    sed -e 's/prev,old,old_poly/prev,prev,old_poly/g' -e 's/prev, old, old_poly/prev, prev, old_poly/g' "$rr/check.rs" > "$out/versus.rs"
    grep -Eq 'prev, *prev, *old_poly' "$out/versus.rs"
    old="$d/control"
    rustc --edition 2024 -O --extern old_field="$old/libkyet_field.rlib" --extern new_field="$out/libkyet_field.rlib" \
        --extern old_poly="$old/libkyet_polynomial.rlib" --extern new_poly="$out/libkyet_polynomial.rlib" \
        --extern rayon="$rayon" -L dependency="$deps" -L "$old" -L "$out" "$out/versus.rs" -o "$out/check"
    case "$name" in expanded|prefix) rounds=10 ;; *) rounds=8 ;; esac
    sh "$rr/run.sh" "$out" main "$rounds"
done
