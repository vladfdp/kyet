#!/bin/sh
# Rebuild and replay the scheduling experiment from the workspace root.
set -eu
dest=${1:-target/million-schedule}
report=reports/additive-ntt/million-schedule
mkdir -p "$dest/source"
git archive b788e5a crates/field/src crates/polynomial/src | tar -xf - -C "$dest/source"
cargo build --locked --release --features parallel --package kyet-polynomial --message-format=json > "$dest/build.jsonl"
path_for_crate() {
    jq -r --arg name "$1" 'select(.reason=="compiler-artifact" and .target.name==$name) | .filenames[] | select(endswith(".rlib"))' "$dest/build.jsonl" | tail -1
}
rayon=$(path_for_crate rayon)
deps=$(dirname "$rayon")
rustc --edition 2024 -O --crate-type=rlib --crate-name kyet_field "$dest/source/crates/field/src/lib.rs" --out-dir "$dest"
rustc --edition 2024 -O --crate-type=rlib --crate-name kyet_polynomial "$dest/source/crates/polynomial/src/lib.rs" \
    --extern kyet_field="$dest/libkyet_field.rlib" --extern rayon="$rayon" -L dependency="$deps" \
    --cfg 'feature="parallel"' --out-dir "$dest"
rustc --edition 2024 -O --cfg 'feature="parallel"' --extern kyet_field="$dest/libkyet_field.rlib" \
    --extern kyet_polynomial="$dest/libkyet_polynomial.rlib" --extern rayon="$rayon" -L dependency="$deps" \
    -L "$dest" "$report/schedule.rs" -o "$dest/schedule"

trial() {
    "$dest/schedule" "$@" > "$dest/$section/$1-$3-$4-$6-$7.tsv"
}
for section in initial tuning sizing; do
    mkdir -p "$dest/$section"
    for side in 0 1; do
        fields="64 128"
        if [ "$side" = 1 ]; then fields="128 64"; fi
        for b in $fields; do
            case "$section" in
                initial)
                    pools="4 6 8"
                    if [ "$side" = 1 ]; then pools="8 6 4"; fi
                    trial "$b" 20 1 serial 6 0 "$side"
                    for w in $pools; do trial "$b" 20 "$w" parallel 4 0 "$side"; done
                    trial "$b" 20 8 summary 4 1 "$side"
                    ;;
                tuning)
                    pools="4 8"
                    if [ "$side" = 1 ]; then pools="8 4"; fi
                    for w in $pools; do trial "$b" 20 "$w" tune 6 0 "$side"; done
                    ;;
                sizing)
                    pools="2 3 4 5 6 7 8"
                    if [ "$side" = 1 ]; then pools="8 7 6 5 4 3 2"; fi
                    for w in $pools; do trial "$b" 20 "$w" summary 5 1 "$side"; done
                    ;;
            esac
        done
    done
done
python3 -B "$report/summarize.py" "$dest" --combine
