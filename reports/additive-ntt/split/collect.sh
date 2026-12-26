#!/bin/sh
# Run from the repository root using a fresh directory.
set -eu
out=${1:?pass an unused directory for results}
mkdir "$out"
split=target/release/examples/ntt_split
bands=target/release/examples/ntt_bands
reduce() {
    jq -Rnr --argjson rounds "$2" -f reports/additive-ntt/split/summary.jq \
        "$out/$1-a.tsv" "$out/$1-b.tsv" > "$out/$1-summary.tsv"
}
pair() {
    name=$1
    rounds=$2
    shift 2
    date -u
    echo "$name"
    "$split" "$name" "$rounds" forward "$@" > "$out/$name-a.tsv"
    "$split" "$name" "$rounds" reverse "$@" > "$out/$name-b.tsv"
    reduce "$name" "$rounds"
}
"$bands" 15 forward > "$out/bands-a.tsv"
"$bands" 15 reverse > "$out/bands-b.tsv"
reduce bands 15
pair matrix 11 8 12 16 20
pair inverse-matrix 11 8 12 16 20
pair sweep 9 16
pair inverse-sweep 9 16
pair cyclic 5 8 12 16
pair inverse-cyclic 5 8 12 16
date -u
