#!/bin/sh
# Alternate the order and verify every result with the original scalar-domain plan.
set -eu
dest=${1:-target/million-revisions}
sweep=${2:-main}
rounds=${3:-12}
mkdir -p "$dest/$sweep"
for side in 0 1; do
    pools="1 4 8"
    if [ "$side" = 1 ]; then pools="8 4 1"; fi
    for workers in $pools; do
        "$dest/check" "$workers" "$rounds" "$side" "$sweep" > "$dest/$sweep/$workers-$side.tsv"
    done
done
python3 -B reports/additive-ntt/million-revisions/reduce.py "$dest/$sweep"
